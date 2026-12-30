use std::{sync::Arc, time::Duration};

use deadpool_redis::Pool as RedisPool;
use tokio::sync::watch;
use uuid::Uuid;

use crate::{
    application::{
        error::{AppError, ConflictKind, Resource},
        ports::account_deletion_repository::{
            AccountDeletionFinish, AccountDeletionRepository, AccountDeletionStart,
            CurrentShopMembership, CurrentShopMembershipStatus,
        },
        shop_app::ShopApp,
    },
    infrastructure::redis::session_management,
};

/// Resumable account-deletion orchestration. The account is marked pending
/// before any shop relationships are changed. Retrying DELETE resumes cleanup.
pub struct AccountDeletionService {
    repository: Arc<dyn AccountDeletionRepository>,
    shops: Arc<ShopApp>,
    redis_pool: RedisPool,
}

impl AccountDeletionService {
    pub fn new(
        repository: Arc<dyn AccountDeletionRepository>,
        shops: Arc<ShopApp>,
        redis_pool: RedisPool,
    ) -> Self {
        Self {
            repository,
            shops,
            redis_pool,
        }
    }

    pub async fn is_deletion_blocked(&self, user_id: Uuid) -> Result<bool, AppError> {
        self.repository
            .is_deletion_blocked(user_id)
            .await
            .map_err(Into::into)
    }

    /// Reconciles any interrupted deletion sagas after process startup and
    /// periodically. This avoids leaving an account permanently blocked when
    /// the initiating access token expires or the client goes offline.
    pub async fn run(&self, mut shutdown: watch::Receiver<bool>) {
        let mut interval = tokio::time::interval(Duration::from_secs(30));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

        loop {
            tokio::select! {
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() {
                        break;
                    }
                }
                _ = interval.tick() => {
                    match self.repository.list_pending_deletions(50).await {
                        Ok(user_ids) => {
                            for user_id in user_ids {
                                if let Err(error) = self.delete_account(user_id).await {
                                    tracing::warn!(
                                        user_id = %user_id,
                                        error = %error,
                                        "Account deletion recovery attempt failed; it will be retried"
                                    );
                                }
                            }
                        }
                        Err(error) => {
                            tracing::error!(
                                error = %error,
                                "Failed to load pending account deletions"
                            );
                        }
                    }
                }
            }
        }
    }

    pub async fn delete_account(&self, user_id: Uuid) -> Result<(), AppError> {
        match self.repository.begin_deletion(user_id).await? {
            AccountDeletionStart::AccountNotFound => {
                return Err(AppError::NotFound(Resource::User));
            }
            AccountDeletionStart::OwnsShop => {
                return Err(AppError::Conflict(ConflictKind::AccountOwnsShop));
            }
            AccountDeletionStart::AlreadyCompleted => return Ok(()),
            AccountDeletionStart::Started | AccountDeletionStart::AlreadyPending => {}
        }

        // This permanent Redis guard is checked atomically by session creation
        // and workspace switching. The DB deletion flag remains the fail-closed
        // fallback for access tokens if Redis is unavailable.
        session_management::terminate_all_user_sessions(&self.redis_pool, user_id).await?;

        let memberships = self
            .repository
            .list_current_shop_memberships(user_id)
            .await?;
        for membership in memberships {
            if let Err(error) = self.transition_shop_relationship(user_id, membership).await {
                // A command may have committed its event but failed while its
                // projection was updated. Re-read before treating it as failed.
                let still_current = self
                    .repository
                    .list_current_shop_memberships(user_id)
                    .await?
                    .iter()
                    .any(|row| {
                        row.shop_id == membership.shop_id
                            && row.membership_id == membership.membership_id
                    });
                if still_current {
                    return Err(error);
                }
            }
        }

        match self.repository.finish_deletion(user_id).await? {
            AccountDeletionFinish::Completed | AccountDeletionFinish::AlreadyCompleted => Ok(()),
            AccountDeletionFinish::AccountNotFound => Err(AppError::NotFound(Resource::User)),
            AccountDeletionFinish::OwnsShop => {
                Err(AppError::Conflict(ConflictKind::AccountOwnsShop))
            }
            AccountDeletionFinish::RelationshipsRemain => Err(AppError::Conflict(
                ConflictKind::AccountDeletionCleanupPending,
            )),
        }
    }

    async fn transition_shop_relationship(
        &self,
        user_id: Uuid,
        membership: CurrentShopMembership,
    ) -> Result<(), AppError> {
        match membership.status {
            CurrentShopMembershipStatus::Active => {
                // LeaveShop also ends the user's manager grants, ownership-transfer
                // proposals and branch assignments, and notifies remaining owners/managers.
                self.shops.leave_shop(user_id, membership.shop_id).await
            }
            CurrentShopMembershipStatus::PendingApproval => {
                self.shops
                    .withdraw_join_request(user_id, membership.shop_id, membership.membership_id)
                    .await
            }
            CurrentShopMembershipStatus::PendingAcceptance => {
                self.shops
                    .decide_shop_invitation(
                        user_id,
                        membership.shop_id,
                        membership.membership_id,
                        false,
                    )
                    .await
            }
        }
    }
}
