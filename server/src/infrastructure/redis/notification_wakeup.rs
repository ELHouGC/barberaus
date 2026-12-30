use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::domain::user::active_workspace::ActiveWorkspace;

pub const MAX_NOTIFICATION_WAKEUP_BYTES: usize = 512;

/// Minimal Redis Pub/Sub envelope. Notification content remains in PostgreSQL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotificationWakeup {
    pub notification_id: Uuid,
    pub recipient_user_id: Uuid,
    pub workspace_scope: ActiveWorkspace,
}

#[derive(Debug, Error)]
pub enum NotificationWakeupValidationError {
    #[error("notification wake-up arrived on an unexpected Redis channel")]
    UnexpectedChannel,
    #[error("notification wake-up payload is empty")]
    EmptyPayload,
    #[error("notification wake-up payload exceeds the size limit")]
    PayloadTooLarge,
    #[error("notification wake-up payload is not valid JSON: {0}")]
    InvalidJson(#[from] serde_json::Error),
    #[error("notification wake-up contains a nil notification ID")]
    NilNotificationId,
    #[error("notification wake-up contains a nil recipient user ID")]
    NilRecipientUserId,
}

/// Validates the Redis route and complete payload before it enters any
/// in-process notification delivery path.
pub fn decode_notification_wakeup(
    actual_channel: &str,
    expected_channel: &str,
    payload: &[u8],
) -> Result<NotificationWakeup, NotificationWakeupValidationError> {
    if actual_channel != expected_channel {
        return Err(NotificationWakeupValidationError::UnexpectedChannel);
    }
    if payload.is_empty() {
        return Err(NotificationWakeupValidationError::EmptyPayload);
    }
    if payload.len() > MAX_NOTIFICATION_WAKEUP_BYTES {
        return Err(NotificationWakeupValidationError::PayloadTooLarge);
    }

    let wakeup: NotificationWakeup = serde_json::from_slice(payload)?;
    if wakeup.notification_id.is_nil() {
        return Err(NotificationWakeupValidationError::NilNotificationId);
    }
    if wakeup.recipient_user_id.is_nil() {
        return Err(NotificationWakeupValidationError::NilRecipientUserId);
    }
    Ok(wakeup)
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use crate::domain::user::active_workspace::ActiveWorkspace;

    use super::{
        MAX_NOTIFICATION_WAKEUP_BYTES, NotificationWakeup, NotificationWakeupValidationError,
        decode_notification_wakeup,
    };

    const CHANNEL: &str = "barberaus:test:notifications";

    fn valid_payload(workspace: &str) -> Vec<u8> {
        format!(
            r#"{{"notification_id":"{}","recipient_user_id":"{}","workspace_scope":"{}"}}"#,
            Uuid::from_u128(1),
            Uuid::from_u128(2),
            workspace
        )
        .into_bytes()
    }

    #[test]
    fn accepts_a_valid_barber_wakeup() {
        let decoded = decode_notification_wakeup(CHANNEL, CHANNEL, &valid_payload("BARBER"))
            .expect("valid wake-up should decode");
        assert_eq!(
            decoded,
            NotificationWakeup {
                notification_id: Uuid::from_u128(1),
                recipient_user_id: Uuid::from_u128(2),
                workspace_scope: ActiveWorkspace::Barber,
            }
        );
    }

    #[test]
    fn accepts_a_valid_client_wakeup() {
        let decoded = decode_notification_wakeup(CHANNEL, CHANNEL, &valid_payload("CLIENT"))
            .expect("valid wake-up should decode");
        assert_eq!(decoded.workspace_scope, ActiveWorkspace::Client);
    }

    #[test]
    fn rejects_messages_from_an_unexpected_channel() {
        let error =
            decode_notification_wakeup("barberaus:other", CHANNEL, &valid_payload("BARBER"))
                .expect_err("channel mismatch must be rejected");
        assert!(matches!(
            error,
            NotificationWakeupValidationError::UnexpectedChannel
        ));
    }

    #[test]
    fn rejects_empty_payloads() {
        let error = decode_notification_wakeup(CHANNEL, CHANNEL, &[])
            .expect_err("empty payload must be rejected");
        assert!(matches!(
            error,
            NotificationWakeupValidationError::EmptyPayload
        ));
    }

    #[test]
    fn rejects_payloads_over_the_size_limit() {
        let payload = vec![b'x'; MAX_NOTIFICATION_WAKEUP_BYTES + 1];
        let error = decode_notification_wakeup(CHANNEL, CHANNEL, &payload)
            .expect_err("oversized payload must be rejected");
        assert!(matches!(
            error,
            NotificationWakeupValidationError::PayloadTooLarge
        ));
    }

    #[test]
    fn rejects_unknown_fields() {
        let mut payload = String::from_utf8(valid_payload("BARBER")).unwrap();
        payload.pop();
        payload.push_str(r#","notification_text":"must not be accepted"}"#);
        let error = decode_notification_wakeup(CHANNEL, CHANNEL, payload.as_bytes())
            .expect_err("unknown content fields must be rejected");
        assert!(matches!(
            error,
            NotificationWakeupValidationError::InvalidJson(_)
        ));
    }

    #[test]
    fn rejects_unknown_workspace_values() {
        let error = decode_notification_wakeup(CHANNEL, CHANNEL, &valid_payload("ACCOUNT"))
            .expect_err("unknown workspace must be rejected");
        assert!(matches!(
            error,
            NotificationWakeupValidationError::InvalidJson(_)
        ));
    }

    #[test]
    fn rejects_nil_notification_ids() {
        let payload = format!(
            r#"{{"notification_id":"{}","recipient_user_id":"{}","workspace_scope":"BARBER"}}"#,
            Uuid::nil(),
            Uuid::from_u128(2)
        );
        let error = decode_notification_wakeup(CHANNEL, CHANNEL, payload.as_bytes())
            .expect_err("nil notification ID must be rejected");
        assert!(matches!(
            error,
            NotificationWakeupValidationError::NilNotificationId
        ));
    }

    #[test]
    fn rejects_nil_recipient_ids() {
        let payload = format!(
            r#"{{"notification_id":"{}","recipient_user_id":"{}","workspace_scope":"BARBER"}}"#,
            Uuid::from_u128(1),
            Uuid::nil()
        );
        let error = decode_notification_wakeup(CHANNEL, CHANNEL, payload.as_bytes())
            .expect_err("nil recipient ID must be rejected");
        assert!(matches!(
            error,
            NotificationWakeupValidationError::NilRecipientUserId
        ));
    }
}
