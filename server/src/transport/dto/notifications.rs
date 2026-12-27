use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::{
    application::{
        error::{AppError, Violation},
        notification_app::NotificationPage,
        ports::notification::NotificationCursor,
    },
};

#[derive(Debug, Deserialize)]
pub struct ListNotificationsQuery {
    pub limit: Option<i64>,
    pub cursor_created_at: Option<DateTime<Utc>>,
    pub cursor_id: Option<Uuid>,
}

impl ListNotificationsQuery {
    pub fn into_filter(self) -> Result<(Option<NotificationCursor>, i64), AppError> {
        let page_size = self.limit.unwrap_or(20);
        if !(1..=100).contains(&page_size) {
            return Err(AppError::Validation(vec![Violation {
                pointer: "/limit".to_string(),
                key: "validation.out_of_range",
            }]));
        }

        let cursor = match (self.cursor_created_at, self.cursor_id) {
            (None, None) => None,
            (Some(created_at), Some(id)) => Some(NotificationCursor { created_at, id }),
            _ => {
                return Err(AppError::Validation(vec![Violation {
                    pointer: "/cursor".to_string(),
                    key: "validation.cursor_incomplete",
                }]));
            }
        };

        Ok((cursor, page_size))
    }
}

#[derive(Debug, Serialize)]
pub struct NotificationResponse {
    pub id: Uuid,
    pub notification_type: String,
    pub payload: Value,
    pub created_at: DateTime<Utc>,
    pub read_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
pub struct NotificationCursorResponse {
    pub cursor_created_at: DateTime<Utc>,
    pub cursor_id: Uuid,
}

#[derive(Debug, Serialize)]
pub struct NotificationPageResponse {
    pub items: Vec<NotificationResponse>,
    pub next_cursor: Option<NotificationCursorResponse>,
}

impl From<NotificationPage> for NotificationPageResponse {
    fn from(page: NotificationPage) -> Self {
        Self {
            items: page
                .items
                .into_iter()
                .map(|item| NotificationResponse {
                    id: item.id,
                    notification_type: item.notification_type,
                    payload: item.payload,
                    created_at: item.created_at,
                    read_at: item.read_at,
                })
                .collect(),
            next_cursor: page.next_cursor.map(|cursor| NotificationCursorResponse {
                cursor_created_at: cursor.created_at,
                cursor_id: cursor.id,
            }),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct UnreadCountResponse {
    pub unread_count: i64,
}

#[derive(Debug, Serialize)]
pub struct MarkNotificationReadResponse {
    pub notification_id: Uuid,
    pub is_read: bool,
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use uuid::Uuid;

    use super::ListNotificationsQuery;
    use crate::application::error::AppError;

    #[test]
    fn notification_page_defaults_to_twenty_and_has_no_cursor() {
        let (cursor, page_size) = ListNotificationsQuery {
            limit: None,
            cursor_created_at: None,
            cursor_id: None,
        }
        .into_filter()
        .unwrap();

        assert!(cursor.is_none());
        assert_eq!(page_size, 20);
    }

    #[test]
    fn notification_cursor_requires_both_timestamp_and_id() {
        let result = ListNotificationsQuery {
            limit: Some(25),
            cursor_created_at: Some(Utc.timestamp_opt(1_800_000_000, 0).unwrap()),
            cursor_id: None,
        }
        .into_filter();

        let Err(AppError::Validation(violations)) = result else {
            panic!("expected an incomplete-cursor validation error");
        };
        assert_eq!(violations[0].pointer, "/cursor");
        assert_eq!(violations[0].key, "validation.cursor_incomplete");
    }

    #[test]
    fn notification_page_size_must_be_between_one_and_one_hundred() {
        for limit in [0, 101] {
            let result = ListNotificationsQuery {
                limit: Some(limit),
                cursor_created_at: None,
                cursor_id: None,
            }
            .into_filter();
            assert!(matches!(result, Err(AppError::Validation(_))));
        }
    }

    #[test]
    fn complete_notification_cursor_is_preserved() {
        let created_at = Utc.timestamp_opt(1_800_000_000, 123_000).unwrap();
        let id = Uuid::new_v4();
        let (cursor, page_size) = ListNotificationsQuery {
            limit: Some(10),
            cursor_created_at: Some(created_at),
            cursor_id: Some(id),
        }
        .into_filter()
        .unwrap();

        assert_eq!(page_size, 10);
        let cursor = cursor.unwrap();
        assert_eq!(cursor.created_at, created_at);
        assert_eq!(cursor.id, id);
    }
}
