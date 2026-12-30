use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

use crate::domain::user::active_workspace::ActiveWorkspace;

use super::repo_error::RepoError;

/// Errors from an external delivery provider. The worker persists the message
/// for diagnostics and schedules the outbox job for retry.
pub type NotificationDispatchError = Box<dyn std::error::Error + Send + Sync>;

/// One durable inbox item for one account in one broad application workspace.
///
/// Shop membership, manager, ownership and branch-assignment notifications
/// always use ActiveWorkspace::Barber. Client-domain notifications use Client.
/// Workspace is part of the storage identity, not merely a client-side filter.
#[derive(Debug, Clone, PartialEq)]
pub struct NewNotification {
    pub id: Uuid,
    pub recipient_user_id: Uuid,
    pub workspace_scope: ActiveWorkspace,
    pub notification_type: String,
    pub payload: Value,
    pub source_aggregate_type: String,
    pub source_aggregate_id: String,
    pub source_event_sequence: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NotificationRecord {
    pub id: Uuid,
    pub notification_type: String,
    pub payload: Value,
    pub created_at: DateTime<Utc>,
    pub read_at: Option<DateTime<Utc>>,
}

/// Stable descending-pagination cursor. The ID breaks ties when multiple
/// notifications share the same creation timestamp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationCursor {
    pub created_at: DateTime<Utc>,
    pub id: Uuid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationDeliveryChannel {
    Realtime,
    Push,
}

impl NotificationDeliveryChannel {
    pub fn as_db_value(self) -> &'static str {
        match self {
            Self::Realtime => "realtime",
            Self::Push => "push",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationOutboxJob {
    pub id: Uuid,
    pub notification_id: Uuid,
    pub recipient_user_id: Uuid,
    pub workspace_scope: ActiveWorkspace,
    pub delivery_channel: NotificationDeliveryChannel,
    pub attempt_count: i32,
}

/// A channel-specific adapter. Each delivery worker is constructed with one
/// dispatcher and can only claim jobs for that dispatcher's channel.
#[async_trait]
pub trait NotificationDispatcher: Send + Sync {
    fn channel(&self) -> NotificationDeliveryChannel;

    async fn dispatch(
        &self,
        job: &NotificationOutboxJob,
    ) -> Result<(), NotificationDispatchError>;
}

/// Read operations are always scoped by both the authenticated account and
/// its active workspace. Implementations must not accept a client-provided
/// account identity in place of the authenticated user ID.
#[async_trait]
pub trait NotificationRepository: Send + Sync {
    async fn list_for_user(
        &self,
        user_id: Uuid,
        workspace_scope: ActiveWorkspace,
        cursor: Option<NotificationCursor>,
        page_size: i64,
    ) -> Result<Vec<NotificationRecord>, RepoError>;

    async fn unread_count(
        &self,
        user_id: Uuid,
        workspace_scope: ActiveWorkspace,
    ) -> Result<i64, RepoError>;

    /// Mark as read is idempotent. Returns false only when the notification
    /// does not belong to this account/workspace pair.
    async fn mark_read(
        &self,
        user_id: Uuid,
        workspace_scope: ActiveWorkspace,
        notification_id: Uuid,
    ) -> Result<bool, RepoError>;
}

/// Durable dispatch claims are leased so multiple instances of the same
/// channel worker can run safely. A worker cannot claim another channel's jobs.
/// A stale worker cannot acknowledge or reschedule a job after another worker
/// has acquired its expired lease.
#[async_trait]
pub trait NotificationOutbox: Send + Sync {
    async fn claim_next(
        &self,
        channel: NotificationDeliveryChannel,
        lease_token: Uuid,
        lease_seconds: i64,
    ) -> Result<Option<NotificationOutboxJob>, RepoError>;

    async fn mark_completed(&self, job_id: Uuid, lease_token: Uuid) -> Result<bool, RepoError>;

    async fn schedule_retry(
        &self,
        job_id: Uuid,
        lease_token: Uuid,
        available_at: DateTime<Utc>,
        last_error: &str,
    ) -> Result<bool, RepoError>;
}
