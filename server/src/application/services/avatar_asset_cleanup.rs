use std::{sync::Arc, time::Duration as StdDuration};

use chrono::{Duration as ChronoDuration, Utc};
use sqlx::{PgPool, Row};
use tokio::sync::watch;
use uuid::Uuid;

use crate::{
    application::{
        ports::avatar_asset_cleanup_outbox::{AvatarAssetCleanupJob, AvatarAssetCleanupOutbox},
        services::cloudinary_service::CloudinaryService,
    },
    transport::dto::avatar_url::{AvatarPolicy, AvatarUrl},
};

use super::worker_shutdown::sleep_or_shutdown;

const CLAIM_LEASE_SECONDS: i64 = 300;
const POLL_INTERVAL: StdDuration = StdDuration::from_secs(2);
const ERROR_POLL_INTERVAL: StdDuration = StdDuration::from_secs(5);
const MAX_RETRY_DELAY_SECONDS: i64 = 15 * 60;
const AVATAR_MUTATION_LOCK_NAMESPACE: i32 = 73129;

#[derive(Debug, Clone, PartialEq, Eq)]
enum CleanupOutcome {
    Deleted,
    SkippedInvalidAsset(String),
}

/// Deletes only assets explicitly marked deletion_pending. Replacements merely
/// change avatar_assets.is_selected and leave the previous saved photo intact.
pub struct AvatarAssetCleanupService {
    pool: PgPool,
    outbox: Arc<dyn AvatarAssetCleanupOutbox>,
    cloudinary: Arc<CloudinaryService>,
}

impl AvatarAssetCleanupService {
    pub fn new(
        pool: PgPool,
        outbox: Arc<dyn AvatarAssetCleanupOutbox>,
        cloudinary: Arc<CloudinaryService>,
    ) -> Self {
        Self {
            pool,
            outbox,
            cloudinary,
        }
    }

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
                    tracing::error!(error = %error, "Avatar asset cleanup worker iteration failed");
                    if sleep_or_shutdown(&mut shutdown, ERROR_POLL_INTERVAL).await {
                        break;
                    }
                }
            }
        }

        tracing::info!("Avatar asset cleanup worker stopped");
    }

    async fn process_next(&self) -> Result<bool, String> {
        let lease_token = Uuid::new_v4();
        let Some(job) = self
            .outbox
            .claim_next(lease_token, CLAIM_LEASE_SECONDS)
            .await
            .map_err(|error| error.to_string())?
        else {
            return Ok(false);
        };

        self.process_claimed_job(job, lease_token).await?;
        Ok(true)
    }

    async fn process_claimed_job(
        &self,
        job: AvatarAssetCleanupJob,
        lease_token: Uuid,
    ) -> Result<(), String> {
        match self.destroy_explicitly_deleted_asset(&job).await {
            Ok(CleanupOutcome::Deleted) => {
                let completed = self
                    .outbox
                    .mark_completed(job.id, job.asset_id, lease_token)
                    .await
                    .map_err(|error| error.to_string())?;
                if completed {
                    tracing::info!(
                        user_id = %job.user_id,
                        asset_id = %job.asset_id,
                        event_sequence = job.source_event_sequence,
                        attempts = job.attempt_count,
                        "Cloudinary avatar asset permanently deleted"
                    );
                } else {
                    tracing::warn!(
                        job_id = job.id,
                        asset_id = %job.asset_id,
                        "Avatar cleanup completed remotely after its lease or asset state changed"
                    );
                }
            }
            Ok(CleanupOutcome::SkippedInvalidAsset(reason)) => {
                let skipped = self
                    .outbox
                    .mark_skipped(job.id, job.asset_id, lease_token, &reason)
                    .await
                    .map_err(|error| error.to_string())?;
                if skipped {
                    tracing::error!(
                        user_id = %job.user_id,
                        asset_id = %job.asset_id,
                        event_sequence = job.source_event_sequence,
                        reason = %reason,
                        "Skipped Cloudinary cleanup because the saved asset URL failed ownership validation"
                    );
                }
            }
            Err(error) => {
                let delay = retry_delay_seconds(job.attempt_count);
                let available_at = Utc::now() + ChronoDuration::seconds(delay);
                let rescheduled = self
                    .outbox
                    .schedule_retry(job.id, lease_token, available_at, &error)
                    .await
                    .map_err(|repo_error| repo_error.to_string())?;

                if rescheduled {
                    tracing::error!(
                        user_id = %job.user_id,
                        asset_id = %job.asset_id,
                        event_sequence = job.source_event_sequence,
                        attempt = job.attempt_count,
                        retry_after_seconds = delay,
                        error = %error,
                        "Cloudinary avatar deletion failed and was scheduled for retry"
                    );
                }
            }
        }

        Ok(())
    }

    /// The advisory lock serializes delete processing with avatar changes.
    /// The selected flag and deletion_pending status are written by the event
    /// trigger in the same transaction as AvatarRemoved.
    async fn destroy_explicitly_deleted_asset(
        &self,
        job: &AvatarAssetCleanupJob,
    ) -> Result<CleanupOutcome, String> {
        let aggregate_id = job.user_id.to_string();
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|error| format!("could not start avatar cleanup transaction: {error}"))?;

        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1), $2)")
            .bind(&aggregate_id)
            .bind(AVATAR_MUTATION_LOCK_NAMESPACE)
            .execute(&mut *tx)
            .await
            .map_err(|error| format!("could not acquire avatar mutation lock: {error}"))?;

        let row = sqlx::query(
            r#"
            SELECT asset_url, status, is_selected
            FROM avatar_assets
            WHERE id = $1 AND user_id = $2
            FOR UPDATE
            "#,
        )
        .bind(job.asset_id)
        .bind(job.user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|error| format!("could not inspect saved avatar asset: {error}"))?
        .ok_or_else(|| "saved avatar asset no longer exists".to_string())?;

        let asset_url: String = row
            .try_get("asset_url")
            .map_err(|error| format!("could not read saved avatar URL: {error}"))?;
        let status: String = row
            .try_get("status")
            .map_err(|error| format!("could not read saved avatar status: {error}"))?;
        let is_selected: bool = row
            .try_get("is_selected")
            .map_err(|error| format!("could not read saved avatar selection: {error}"))?;

        if status != "deletion_pending" {
            return Err(format!(
                "cleanup job points to asset {} in unexpected state {status}",
                job.asset_id
            ));
        }
        if is_selected {
            return Err(format!(
                "refusing to delete selected avatar asset {}",
                job.asset_id
            ));
        }

        // Re-validate at the destructive boundary. The database stores only
        // URLs that passed request validation, but a corrupted row must not
        // widen the Cloudinary deletion scope.
        let policy = AvatarPolicy {
            cloud_name: &self.cloudinary.cloud_name,
            owner: job.user_id,
        };
        if let Err(error) = AvatarUrl::parse(&asset_url, &policy) {
            tx.commit().await.map_err(|commit_error| {
                format!("could not finish invalid avatar cleanup check: {commit_error}")
            })?;
            return Ok(CleanupOutcome::SkippedInvalidAsset(format!(
                "stored avatar URL failed owner/cloud validation: {error}"
            )));
        }

        // Keep the per-user mutation lock through the remote call. A profile
        // update cannot re-select this deletion-pending asset while it is being
        // removed. A retry after a crash is safe: Cloudinary not-found is success.
        self.cloudinary
            .destroy_avatar(&asset_url, job.user_id)
            .await?;

        tx.commit()
            .await
            .map_err(|error| format!("could not commit avatar cleanup transaction: {error}"))?;

        Ok(CleanupOutcome::Deleted)
    }
}

fn retry_delay_seconds(attempt_count: i32) -> i64 {
    let exponent = attempt_count.clamp(1, 10) as u32;
    (2_i64.saturating_pow(exponent)).min(MAX_RETRY_DELAY_SECONDS)
}

#[cfg(test)]
mod tests {
    use super::{CleanupOutcome, retry_delay_seconds};

    #[test]
    fn avatar_cleanup_retry_backoff_grows_and_is_capped() {
        assert_eq!(retry_delay_seconds(1), 2);
        assert_eq!(retry_delay_seconds(2), 4);
        assert_eq!(retry_delay_seconds(3), 8);
        assert_eq!(retry_delay_seconds(10), 900);
        assert_eq!(retry_delay_seconds(100), 900);
    }

    #[test]
    fn cleanup_outcomes_only_include_real_deletion_or_invalid_saved_asset() {
        assert_ne!(
            CleanupOutcome::Deleted,
            CleanupOutcome::SkippedInvalidAsset("invalid".to_string())
        );
    }
}
