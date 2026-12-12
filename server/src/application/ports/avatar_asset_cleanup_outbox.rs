use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::repo_error::RepoError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvatarAssetCleanupJob {
    pub id: i64,
    pub user_id: Uuid,
    pub source_event_sequence: i64,
    pub asset_url: String,
    pub attempt_count: i32,
}

#[async_trait]
pub trait AvatarAssetCleanupOutbox: Send + Sync {
    async fn claim_next(
        &self,
        lease_token: Uuid,
        lease_seconds: i64,
    ) -> Result<Option<AvatarAssetCleanupJob>, RepoError>;

    async fn mark_completed(&self, job_id: i64, lease_token: Uuid)
        -> Result<bool, RepoError>;

    async fn mark_skipped(&self, job_id: i64, lease_token: Uuid, reason: &str)
        -> Result<bool, RepoError>;

    async fn schedule_retry(
        &self,
        job_id: i64,
        lease_token: Uuid,
        available_at: DateTime<Utc>,
        last_error: &str,
    ) -> Result<bool, RepoError>;
}
