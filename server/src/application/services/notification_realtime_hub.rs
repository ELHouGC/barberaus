use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use tokio::sync::broadcast;
use uuid::Uuid;

use crate::domain::user::active_workspace::ActiveWorkspace;

const NOTIFICATION_CHANNEL_CAPACITY: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct RecipientScope {
    user_id: Uuid,
    workspace: ActiveWorkspace,
}

/// The SSE stream carries only an inbox identity. Notification content is
/// always fetched from the authenticated, workspace-scoped REST inbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationRealtimeEvent {
    Notification { notification_id: Uuid },
    ResyncRequired,
}

/// Per-process fan-out for authenticated foreground notification streams.
///
/// Each recipient has a separate bounded broadcast channel keyed by both
/// account ID and active workspace. Redis wake-ups are routed only to the
/// matching local channel; they are never broadcast to every SSE connection.
#[derive(Default)]
pub struct NotificationRealtimeHub {
    channels: Mutex<HashMap<RecipientScope, broadcast::Sender<NotificationRealtimeEvent>>>,
}

impl NotificationRealtimeHub {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn subscribe(
        self: &Arc<Self>,
        user_id: Uuid,
        workspace: ActiveWorkspace,
    ) -> NotificationRealtimeSubscription {
        let scope = RecipientScope { user_id, workspace };
        // Register the receiver before releasing the map lock. Otherwise a
        // concurrent final-subscriber drop could remove the sender between
        // cloning it and subscribing, leaving an unreachable receiver.
        let receiver = {
            let mut channels = self
                .channels
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            channels
                .entry(scope)
                .or_insert_with(|| broadcast::channel(NOTIFICATION_CHANNEL_CAPACITY).0)
                .subscribe()
        };

        NotificationRealtimeSubscription {
            scope,
            hub: Arc::clone(self),
            receiver: Some(receiver),
        }
    }

    /// Sends a wake-up only to already-connected streams for this exact
    /// account/workspace pair. A zero count is normal when the recipient is
    /// offline; PostgreSQL remains the source of truth.
    pub fn publish(
        &self,
        user_id: Uuid,
        workspace: ActiveWorkspace,
        event: NotificationRealtimeEvent,
    ) -> usize {
        let scope = RecipientScope { user_id, workspace };
        let sender = self
            .channels
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&scope)
            .cloned();

        sender.map_or(0, |sender| sender.send(event).unwrap_or(0))
    }

    /// Redis Pub/Sub is ephemeral. After this process reconnects, ask every
    /// active local stream to catch up through the durable REST inbox.
    pub fn publish_resync_all(&self) -> usize {
        let senders = self
            .channels
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .cloned()
            .collect::<Vec<_>>();

        senders
            .into_iter()
            .map(|sender| {
                sender
                    .send(NotificationRealtimeEvent::ResyncRequired)
                    .unwrap_or(0)
            })
            .sum()
    }
}

pub struct NotificationRealtimeSubscription {
    scope: RecipientScope,
    hub: Arc<NotificationRealtimeHub>,
    receiver: Option<broadcast::Receiver<NotificationRealtimeEvent>>,
}

impl NotificationRealtimeSubscription {
    pub async fn recv(
        &mut self,
    ) -> Result<NotificationRealtimeEvent, broadcast::error::RecvError> {
        self.receiver
            .as_mut()
            .expect("notification subscription receiver is present until drop")
            .recv()
            .await
    }

    pub fn try_recv(
        &mut self,
    ) -> Result<NotificationRealtimeEvent, broadcast::error::TryRecvError> {
        self.receiver
            .as_mut()
            .expect("notification subscription receiver is present until drop")
            .try_recv()
    }
}

impl Drop for NotificationRealtimeSubscription {
    fn drop(&mut self) {
        // Drop the receiver before checking receiver_count so the final stream
        // removes its sender and does not leave an unbounded recipient map.
        self.receiver.take();

        let mut channels = self
            .hub
            .channels
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let remove_scope = channels
            .get(&self.scope)
            .is_some_and(|sender| sender.receiver_count() == 0);
        if remove_scope {
            channels.remove(&self.scope);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use tokio::sync::broadcast::error::TryRecvError;
    use uuid::Uuid;

    use super::{NotificationRealtimeEvent, NotificationRealtimeHub};
    use crate::domain::user::active_workspace::ActiveWorkspace;

    #[tokio::test]
    async fn fanout_is_scoped_to_the_authenticated_account_and_workspace() {
        let hub = Arc::new(NotificationRealtimeHub::new());
        let user_id = Uuid::new_v4();
        let other_user_id = Uuid::new_v4();
        let mut barber_stream_a = hub.subscribe(user_id, ActiveWorkspace::Barber);
        let mut barber_stream_b = hub.subscribe(user_id, ActiveWorkspace::Barber);
        let mut client_stream = hub.subscribe(user_id, ActiveWorkspace::Client);
        let mut other_account_stream = hub.subscribe(other_user_id, ActiveWorkspace::Barber);
        let event = NotificationRealtimeEvent::Notification {
            notification_id: Uuid::new_v4(),
        };

        assert_eq!(
            hub.publish(user_id, ActiveWorkspace::Barber, event),
            2,
            "both active BARBER streams for the recipient should receive the wake-up"
        );

        assert_eq!(barber_stream_a.recv().await.unwrap(), event);
        assert_eq!(barber_stream_b.recv().await.unwrap(), event);
        assert!(matches!(client_stream.try_recv(), Err(TryRecvError::Empty)));
        assert!(matches!(
            other_account_stream.try_recv(),
            Err(TryRecvError::Empty)
        ));
    }

    #[test]
    fn reconnect_resync_reaches_every_active_workspace_stream() {
        let hub = Arc::new(NotificationRealtimeHub::new());
        let user_id = Uuid::new_v4();
        let other_user_id = Uuid::new_v4();
        let mut client_stream = hub.subscribe(user_id, ActiveWorkspace::Client);
        let mut barber_stream = hub.subscribe(user_id, ActiveWorkspace::Barber);
        let mut other_account_stream = hub.subscribe(other_user_id, ActiveWorkspace::Barber);

        assert_eq!(hub.publish_resync_all(), 3);
        assert_eq!(
            client_stream.try_recv().unwrap(),
            NotificationRealtimeEvent::ResyncRequired
        );
        assert_eq!(
            barber_stream.try_recv().unwrap(),
            NotificationRealtimeEvent::ResyncRequired
        );
        assert_eq!(
            other_account_stream.try_recv().unwrap(),
            NotificationRealtimeEvent::ResyncRequired
        );
    }

    #[test]
    fn reconnect_resync_reaches_every_active_workspace_stream() {
        let hub = Arc::new(NotificationRealtimeHub::new());
        let user_id = Uuid::new_v4();
        let other_user_id = Uuid::new_v4();
        let mut client_stream = hub.subscribe(user_id, ActiveWorkspace::Client);
        let mut barber_stream = hub.subscribe(user_id, ActiveWorkspace::Barber);
        let mut other_account_stream = hub.subscribe(other_user_id, ActiveWorkspace::Barber);

        assert_eq!(hub.publish_resync_all(), 3);
        assert_eq!(
            client_stream.try_recv().unwrap(),
            NotificationRealtimeEvent::ResyncRequired
        );
        assert_eq!(
            barber_stream.try_recv().unwrap(),
            NotificationRealtimeEvent::ResyncRequired
        );
        assert_eq!(
            other_account_stream.try_recv().unwrap(),
            NotificationRealtimeEvent::ResyncRequired
        );
    }

    #[test]
    fn dropping_the_last_stream_releases_its_recipient_channel() {
        let hub = Arc::new(NotificationRealtimeHub::new());
        let subscription = hub.subscribe(Uuid::new_v4(), ActiveWorkspace::Client);

        assert_eq!(hub.channels.lock().unwrap().len(), 1);
        drop(subscription);
        assert!(hub.channels.lock().unwrap().is_empty());
    }
}
