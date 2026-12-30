use std::{sync::Arc, time::Duration as StdDuration};

use chrono::{Duration as ChronoDuration, Utc};
use tokio::sync::watch;
use uuid::Uuid;

use crate::application::ports::{
    notification::{NotificationDeliveryChannel, NotificationDispatcher, NotificationOutbox},
    repo_error::RepoError,
};

use super::worker_shutdown::sleep_or_shutdown;

const CLAIM_LEASE_SECONDS: i64 = 300;
const POLL_INTERVAL: StdDuration = StdDuration::from_secs(2);
const ERROR_POLL_INTERVAL: StdDuration = StdDuration::from_secs(5);
const MAX_RETRY_DELAY_SECONDS: i64 = 15 * 60;

/// Runs one delivery channel only. Realtime and push get independent worker
/// instances, claims, retries and operational failure domains while sharing
/// the same PostgreSQL outbox table.
pub struct NotificationOutboxWorker {
    channel: NotificationDeliveryChannel,
    outbox: Arc<dyn NotificationOutbox>,
    dispatcher: Arc<dyn NotificationDispatcher>,
}

impl NotificationOutboxWorker {
    pub fn new(
        channel: NotificationDeliveryChannel,
        outbox: Arc<dyn NotificationOutbox>,
        dispatcher: Arc<dyn NotificationDispatcher>,
    ) -> Self {
        assert_eq!(
            channel,
            dispatcher.channel(),
            "notification worker and dispatcher channels must match"
        );

        Self {
            channel,
            outbox,
            dispatcher,
        }
    }

    /// Multiple instances of the same channel worker may run concurrently.
    /// PostgreSQL SKIP LOCKED and lease tokens coordinate ownership.
    ///
    /// Shutdown stops new claims immediately after the current iteration and
    /// interrupts idle/error polling. A claimed dispatch is allowed to finish;
    /// if the process is forcibly stopped, the database lease makes it
    /// recoverable by another worker after expiry.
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
                    tracing::error!(
                        channel = self.channel.as_db_value(),
                        ?error,
                        "Notification outbox worker iteration failed"
                    );
                    if sleep_or_shutdown(&mut shutdown, ERROR_POLL_INTERVAL).await {
                        break;
                    }
                }
            }
        }

        tracing::info!(
            channel = self.channel.as_db_value(),
            "Notification outbox worker stopped"
        );
    }

    async fn process_next(&self) -> Result<bool, RepoError> {
        let lease_token = Uuid::new_v4();
        let Some(job) = self
            .outbox
            .claim_next(self.channel, lease_token, CLAIM_LEASE_SECONDS)
            .await?
        else {
            return Ok(false);
        };

        match self.dispatcher.dispatch(&job).await {
            Ok(()) => {
                let completed = self.outbox.mark_completed(job.id, lease_token).await?;
                if completed {
                    tracing::info!(
                        channel = self.channel.as_db_value(),
                        notification_id = %job.notification_id,
                        attempt = job.attempt_count,
                        "Notification delivery dispatched"
                    );
                } else {
                    tracing::warn!(
                        channel = self.channel.as_db_value(),
                        notification_id = %job.notification_id,
                        "Notification dispatch finished after its lease was lost"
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
                        channel = self.channel.as_db_value(),
                        notification_id = %job.notification_id,
                        attempt = job.attempt_count,
                        retry_after_seconds = delay,
                        error = %error_message,
                        "Notification delivery failed and was scheduled for retry"
                    );
                } else {
                    tracing::warn!(
                        channel = self.channel.as_db_value(),
                        notification_id = %job.notification_id,
                        "Notification delivery failed after its lease was lost"
                    );
                }
            }
        }

        Ok(true)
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
    fn notification_retry_backoff_grows_and_is_capped() {
        assert_eq!(retry_delay_seconds(1), 2);
        assert_eq!(retry_delay_seconds(2), 4);
        assert_eq!(retry_delay_seconds(3), 8);
        assert_eq!(retry_delay_seconds(10), 900);
        assert_eq!(retry_delay_seconds(100), 900);
    }
}
