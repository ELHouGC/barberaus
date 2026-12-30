use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::{FromRow, PgPool, Postgres, Transaction, types::Json};
use uuid::Uuid;

use crate::{
    application::ports::{
        notification::{
            NewNotification, NotificationCursor, NotificationDeliveryChannel,
            NotificationOutbox, NotificationOutboxJob, NotificationRecord,
            NotificationRepository,
        },
        repo_error::RepoError,
    },
    domain::user::active_workspace::ActiveWorkspace,
};

pub struct PgNotificationRepository {
    pool: PgPool,
}

impl PgNotificationRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Insert inbox records and the currently enabled realtime dispatch intent
    /// into the caller's existing PostgreSQL transaction.
    ///
    /// Push remains a supported outbox channel, but its rows are deliberately
    /// not created until the FCM/APNs dispatcher is implemented and enabled.
    /// This avoids accumulating stale push jobs before a push worker exists.
    ///
    /// Shop projection code must call this before committing the transaction
    /// that also applies the shop event and inserts its audit row. This method
    /// deliberately does not open or commit a transaction of its own.
    ///
    /// Duplicate source-event/recipient/workspace/type combinations are ignored.
    pub async fn insert_in_transaction(
        tx: &mut Transaction<'_, Postgres>,
        notifications: &[NewNotification],
    ) -> Result<Vec<Uuid>, sqlx::Error> {
        let mut inserted_ids = Vec::with_capacity(notifications.len());

        for notification in notifications {
            let inserted_id = sqlx::query_scalar::<_, Uuid>(
                r#"
                INSERT INTO notifications (
                    id,
                    recipient_user_id,
                    workspace_scope,
                    notification_type,
                    payload,
                    source_aggregate_type,
                    source_aggregate_id,
                    source_event_sequence
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                ON CONFLICT ON CONSTRAINT uq_notifications_source_recipient_workspace_type
                DO NOTHING
                RETURNING id
                "#,
            )
            .bind(notification.id)
            .bind(notification.recipient_user_id)
            .bind(workspace_db_value(notification.workspace_scope))
            .bind(&notification.notification_type)
            .bind(Json(notification.payload.clone()))
            .bind(&notification.source_aggregate_type)
            .bind(&notification.source_aggregate_id)
            .bind(notification.source_event_sequence)
            .fetch_optional(&mut **tx)
            .await?;

            let Some(notification_id) = inserted_id else {
                continue;
            };

            sqlx::query(
                r#"
                INSERT INTO notification_outbox (notification_id, delivery_channel)
                VALUES ($1, $2)
                ON CONFLICT ON CONSTRAINT uq_notification_outbox_notification_channel
                DO NOTHING
                "#,
            )
            .bind(notification_id)
            .bind(NotificationDeliveryChannel::Realtime.as_db_value())
            .execute(&mut **tx)
            .await?;

            inserted_ids.push(notification_id);
        }

        Ok(inserted_ids)
    }
}

#[derive(Debug, FromRow)]
struct NotificationDbRow {
    id: Uuid,
    notification_type: String,
    payload: Json<Value>,
    created_at: DateTime<Utc>,
    read_at: Option<DateTime<Utc>>,
}

#[derive(Debug, FromRow)]
struct NotificationOutboxDbRow {
    id: Uuid,
    notification_id: Uuid,
    recipient_user_id: Uuid,
    workspace_scope: String,
    delivery_channel: String,
    attempt_count: i32,
}

fn workspace_db_value(workspace: ActiveWorkspace) -> &'static str {
    match workspace {
        ActiveWorkspace::Client => "CLIENT",
        ActiveWorkspace::Barber => "BARBER",
    }
}

fn decode_workspace(value: &str) -> Result<ActiveWorkspace, RepoError> {
    match value {
        "CLIENT" => Ok(ActiveWorkspace::Client),
        "BARBER" => Ok(ActiveWorkspace::Barber),
        other => Err(RepoError::Unexpected {
            operation: "notifications.decode_workspace_scope",
            source: Box::new(std::io::Error::other(format!(
                "unknown notification workspace scope: {other}"
            ))),
        }),
    }
}

fn decode_delivery_channel(value: &str) -> Result<NotificationDeliveryChannel, RepoError> {
    match value {
        "realtime" => Ok(NotificationDeliveryChannel::Realtime),
        "push" => Ok(NotificationDeliveryChannel::Push),
        other => Err(RepoError::Unexpected {
            operation: "notifications.decode_delivery_channel",
            source: Box::new(std::io::Error::other(format!(
                "unknown notification delivery channel: {other}"
            ))),
        }),
    }
}

impl TryFrom<NotificationOutboxDbRow> for NotificationOutboxJob {
    type Error = RepoError;

    fn try_from(row: NotificationOutboxDbRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: row.id,
            notification_id: row.notification_id,
            recipient_user_id: row.recipient_user_id,
            workspace_scope: decode_workspace(&row.workspace_scope)?,
            delivery_channel: decode_delivery_channel(&row.delivery_channel)?,
            attempt_count: row.attempt_count,
        })
    }
}

#[async_trait]
impl NotificationRepository for PgNotificationRepository {
    async fn list_for_user(
        &self,
        user_id: Uuid,
        workspace_scope: ActiveWorkspace,
        cursor: Option<NotificationCursor>,
        page_size: i64,
    ) -> Result<Vec<NotificationRecord>, RepoError> {
        let limit = page_size.clamp(1, 101);
        let rows = sqlx::query_as::<_, NotificationDbRow>(
            r#"
            SELECT id, notification_type, payload, created_at, read_at
            FROM notifications
            WHERE recipient_user_id = $1
              AND workspace_scope = $2
              AND (
                    $3::TIMESTAMPTZ IS NULL
                    OR (created_at, id) < ($3::TIMESTAMPTZ, $4::UUID)
              )
            ORDER BY created_at DESC, id DESC
            LIMIT $5
            "#,
        )
        .bind(user_id)
        .bind(workspace_db_value(workspace_scope))
        .bind(cursor.as_ref().map(|value| value.created_at.to_owned()))
        .bind(cursor.as_ref().map(|value| value.id))
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(super::db_err("notifications.list_for_user"))?;

        Ok(rows
            .into_iter()
            .map(|row| NotificationRecord {
                id: row.id,
                notification_type: row.notification_type,
                payload: row.payload.0,
                created_at: row.created_at,
                read_at: row.read_at,
            })
            .collect())
    }

    async fn unread_count(
        &self,
        user_id: Uuid,
        workspace_scope: ActiveWorkspace,
    ) -> Result<i64, RepoError> {
        sqlx::query_scalar(
            r#"
            SELECT COUNT(*)::BIGINT
            FROM notifications
            WHERE recipient_user_id = $1
              AND workspace_scope = $2
              AND read_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(workspace_db_value(workspace_scope))
        .fetch_one(&self.pool)
        .await
        .map_err(super::db_err("notifications.unread_count"))
    }

    async fn mark_read(
        &self,
        user_id: Uuid,
        workspace_scope: ActiveWorkspace,
        notification_id: Uuid,
    ) -> Result<bool, RepoError> {
        let updated = sqlx::query_scalar::<_, Uuid>(
            r#"
            UPDATE notifications
            SET read_at = COALESCE(read_at, CURRENT_TIMESTAMP)
            WHERE id = $1
              AND recipient_user_id = $2
              AND workspace_scope = $3
            RETURNING id
            "#,
        )
        .bind(notification_id)
        .bind(user_id)
        .bind(workspace_db_value(workspace_scope))
        .fetch_optional(&self.pool)
        .await
        .map_err(super::db_err("notifications.mark_read"))?;

        Ok(updated.is_some())
    }
}

#[async_trait]
impl NotificationOutbox for PgNotificationRepository {
    async fn claim_next(
        &self,
        channel: NotificationDeliveryChannel,
        lease_token: Uuid,
        lease_seconds: i64,
    ) -> Result<Option<NotificationOutboxJob>, RepoError> {
        let bounded_lease_seconds = lease_seconds.clamp(1, 3_600);
        let row = sqlx::query_as::<_, NotificationOutboxDbRow>(
            r#"
            WITH candidate AS (
                SELECT id
                FROM notification_outbox
                WHERE delivery_channel = $1
                  AND available_at <= CURRENT_TIMESTAMP
                  AND (
                    status = 'pending'
                    OR (status = 'processing' AND locked_until <= CURRENT_TIMESTAMP)
                  )
                ORDER BY available_at ASC, created_at ASC, id ASC
                FOR UPDATE SKIP LOCKED
                LIMIT 1
            )
            UPDATE notification_outbox AS job
            SET
                status = 'processing',
                lease_token = $2,
                locked_until = CURRENT_TIMESTAMP
                    + ($3::DOUBLE PRECISION * INTERVAL '1 second'),
                attempt_count = attempt_count + 1,
                updated_at = CURRENT_TIMESTAMP
            FROM candidate, notifications AS notification
            WHERE job.id = candidate.id
              AND notification.id = job.notification_id
            RETURNING
                job.id,
                job.notification_id,
                notification.recipient_user_id,
                notification.workspace_scope,
                job.delivery_channel,
                job.attempt_count
            "#,
        )
        .bind(channel.as_db_value())
        .bind(lease_token)
        .bind(bounded_lease_seconds as f64)
        .fetch_optional(&self.pool)
        .await
        .map_err(super::db_err("notification_outbox.claim_next"))?;

        row.map(TryInto::try_into).transpose()
    }

    async fn mark_completed(&self, job_id: Uuid, lease_token: Uuid) -> Result<bool, RepoError> {
        let result = sqlx::query(
            r#"
            UPDATE notification_outbox
            SET
                status = 'completed',
                completed_at = CURRENT_TIMESTAMP,
                updated_at = CURRENT_TIMESTAMP,
                lease_token = NULL,
                locked_until = NULL,
                last_error = NULL
            WHERE id = $1
              AND status = 'processing'
              AND lease_token = $2
            "#,
        )
        .bind(job_id)
        .bind(lease_token)
        .execute(&self.pool)
        .await
        .map_err(super::db_err("notification_outbox.mark_completed"))?;

        Ok(result.rows_affected() == 1)
    }

    async fn schedule_retry(
        &self,
        job_id: Uuid,
        lease_token: Uuid,
        available_at: DateTime<Utc>,
        last_error: &str,
    ) -> Result<bool, RepoError> {
        let safe_error: String = last_error.chars().take(2000).collect();
        let result = sqlx::query(
            r#"
            UPDATE notification_outbox
            SET
                status = 'pending',
                available_at = $3,
                last_error = $4,
                updated_at = CURRENT_TIMESTAMP,
                lease_token = NULL,
                locked_until = NULL
            WHERE id = $1
              AND status = 'processing'
              AND lease_token = $2
            "#,
        )
        .bind(job_id)
        .bind(lease_token)
        .bind(available_at)
        .bind(safe_error)
        .execute(&self.pool)
        .await
        .map_err(super::db_err("notification_outbox.schedule_retry"))?;

        Ok(result.rows_affected() == 1)
    }
}
