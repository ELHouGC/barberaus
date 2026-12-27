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
        let page_size = page_size.clamp(1, 100);
        let fetch_size = page_size.saturating_add(1);
        let mut records = self
            .repository
            .list_for_user(user_id, workspace, cursor, fetch_size)
            .await?;

        let next_cursor = if records.len() > page_size as usize {
            records.truncate(page_size as usize);
            records.last().map(|record| NotificationCursor {
                created_at: record.created_at.to_owned(),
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


#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use async_trait::async_trait;
    use chrono::{TimeZone, Utc};
    use uuid::Uuid;

    use super::NotificationApp;
    use crate::{
        application::{
            error::{AppError, Resource},
            ports::{
                notification::{
                    NotificationCursor, NotificationRecord, NotificationRepository,
                },
                repo_error::RepoError,
            },
        },
        domain::user::active_workspace::ActiveWorkspace,
    };

    struct FakeNotificationRepository {
        records: Vec<NotificationRecord>,
        unread_count: i64,
        mark_read_result: bool,
        last_workspace: Mutex<Option<ActiveWorkspace>>,
    }

    #[async_trait]
    impl NotificationRepository for FakeNotificationRepository {
        async fn list_for_user(
            &self,
            _user_id: Uuid,
            workspace_scope: ActiveWorkspace,
            _cursor: Option<NotificationCursor>,
            page_size: i64,
        ) -> Result<Vec<NotificationRecord>, RepoError> {
            *self.last_workspace.lock().unwrap() = Some(workspace_scope);
            Ok(self
                .records
                .iter()
                .take(page_size as usize)
                .cloned()
                .collect())
        }

        async fn unread_count(
            &self,
            _user_id: Uuid,
            workspace_scope: ActiveWorkspace,
        ) -> Result<i64, RepoError> {
            *self.last_workspace.lock().unwrap() = Some(workspace_scope);
            Ok(self.unread_count)
        }

        async fn mark_read(
            &self,
            _user_id: Uuid,
            workspace_scope: ActiveWorkspace,
            _notification_id: Uuid,
        ) -> Result<bool, RepoError> {
            *self.last_workspace.lock().unwrap() = Some(workspace_scope);
            Ok(self.mark_read_result)
        }
    }

    fn record(index: i64) -> NotificationRecord {
        NotificationRecord {
            id: Uuid::from_u128(index as u128),
            notification_type: "shop_join_request_received".to_string(),
            payload: serde_json::json!({ "index": index }),
            created_at: Utc.timestamp_opt(1_800_000_000 + index, 0).unwrap(),
            read_at: None,
        }
    }

    fn app(mark_read_result: bool) -> (NotificationApp, Arc<FakeNotificationRepository>) {
        let repository = Arc::new(FakeNotificationRepository {
            records: vec![record(3), record(2), record(1)],
            unread_count: 7,
            mark_read_result,
            last_workspace: Mutex::new(None),
        });
        (
            NotificationApp::new(repository.clone()),
            repository,
        )
    }

    #[tokio::test]
    async fn list_returns_a_cursor_only_when_an_additional_row_exists() {
        let (app, repository) = app(true);
        let user_id = Uuid::new_v4();

        let page = app
            .list_for_user(user_id, ActiveWorkspace::Barber, None, 2)
            .await
            .unwrap();

        assert_eq!(page.items.len(), 2);
        assert_eq!(page.items[0].id, Uuid::from_u128(3));
        let cursor = page.next_cursor.unwrap();
        assert_eq!(cursor.id, Uuid::from_u128(2));
        assert_eq!(cursor.created_at, record(2).created_at);
        assert_eq!(
            *repository.last_workspace.lock().unwrap(),
            Some(ActiveWorkspace::Barber)
        );
    }

    #[tokio::test]
    async fn list_returns_no_cursor_for_the_last_page() {
        let (app, _) = app(true);

        let page = app
            .list_for_user(Uuid::new_v4(), ActiveWorkspace::Client, None, 3)
            .await
            .unwrap();

        assert_eq!(page.items.len(), 3);
        assert!(page.next_cursor.is_none());
    }

    #[tokio::test]
    async fn unread_count_uses_the_authenticated_workspace_scope() {
        let (app, repository) = app(true);

        assert_eq!(
            app.unread_count(Uuid::new_v4(), ActiveWorkspace::Client)
                .await
                .unwrap(),
            7
        );
        assert_eq!(
            *repository.last_workspace.lock().unwrap(),
            Some(ActiveWorkspace::Client)
        );
    }

    #[tokio::test]
    async fn mark_read_succeeds_for_a_notification_owned_by_the_active_workspace() {
        let (app, repository) = app(true);

        app.mark_read(
            Uuid::new_v4(),
            ActiveWorkspace::Client,
            Uuid::new_v4(),
        )
        .await
        .unwrap();

        assert_eq!(
            *repository.last_workspace.lock().unwrap(),
            Some(ActiveWorkspace::Client)
        );
    }

    #[tokio::test]
    async fn mark_read_hides_notifications_outside_the_account_or_workspace() {
        let (app, _) = app(false);

        let result = app
            .mark_read(
                Uuid::new_v4(),
                ActiveWorkspace::Barber,
                Uuid::new_v4(),
            )
            .await;

        assert!(matches!(
            result,
            Err(AppError::NotFound(Resource::Notification))
        ));
    }
}
