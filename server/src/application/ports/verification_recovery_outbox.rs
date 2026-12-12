use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::repo_error::RepoError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationRecoveryJob {
    pub id: Uuid,
    pub user_id: Uuid,
    pub attempt_count: i32,
}

#[async_trait]
pub trait VerificationRecoveryOutbox: Send + Sync {
    /// Atomically claim the oldest due job. The lease token must be unique per claim.
    async fn claim_next(
        &self,
        lease_token: Uuid,
        lease_seconds: i64,
    ) -> Result<Option<VerificationRecoveryJob>, RepoError>;

    /// Fast-path claim used immediately after verification commits.
    async fn claim_for_user(
        &self,
        user_id: Uuid,
        lease_token: Uuid,
        lease_seconds: i64,
    ) -> Result<Option<VerificationRecoveryJob>, RepoError>;

    /// A false result means this worker no longer owns the lease.
    async fn mark_completed(
        &self,
        job_id: Uuid,
        lease_token: Uuid,
    ) -> Result<bool, RepoError>;

    /// Return a failed job to the pending queue with a durable retry time.
    async fn schedule_retry(
        &self,
        job_id: Uuid,
        lease_token: Uuid,
        available_at: DateTime<Utc>,
        last_error: &str,
    ) -> Result<bool, RepoError>;
}
