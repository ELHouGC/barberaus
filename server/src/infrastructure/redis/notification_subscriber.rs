use std::time::Duration;

use deadpool_redis::redis::{self, Msg, aio::PubSub};
use futures_util::StreamExt;
use tokio::sync::watch;

use crate::application::services::worker_shutdown::sleep_or_shutdown;

use super::notification_wakeup::decode_notification_wakeup;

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
}

impl RedisNotificationSubscriber {
    pub fn new(client: redis::Client, channel_name: impl Into<String>) -> Self {
        let channel_name = channel_name.into();
        assert!(
            !channel_name.trim().is_empty(),
            "NOTIFICATION_REDIS_CHANNEL must not be empty"
        );
        Self {
            client,
            channel_name,
        }
    }

    /// Keeps the Redis subscription alive until shutdown. Connection and
    /// stream failures are retried with bounded exponential backoff.
    pub async fn run(&self, mut shutdown: watch::Receiver<bool>) {
        let mut reconnect_delay = MIN_RECONNECT_DELAY;
        loop {
            if *shutdown.borrow() {
                break;
            }

            match self
                .run_connection(&mut shutdown, &mut reconnect_delay)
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
                // The next delivery slice connects this validated envelope
                // to authenticated per-instance client fan-out.
                tracing::debug!(
                    notification_id = %wakeup.notification_id,
                    recipient_user_id = %wakeup.recipient_user_id,
                    workspace_scope = ?wakeup.workspace_scope,
                    "Received validated Redis notification wake-up"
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
    use std::time::Duration;

    use super::{MAX_RECONNECT_DELAY, MIN_RECONNECT_DELAY, next_reconnect_delay};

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
}
