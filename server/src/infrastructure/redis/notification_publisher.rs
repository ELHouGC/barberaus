use deadpool_redis::{Pool, redis::cmd};
use serde::Serialize;

use crate::{
    application::ports::notification::{
        NotificationDeliveryChannel, NotificationDispatchError, NotificationDispatcher,
        NotificationOutboxJob,
    },
    domain::user::active_workspace::ActiveWorkspace,
};

/// Redis message is deliberately a wake-up/routing envelope, not notification
/// content. PostgreSQL remains authoritative and clients fetch the inbox via REST.
#[derive(Serialize)]
struct NotificationWakeup {
    notification_id: uuid::Uuid,
    recipient_user_id: uuid::Uuid,
    workspace_scope: ActiveWorkspace,
}

pub struct RedisNotificationDispatcher {
    pool: Pool,
    channel_name: String,
}

impl RedisNotificationDispatcher {
    pub fn new(pool: Pool, channel_name: impl Into<String>) -> Self {
        Self {
            pool,
            channel_name: channel_name.into(),
        }
    }
}

#[async_trait::async_trait]
impl NotificationDispatcher for RedisNotificationDispatcher {
    fn channel(&self) -> NotificationDeliveryChannel {
        NotificationDeliveryChannel::Realtime
    }

    async fn dispatch(
        &self,
        job: &NotificationOutboxJob,
    ) -> Result<(), NotificationDispatchError> {
        let message = serde_json::to_string(&NotificationWakeup {
            notification_id: job.notification_id,
            recipient_user_id: job.recipient_user_id,
            workspace_scope: job.workspace_scope,
        })?;

        let mut connection = self.pool.get().await?;
        // A publish with zero subscribers is still a successful ephemeral
        // signal attempt. Offline clients recover from the PostgreSQL inbox.
        let _: i64 = cmd("PUBLISH")
            .arg(&self.channel_name)
            .arg(message)
            .query_async(&mut connection)
            .await?;

        Ok(())
    }
}
