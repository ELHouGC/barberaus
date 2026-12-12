use std::{sync::Arc, time::Duration as StdDuration};

use chrono::{Duration as ChronoDuration, Utc};
use serde_json::Value;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::{
    application::{
        ports::avatar_asset_cleanup_outbox::{
            AvatarAssetCleanupJob, AvatarAssetCleanupOutbox,
        },
        services::cloudinary_service::CloudinaryService,
    },
    transport::dto::avatar_url::{AvatarPolicy, AvatarUrl},
};

const CLAIM_LEASE_SECONDS: i64 = 300;
const POLL_INTERVAL: StdDuration = StdDuration::from_secs(2);
const ERROR_POLL_INTERVAL: StdDuration = StdDuration::from_secs(5);
const MAX_RETRY_DELAY_SECONDS: i64 = 15 * 60;
const AVATAR_MUTATION_LOCK_NAMESPACE: i32 = 73129;

#[derive(Debug, Clone, PartialEq, Eq)]
enum CleanupOutcome {
    Deleted,
    SkippedBecauseReattached,
    SkippedInvalidAsset(String),
}

/// Deletes removed avatar assets from Cloudinary through a durable PostgreSQL
/// outbox. AvatarRemoved and outbox insertion share the event-store transaction
/// through a database trigger, so process failure cannot lose the cleanup task.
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

    pub async fn run(self: Arc<Self>) {
        loop {
            match self.process_next().await {
                Ok(true) => continue,
                Ok(false) => tokio::time::sleep(POLL_INTERVAL).await,
                Err(error) => {
                    tracing::error!(error = %error, "Avatar asset cleanup worker iteration failed");
                    tokio::time::sleep(ERROR_POLL_INTERVAL).await;
                }
            }
        }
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
        match self.destroy_if_unreferenced(&job).await {
            Ok(CleanupOutcome::Deleted) => {
                let completed = self
                    .outbox
                    .mark_completed(job.id, lease_token)
                    .await
                    .map_err(|error| error.to_string())?;
                if completed {
                    tracing::info!(
                        user_id = %job.user_id,
                        event_sequence = job.source_event_sequence,
                        attempts = job.attempt_count,
                        "Cloudinary avatar asset deleted"
                    );
                } else {
                    tracing::warn!(
                        job_id = job.id,
                        "Avatar cleanup completed after its lease was lost"
                    );
                }
            }
            Ok(CleanupOutcome::SkippedBecauseReattached) => {
                let skipped = self
                    .outbox
                    .mark_skipped(
                        job.id,
                        lease_token,
                        "asset is referenced by the latest AvatarUpdated event",
                    )
                    .await
                    .map_err(|error| error.to_string())?;
                if skipped {
                    tracing::info!(
                        user_id = %job.user_id,
                        event_sequence = job.source_event_sequence,
                        "Skipped Cloudinary deletion because the asset was reattached"
                    );
                }
            }
            Ok(CleanupOutcome::SkippedInvalidAsset(reason)) => {
                let skipped = self
                    .outbox
                    .mark_skipped(job.id, lease_token, &reason)
                    .await
                    .map_err(|error| error.to_string())?;
                if skipped {
                    tracing::error!(
                        user_id = %job.user_id,
                        event_sequence = job.source_event_sequence,
                        reason = %reason,
                        "Skipped Cloudinary cleanup because the stored avatar URL failed ownership validation"
                    );
                }
            }
            Err(error) => {
                let delay = retry_delay_seconds(job.attempt_count);
                let available_at = Utc::now() + ChronoDuration::seconds(delay);
                let rescheduled = self
                    .outbox
                    .schedule_retry(
                        job.id,
                        lease_token,
                        available_at,
                        &error,
                    )
                    .await
                    .map_err(|repo_error| repo_error.to_string())?;

                if rescheduled {
                    tracing::error!(
                        user_id = %job.user_id,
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

    /// Verify the event-sourced current avatar and perform deletion while
    /// holding the same PostgreSQL advisory lock used by AvatarUpdated and
    /// AvatarRemoved event inserts. This closes the re-attach/delete race.
    async fn destroy_if_unreferenced(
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

        let latest = sqlx::query(
            r#"
            SELECT event_type, payload
            FROM events
            WHERE aggregate_type = 'ClientProfile'
              AND aggregate_id = $1
              AND event_type IN ('AvatarUpdated', 'AvatarRemoved')
            ORDER BY sequence DESC
            LIMIT 1
            "#,
        )
        .bind(&aggregate_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|error| format!("could not inspect latest avatar event: {error}"))?;

        let Some(latest) = latest else {
            return Err("no avatar mutation event exists for cleanup job".to_string());
        };

        let event_type: String = latest
            .try_get("event_type")
            .map_err(|error| format!("could not read latest avatar event type: {error}"))?;
        let payload: Value = latest
            .try_get("payload")
            .map_err(|error| format!("could not read latest avatar event payload: {error}"))?;

        let currently_referenced = event_type == "AvatarUpdated"
            && payload
                .get("AvatarUpdated")
                .and_then(|event| event.get("avatar_url"))
                .and_then(Value::as_str)
                == Some(job.asset_url.as_str());

        if currently_referenced {
            tx.commit()
                .await
                .map_err(|error| format!("could not finish avatar cleanup check: {error}"))?;
            return Ok(CleanupOutcome::SkippedBecauseReattached);
        }

        // Validate before issuing a destructive provider request. Legacy or
        // corrupted event data must never widen the deletion scope.
        let policy = AvatarPolicy {
            cloud_name: &self.cloudinary.cloud_name,
            owner: job.user_id,
        };
        if let Err(error) = AvatarUrl::parse(&job.asset_url, &policy) {
            tx.commit()
                .await
                .map_err(|commit_error| format!("could not finish invalid avatar cleanup check: {commit_error}"))?;
            return Ok(CleanupOutcome::SkippedInvalidAsset(format!(
                "stored avatar URL failed owner/cloud validation: {error}"
            )));
        }

        // Do not release the advisory lock between checking the event stream
        // and calling Cloudinary. A concurrent profile update will wait until
        // the remote deletion finishes, then append its own event.
        self.cloudinary
            .destroy_avatar(&job.asset_url, job.user_id)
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
    use super::{retry_delay_seconds, CleanupOutcome};

    #[test]
    fn avatar_cleanup_retry_backoff_grows_and_is_capped() {
        assert_eq!(retry_delay_seconds(1), 2);
        assert_eq!(retry_delay_seconds(2), 4);
        assert_eq!(retry_delay_seconds(3), 8);
        assert_eq!(retry_delay_seconds(10), 900);
        assert_eq!(retry_delay_seconds(100), 900);
    }

    #[test]
    fn cleanup_outcomes_are_explicit() {
        assert_ne!(
            CleanupOutcome::Deleted,
            CleanupOutcome::SkippedBecauseReattached
        );
    }
}
