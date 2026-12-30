use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration as StdDuration;

use chrono::{Duration as ChronoDuration, Utc};
use cqrs_es::persist::{GenericQuery, QueryReplay, ViewRepository};
use postgres_es::PostgresEventRepository;
use sqlx::PgPool;
use tokio::sync::watch;
use uuid::Uuid;

use super::worker_shutdown::sleep_or_shutdown;

use crate::{
    application::{
        error::AppError,
        ports::verification_recovery_outbox::{
            VerificationRecoveryJob, VerificationRecoveryOutbox,
        },
    },
    cqrs::{
        ClientProfileCqrsFramework, ClientProfileViewRepository, UserAccountViewRepository,
        UserCqrsFramework,
    },
    domain::{
        user::{
            account_aggregate::{UserAccountAggregate, UserAccountCommand},
            client_profile_aggregate::{ClientProfileAggregate, ClientProfileCommand},
        },
        views::account_view::AccountView,
    },
};

const CLAIM_LEASE_SECONDS: i64 = 300;
const POLL_INTERVAL: StdDuration = StdDuration::from_secs(2);
const ERROR_POLL_INTERVAL: StdDuration = StdDuration::from_secs(5);
const MAX_RETRY_DELAY_SECONDS: i64 = 15 * 60;

/// Coordinates durable, idempotent completion of the post-activation workflow.
///
/// Account activation and outbox insertion are committed together by
/// PostgresEmailVerificationRepo. This service owns all work after that commit:
/// account event, client-profile event, and verification of the shared read model.
pub struct VerificationRecoveryService {
    pool: PgPool,
    outbox: Arc<dyn VerificationRecoveryOutbox>,
    user_cqrs: Arc<UserCqrsFramework>,
    client_profile_cqrs: Arc<ClientProfileCqrsFramework>,
    user_account_view_repo: Arc<UserAccountViewRepository>,
    client_profile_view_repo: Arc<ClientProfileViewRepository>,
}

impl VerificationRecoveryService {
    pub fn new(
        pool: PgPool,
        outbox: Arc<dyn VerificationRecoveryOutbox>,
        user_cqrs: Arc<UserCqrsFramework>,
        client_profile_cqrs: Arc<ClientProfileCqrsFramework>,
        user_account_view_repo: Arc<UserAccountViewRepository>,
        client_profile_view_repo: Arc<ClientProfileViewRepository>,
    ) -> Self {
        Self {
            pool,
            outbox,
            user_cqrs,
            client_profile_cqrs,
            user_account_view_repo,
            client_profile_view_repo,
        }
    }

    /// Best-effort fast path invoked by the verification request after the
    /// activation/outbox transaction commits. Failure never reverses success;
    /// the durable worker will retry the same job.
    pub async fn try_process_user(&self, user_id: Uuid) {
        let lease_token = Uuid::new_v4();
        let job = match self
            .outbox
            .claim_for_user(user_id, lease_token, CLAIM_LEASE_SECONDS)
            .await
        {
            Ok(job) => job,
            Err(error) => {
                tracing::error!(
                    user_id = %user_id,
                    ?error,
                    "Could not claim verification recovery job for fast-path processing"
                );
                return;
            }
        };

        if let Some(job) = job {
            if let Err(error) = self.process_claimed_job(job, lease_token).await {
                tracing::error!(
                    user_id = %user_id,
                    ?error,
                    "Fast-path verification recovery could not persist its outcome; lease expiry will allow retry"
                );
            }
        }
    }

    /// Long-running worker. Multiple application instances can run this loop:
    /// SKIP LOCKED plus per-claim lease tokens prevent simultaneous ownership.
    pub async fn run(self: Arc<Self>, mut shutdown: watch::Receiver<bool>) {
        loop {
            if *shutdown.borrow() {
                break;
            }

            match self.process_next().await {
                Ok(true) => continue,
                Ok(false) => {
                    if sleep_or_shutdown(&mut shutdown, POLL_INTERVAL).await {
                        break;
                    }
                }
                Err(error) => {
                    tracing::error!(?error, "Verification recovery worker iteration failed");
                    if sleep_or_shutdown(&mut shutdown, ERROR_POLL_INTERVAL).await {
                        break;
                    }
                }
            }
        }

        tracing::info!("Verification recovery worker stopped");
    }

    async fn process_next(&self) -> Result<bool, AppError> {
        let lease_token = Uuid::new_v4();
        let Some(job) = self
            .outbox
            .claim_next(lease_token, CLAIM_LEASE_SECONDS)
            .await?
        else {
            return Ok(false);
        };

        self.process_claimed_job(job, lease_token).await?;
        Ok(true)
    }

    async fn process_claimed_job(
        &self,
        job: VerificationRecoveryJob,
        lease_token: Uuid,
    ) -> Result<(), AppError> {
        match self.complete_recovery(job.user_id).await {
            Ok(()) => {
                let completed = self.outbox.mark_completed(job.id, lease_token).await?;
                if !completed {
                    tracing::warn!(
                        user_id = %job.user_id,
                        job_id = %job.id,
                        "Verification recovery finished after its lease was lost; another worker owns the job"
                    );
                } else {
                    tracing::info!(
                        user_id = %job.user_id,
                        attempts = job.attempt_count,
                        "Verification recovery completed"
                    );
                }
            }
            Err(error) => {
                let delay = retry_delay_seconds(job.attempt_count);
                let available_at = Utc::now() + ChronoDuration::seconds(delay);
                let error_message = error.to_string();
                let rescheduled = self
                    .outbox
                    .schedule_retry(job.id, lease_token, available_at, &error_message)
                    .await?;

                if rescheduled {
                    tracing::error!(
                        user_id = %job.user_id,
                        job_id = %job.id,
                        attempt = job.attempt_count,
                        retry_after_seconds = delay,
                        error = %error_message,
                        "Verification recovery failed and was scheduled for retry"
                    );
                } else {
                    tracing::warn!(
                        user_id = %job.user_id,
                        job_id = %job.id,
                        "Verification recovery failed after its lease was lost; the current lease owner will decide the next state"
                    );
                }
            }
        }

        Ok(())
    }

    async fn complete_recovery(&self, user_id: Uuid) -> Result<(), AppError> {
        let aggregate_id = user_id.to_string();

        // Both commands are intentionally idempotent. A worker may crash after
        // either event append and repeat the job without duplicating the event.
        self.user_cqrs
            .execute(&aggregate_id, UserAccountCommand::EnsureEmailVerified)
            .await?;

        self.client_profile_cqrs
            .execute(
                &aggregate_id,
                ClientProfileCommand::EnsureProfileInitialized { client_id: user_id },
            )
            .await?;

        self.ensure_projection_is_current(user_id).await
    }

    async fn ensure_projection_is_current(&self, user_id: Uuid) -> Result<(), AppError> {
        let aggregate_id = user_id.to_string();

        let user_view = self
            .user_account_view_repo
            .load(&aggregate_id)
            .await
            .map_err(AppError::internal)?;

        let identity_verified = user_view
            .as_ref()
            .and_then(|view| view.identity.as_ref())
            .is_some_and(|identity| identity.is_email_verified);

        if !identity_verified {
            self.replay_user_projection(&aggregate_id).await?;
        }

        let client_view = self
            .client_profile_view_repo
            .load(&aggregate_id)
            .await
            .map_err(AppError::internal)?;

        let profile_initialized = client_view
            .as_ref()
            .and_then(|view| view.client_profile.as_ref())
            .is_some_and(|profile| profile.is_initialized);

        if !profile_initialized {
            self.replay_client_profile_projection(&aggregate_id).await?;
        }

        // Do not complete the outbox job merely because event append succeeded.
        // The application reads this shared materialized view, so verify both
        // aggregate sections before acknowledging the recovery.
        let final_view = self
            .client_profile_view_repo
            .load(&aggregate_id)
            .await
            .map_err(AppError::internal)?;

        let identity_ready = final_view
            .as_ref()
            .and_then(|view| view.identity.as_ref())
            .is_some_and(|identity| identity.is_email_verified);
        let profile_ready = final_view
            .as_ref()
            .and_then(|view| view.client_profile.as_ref())
            .is_some_and(|profile| profile.is_initialized);

        if !identity_ready || !profile_ready {
            return Err(AppError::internal(std::io::Error::other(
                "verification read model is still missing required state after replay",
            )));
        }

        Ok(())
    }

    async fn replay_user_projection(&self, aggregate_id: &str) -> Result<(), AppError> {
        let dispatch_failed = Arc::new(AtomicBool::new(false));
        let dispatch_failed_for_query = Arc::clone(&dispatch_failed);
        let mut query = GenericQuery::<_, AccountView, UserAccountAggregate>::new(Arc::clone(
            &self.user_account_view_repo,
        ));
        query.use_error_handler(Box::new(move |error| {
            dispatch_failed_for_query.store(true, Ordering::SeqCst);
            tracing::error!(?error, "User-account read-model replay dispatch failed");
        }));

        let mut replay = QueryReplay::new(PostgresEventRepository::new(self.pool.clone()), query);
        let stream_failed = Arc::clone(&dispatch_failed);
        replay.use_error_handler(Box::new(move |error| {
            stream_failed.store(true, Ordering::SeqCst);
            tracing::error!(?error, "User-account event stream replay failed");
        }));

        replay.replay(aggregate_id).await?;
        if dispatch_failed.load(Ordering::SeqCst) {
            return Err(AppError::internal(std::io::Error::other(
                "user-account read-model replay did not apply every event",
            )));
        }

        Ok(())
    }

    async fn replay_client_profile_projection(&self, aggregate_id: &str) -> Result<(), AppError> {
        let dispatch_failed = Arc::new(AtomicBool::new(false));
        let dispatch_failed_for_query = Arc::clone(&dispatch_failed);
        let mut query = GenericQuery::<_, AccountView, ClientProfileAggregate>::new(Arc::clone(
            &self.client_profile_view_repo,
        ));
        query.use_error_handler(Box::new(move |error| {
            dispatch_failed_for_query.store(true, Ordering::SeqCst);
            tracing::error!(?error, "Client-profile read-model replay dispatch failed");
        }));

        let mut replay = QueryReplay::new(PostgresEventRepository::new(self.pool.clone()), query);
        let stream_failed = Arc::clone(&dispatch_failed);
        replay.use_error_handler(Box::new(move |error| {
            stream_failed.store(true, Ordering::SeqCst);
            tracing::error!(?error, "Client-profile event stream replay failed");
        }));

        replay.replay(aggregate_id).await?;
        if dispatch_failed.load(Ordering::SeqCst) {
            return Err(AppError::internal(std::io::Error::other(
                "client-profile read-model replay did not apply every event",
            )));
        }

        Ok(())
    }
}

fn retry_delay_seconds(attempt_count: i32) -> i64 {
    let exponent = attempt_count.clamp(1, 10) as u32;
    (2_i64.saturating_pow(exponent)).min(MAX_RETRY_DELAY_SECONDS)
}

#[cfg(test)]
mod tests {
    use super::retry_delay_seconds;

    #[test]
    fn recovery_retry_backoff_grows_and_is_capped() {
        assert_eq!(retry_delay_seconds(1), 2);
        assert_eq!(retry_delay_seconds(2), 4);
        assert_eq!(retry_delay_seconds(3), 8);
        assert_eq!(retry_delay_seconds(10), 900);
        assert_eq!(retry_delay_seconds(100), 900);
    }
}
