use std::time::Duration;

use tokio::sync::watch;

/// Wait for the polling delay, but wake immediately when application shutdown
/// is requested. A closed shutdown channel is treated as a shutdown request.
pub async fn sleep_or_shutdown(shutdown: &mut watch::Receiver<bool>, delay: Duration) -> bool {
    if *shutdown.borrow() {
        return true;
    }

    tokio::select! {
        _ = tokio::time::sleep(delay) => false,
        changed = shutdown.changed() => changed.is_err() || *shutdown.borrow(),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::sync::watch;

    use super::sleep_or_shutdown;

    #[tokio::test]
    async fn shutdown_is_observed_before_another_poll() {
        let (sender, mut receiver) = watch::channel(false);
        sender.send(true).expect("send shutdown signal");

        assert!(sleep_or_shutdown(&mut receiver, Duration::from_secs(60)).await);
    }

    #[tokio::test]
    async fn shutdown_interrupts_the_idle_poll_delay() {
        let (sender, mut receiver) = watch::channel(false);
        let waiter =
            tokio::spawn(
                async move { sleep_or_shutdown(&mut receiver, Duration::from_secs(60)).await },
            );

        sender.send(true).expect("send shutdown signal");

        assert!(
            tokio::time::timeout(Duration::from_secs(1), waiter)
                .await
                .expect("shutdown should interrupt the poll delay")
                .expect("shutdown waiter should not panic")
        );
    }

    #[tokio::test]
    async fn closed_shutdown_channel_is_treated_as_shutdown() {
        let (sender, mut receiver) = watch::channel(false);
        drop(sender);

        assert!(sleep_or_shutdown(&mut receiver, Duration::from_secs(60)).await);
    }
}
