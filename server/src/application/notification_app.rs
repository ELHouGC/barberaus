use std::sync::Arc;

use crate::{
    application::{
        error::{AppError, Resource},
        ports::notification::{
            NotificationCursor, NotificationRecord, NotificationRepository,
        },
    },
    domain::user::active_workspace::ActiveWorkspace,
};

pub struct NotificationApp {
    repository: Arc<dyn NotificationRepository>,
}

pub struct NotificationPage {
    pub items: Vec<NotificationRecord>,
    pub next_cursor: Option<NotificationCursor>,
}

impl NotificationApp {
    pub fn new(repository: Arc<dyn NotificationRepository>) -> Self {
        Self { repository }
    }

    /// Fetch one bounded inbox page. The extra row is used only to determine
    /// whether another page exists; the returned cursor points to the last
    /// item actually returned to the caller.
    pub async fn list_for_user(
        &self,
        user_id: uuid::Uuid,
        workspace: ActiveWorkspace,
        cursor: Option<NotificationCursor>,
        page_size: i64,
    ) -> Result<NotificationPage, AppError> {
        let fetch_size = page_size.saturating_add(1);
        let mut records = self
            .repository
            .list_for_user(user_id, workspace, cursor, fetch_size)
            .await?;

        let next_cursor = if records.len() > page_size as usize {
            records.truncate(page_size as usize);
            records.last().map(|record| NotificationCursor {
                created_at: record.created_at,
                id: record.id,
            })
        } else {
            None
        };

        Ok(NotificationPage {
            items: records,
            next_cursor,
        })
    }

    pub async fn unread_count(
        &self,
        user_id: uuid::Uuid,
        workspace: ActiveWorkspace,
    ) -> Result<i64, AppError> {
        self.repository
            .unread_count(user_id, workspace)
            .await
            .map_err(AppError::from)
    }

    /// Idempotently mark an inbox item as read. A notification outside this
    /// account/workspace pair is deliberately indistinguishable from a missing
    /// notification, avoiding an existence oracle across inbox boundaries.
    pub async fn mark_read(
        &self,
        user_id: uuid::Uuid,
        workspace: ActiveWorkspace,
        notification_id: uuid::Uuid,
    ) -> Result<(), AppError> {
        let updated = self
            .repository
            .mark_read(user_id, workspace, notification_id)
            .await?;

        if updated {
            Ok(())
        } else {
            Err(AppError::NotFound(Resource::Notification))
        }
    }
}
