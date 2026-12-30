use async_trait::async_trait;
use uuid::Uuid;

use crate::application::ports::repo_error::RepoError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountDeletionStart {
    Started,
    AlreadyPending,
    AlreadyCompleted,
    AccountNotFound,
    OwnsShop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurrentShopMembershipStatus {
    PendingApproval,
    PendingAcceptance,
    Active,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrentShopMembership {
    pub shop_id: Uuid,
    pub membership_id: Uuid,
    pub status: CurrentShopMembershipStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountDeletionFinish {
    Completed,
    AlreadyCompleted,
    AccountNotFound,
    OwnsShop,
    RelationshipsRemain,
}

#[async_trait]
pub trait AccountDeletionRepository: Send + Sync {
    async fn begin_deletion(&self, user_id: Uuid) -> Result<AccountDeletionStart, RepoError>;
    async fn list_pending_deletions(&self, limit: i64) -> Result<Vec<Uuid>, RepoError>;
    async fn list_current_shop_memberships(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<CurrentShopMembership>, RepoError>;
    async fn is_deletion_blocked(&self, user_id: Uuid) -> Result<bool, RepoError>;
    async fn finish_deletion(&self, user_id: Uuid) -> Result<AccountDeletionFinish, RepoError>;
}
