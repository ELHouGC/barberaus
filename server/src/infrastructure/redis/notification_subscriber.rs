use std::{sync::Arc, time::Duration};

use deadpool_redis::redis::{self, Msg, aio::PubSub};
use futures_util::StreamExt;
use tokio::sync::watch;
use uuid::Uuid;

use crate::application::services::{
    notification_realtime_hub::{NotificationRealtimeEvent, NotificationRealtimeHub},
    worker_shutdown::sleep_or_shutdown,
};

use super::notification_wakeup::{NotificationWakeup, decode_notification_wakeup};

const MIN_RECONNECT_DELAY: Duration = Duration::from_secs(1);
const MAX_RECONNECT_DELAY: Duration = Duration::from_secs(30);
const REDIS_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REDIS_SUBSCRIBE_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
enum SubscriberConnectionError {
    #[error("Redis Pub/Sub connection failed: {0}")]
    Redis(#[from] redis::RedisError),
    #[error("Redis Pub/Sub connection attempt timed out")]
    ConnectTimeout,
    #[error("Redis Pub/Sub subscription attempt timed out")]
    SubscribeTimeout,
    #[error("Redis Pub/Sub message stream ended")]
    MessageStreamEnded,
}

/// One subscriber per API process. get_async_pubsub opens a dedicated
/// connection; it never borrows a command connection from the Redis pool.
pub struct RedisNotificationSubscriber {
    client: redis::Client,
    channel_name: String,
    realtime_hub: Arc<NotificationRealtimeHub>,
}

impl RedisNotificationSubscriber {
    pub fn new(
        client: redis::Client,
        channel_name: impl Into<String>,
        realtime_hub: Arc<NotificationRealtimeHub>,
    ) -> Self {
        let channel_name = channel_name.into();
        assert!(
            !channel_name.trim().is_empty(),
            "NOTIFICATION_REDIS_CHANNEL must not be empty"
        );
        Self {
            client,
            channel_name,
            realtime_hub,
        }
    }

    /// Keeps the Redis subscription alive until shutdown. Connection and
    /// stream failures are retried with bounded exponential backoff.
    pub async fn run(&self, mut shutdown: watch::Receiver<bool>) {
        let mut reconnect_delay = MIN_RECONNECT_DELAY;
        let mut connected_once = false;
        loop {
            if *shutdown.borrow() {
                break;
            }

            match self
                .run_connection(
                    &mut shutdown,
                    &mut reconnect_delay,
                    &mut connected_once,
                )
                .await
            {
                Ok(()) => break,
                Err(error) => {
                    tracing::warn!(
                        channel = %self.channel_name,
                        error = %error,
                        retry_in_seconds = reconnect_delay.as_secs(),
                        "Redis notification subscription failed; reconnecting"
                    );
                }
            }

            if sleep_or_shutdown(&mut shutdown, reconnect_delay).await {
                break;
            }
            reconnect_delay = next_reconnect_delay(reconnect_delay);
        }

        tracing::info!(
            channel = %self.channel_name,
            "Redis notification subscriber stopped"
        );
    }

    async fn run_connection(
        &self,
        shutdown: &mut watch::Receiver<bool>,
        reconnect_delay: &mut Duration,
        connected_once: &mut bool,
    ) -> Result<(), SubscriberConnectionError> {
        let mut pubsub: PubSub = tokio::select! {
            _ = wait_for_shutdown(shutdown) => return Ok(()),
            result = tokio::time::timeout(
                REDIS_CONNECT_TIMEOUT,
                self.client.get_async_pubsub(),
            ) => match result {
                Ok(result) => result?,
                Err(_) => return Err(SubscriberConnectionError::ConnectTimeout),
            }
        };

        tokio::select! {
            _ = wait_for_shutdown(shutdown) => return Ok(()),
            result = tokio::time::timeout(
                REDIS_SUBSCRIBE_TIMEOUT,
                pubsub.subscribe(&self.channel_name),
            ) => match result {
                Ok(result) => result?,
                Err(_) => return Err(SubscriberConnectionError::SubscribeTimeout),
            }
        }

        *reconnect_delay = MIN_RECONNECT_DELAY;
        if *connected_once {
            let local_sse_clients = self.realtime_hub.publish_resync_all();
            tracing::warn!(
                channel = %self.channel_name,
                local_sse_clients,
                "Redis notification subscriber reconnected; local SSE clients must resync their inbox"
            );
        }
        *connected_once = true;
        tracing::info!(
            channel = %self.channel_name,
            "Redis notification subscriber connected"
        );

        let mut messages = pubsub.on_message();
        loop {
            tokio::select! {
                _ = wait_for_shutdown(shutdown) => return Ok(()),
                message = messages.next() => match message {
                    Some(message) => self.handle_message(message),
                    None => return Err(SubscriberConnectionError::MessageStreamEnded),
                }
            }
        }
    }

    fn handle_message(&self, message: Msg) {
        match decode_notification_wakeup(
            message.get_channel_name(),
            &self.channel_name,
            message.get_payload_bytes(),
        ) {
            Ok(wakeup) => {
                let local_sse_clients = self.realtime_hub.publish(
                    wakeup.recipient_user_id,
                    wakeup.workspace_scope,
                    NotificationRealtimeEvent::Notification {
                        notification_id: wakeup.notification_id,
                    },
                );
                tracing::debug!(
                    notification_id = %wakeup.notification_id,
                    recipient_user_id = %wakeup.recipient_user_id,
                    workspace_scope = ?wakeup.workspace_scope,
                    local_sse_clients,
                    "Routed validated Redis notification wake-up to local SSE clients"
                );
            }
            Err(error) => {
                tracing::warn!(
                    channel = message.get_channel_name(),
                    error = %error,
                    "Discarding invalid Redis notification wake-up"
                );
            }
        }
    }
}

async fn wait_for_shutdown(shutdown: &mut watch::Receiver<bool>) {
    loop {
        if *shutdown.borrow() {
            return;
        }
        if shutdown.changed().await.is_err() {
            return;
        }
    }
}

fn next_reconnect_delay(current: Duration) -> Duration {
    current.saturating_mul(2).min(MAX_RECONNECT_DELAY)
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use deadpool_redis::redis;
    use tokio::{sync::watch, time::timeout};
    use uuid::Uuid;

    use super::{
        MAX_RECONNECT_DELAY, MIN_RECONNECT_DELAY, NotificationWakeup,
        RedisNotificationSubscriber, next_reconnect_delay,
    };
    use crate::{
        application::services::notification_realtime_hub::NotificationRealtimeHub,
        domain::user::active_workspace::ActiveWorkspace,
    };

    #[test]
    fn reconnect_backoff_doubles_and_is_capped() {
        let delays = [
            Duration::from_secs(2),
            Duration::from_secs(4),
            Duration::from_secs(8),
            Duration::from_secs(16),
            Duration::from_secs(30),
            Duration::from_secs(30),
        ];
        let mut delay = MIN_RECONNECT_DELAY;
        for expected in delays {
            delay = next_reconnect_delay(delay);
            assert_eq!(delay, expected);
        }
        assert_eq!(delay, MAX_RECONNECT_DELAY);
    }

    #[test]
    fn reconnect_backoff_never_exceeds_the_cap() {
        assert_eq!(
            next_reconnect_delay(MAX_RECONNECT_DELAY),
            MAX_RECONNECT_DELAY
        );
    }

    /// This test intentionally kills every Pub/Sub connection on TEST_REDIS_URL.
    /// Point it at an isolated, disposable Redis 7+ instance, never a shared dev
    /// or production Redis service.
    #[tokio::test]
    #[ignore = "requires an isolated disposable Redis 7+ instance via TEST_REDIS_URL"]
    async fn reconnects_after_redis_terminates_the_pubsub_connection() {
        let redis_url = std::env::var("TEST_REDIS_URL")
            .expect("TEST_REDIS_URL must point to an isolated Redis test instance");
        let client = redis::Client::open(redis_url.as_str()).expect("valid Redis URL");
        let mut commands = client
            .get_multiplexed_async_connection()
            .await
            .expect("connect to test Redis");

        let channel = format!("barberaus:test:notification-reconnect:{}", Uuid::new_v4());
        let user_id = Uuid::new_v4();
        let hub = Arc::new(NotificationRealtimeHub::new());
        let mut stream = hub.subscribe(user_id, ActiveWorkspace::Barber);
        let subscriber = RedisNotificationSubscriber::new(
            client.clone(),
            channel.clone(),
            Arc::clone(&hub),
        );
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let task = tokio::spawn(async move {
            subscriber.run(shutdown_rx).await;
        });

        assert!(
            wait_for_subscriber_count(&mut commands, &channel, 1).await,
            "subscriber did not establish its initial Redis subscription"
        );

        let first_id = Uuid::new_v4();
        publish_wakeup(&mut commands, &channel, user_id, first_id).await;
        let first = timeout(Duration::from_secs(5), stream.recv())
            .await
            .expect("first wake-up timed out")
            .expect("first wake-up should reach the local fan-out");
        assert_eq!(
            first,
            super::NotificationRealtimeEvent::Notification {
                notification_id: first_id
            }
        );

        let killed_connections: i64 = redis::cmd("CLIENT")
            .arg("KILL")
            .arg("TYPE")
            .arg("PUBSUB")
            .query_async(&mut commands)
            .await
            .expect("terminate active Pub/Sub connections");
        assert!(
            killed_connections >= 1,
            "Redis should have terminated the subscriber connection"
        );

        assert!(
            wait_for_subscriber_count(&mut commands, &channel, 0).await,
            "Redis did not report the terminated subscription"
        );
        assert!(
            wait_for_subscriber_count(&mut commands, &channel, 1).await,
            "subscriber did not reconnect and resubscribe"
        );

        assert_eq!(
            timeout(Duration::from_secs(5), stream.recv())
                .await
                .expect("reconnect resync event timed out")
                .expect("reconnect resync event should reach the local fan-out"),
            super::NotificationRealtimeEvent::ResyncRequired
        );

        let second_id = Uuid::new_v4();
        publish_wakeup(&mut commands, &channel, user_id, second_id).await;
        assert_eq!(
            timeout(Duration::from_secs(5), stream.recv())
                .await
                .expect("post-reconnect wake-up timed out")
                .expect("post-reconnect wake-up should reach the local fan-out"),
            super::NotificationRealtimeEvent::Notification {
                notification_id: second_id
            }
        );

        let _ = shutdown_tx.send(true);
        timeout(Duration::from_secs(5), task)
            .await
            .expect("subscriber did not shut down")
            .expect("subscriber task panicked");
    }

    async fn wait_for_subscriber_count(
        commands: &mut redis::aio::MultiplexedConnection,
        channel: &str,
        expected: i64,
    ) -> bool {
        timeout(Duration::from_secs(20), async {
            loop {
                let (_channel, subscribers): (String, i64) = redis::cmd("PUBSUB")
                    .arg("NUMSUB")
                    .arg(channel)
                    .query_async(&mut *commands)
                    .await
                    .expect("query Redis channel subscriber count");
                if subscribers == expected {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .is_ok()
    }

    async fn publish_wakeup(
        commands: &mut redis::aio::MultiplexedConnection,
        channel: &str,
        recipient_user_id: Uuid,
        notification_id: Uuid,
    ) {
        let payload = serde_json::to_vec(&NotificationWakeup {
            notification_id,
            recipient_user_id,
            workspace_scope: ActiveWorkspace::Barber,
        })
        .expect("serialize test wake-up");
        let _: i64 = redis::cmd("PUBLISH")
            .arg(channel)
            .arg(payload)
            .query_async(&mut *commands)
            .await
            .expect("publish test wake-up");
    }
}
