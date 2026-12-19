use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::application::ports::{
    avatar_asset_cleanup_outbox::{AvatarAssetCleanupJob, AvatarAssetCleanupOutbox},
    repo_error::RepoError,
};

pub struct PostgresAvatarAssetCleanupOutbox {
    pool: PgPool,
}

impl PostgresAvatarAssetCleanupOutbox {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AvatarAssetCleanupOutbox for PostgresAvatarAssetCleanupOutbox {
    async fn is_asset_scheduled_for_deletion(
        &self,
        user_id: Uuid,
        asset_url: &str,
    ) -> Result<bool, RepoError> {
        let scheduled: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM avatar_assets
                WHERE user_id = $1
                  AND asset_url = $2
                  AND status IN ('deletion_pending', 'deleted', 'deletion_failed')
            )
            "#,
        )
        .bind(user_id)
        .bind(asset_url)
        .fetch_one(&self.pool)
        .await
        .map_err(super::db_err(
            "avatar_asset_cleanup.is_asset_scheduled_for_deletion",
        ))?;

        Ok(scheduled)
    }

    async fn claim_next(
        &self,
        lease_token: Uuid,
        lease_seconds: i64,
    ) -> Result<Option<AvatarAssetCleanupJob>, RepoError> {
        let row = sqlx::query(
            r#"
            WITH candidate AS (
                SELECT id
                FROM avatar_asset_cleanup_outbox
                WHERE available_at <= NOW()
                  AND (
                    status = 'pending'
                    OR (status = 'processing' AND locked_until <= NOW())
                  )
                ORDER BY available_at ASC, created_at ASC
                FOR UPDATE SKIP LOCKED
                LIMIT 1
            )
            UPDATE avatar_asset_cleanup_outbox AS job
            SET
                status = 'processing',
                lease_token = $1,
                locked_until = NOW() + ($2::double precision * INTERVAL '1 second'),
                attempt_count = attempt_count + 1,
                updated_at = NOW()
            FROM candidate
            WHERE job.id = candidate.id
            RETURNING
                job.id,
                job.asset_id,
                job.user_id,
                job.source_event_sequence,
                job.asset_url,
                job.attempt_count
            "#,
        )
        .bind(lease_token)
        .bind(lease_seconds as f64)
        .fetch_optional(&self.pool)
        .await
        .map_err(super::db_err("avatar_asset_cleanup.claim_next"))?;

        Ok(row.map(|row| AvatarAssetCleanupJob {
            id: row.get("id"),
            asset_id: row.get("asset_id"),
            user_id: row.get("user_id"),
            source_event_sequence: row.get("source_event_sequence"),
            asset_url: row.get("asset_url"),
            attempt_count: row.get("attempt_count"),
        }))
    }

    async fn mark_completed(
        &self,
        job_id: i64,
        asset_id: Uuid,
        lease_token: Uuid,
    ) -> Result<bool, RepoError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(super::db_err("avatar_asset_cleanup.mark_completed.begin"))?;

        let asset_result = sqlx::query(
            r#"
            UPDATE avatar_assets
            SET status = 'deleted',
                deleted_at = NOW(),
                updated_at = NOW()
            WHERE id = $1
              AND status = 'deletion_pending'
              AND is_selected = FALSE
            "#,
        )
        .bind(asset_id)
        .execute(&mut *tx)
        .await
        .map_err(super::db_err("avatar_asset_cleanup.mark_completed.asset"))?;

        if asset_result.rows_affected() != 1 {
            tx.rollback().await.map_err(super::db_err(
                "avatar_asset_cleanup.mark_completed.rollback",
            ))?;
            return Ok(false);
        }

        let result = sqlx::query(
            r#"
            UPDATE avatar_asset_cleanup_outbox
            SET
                status = 'completed',
                completed_at = NOW(),
                updated_at = NOW(),
                lease_token = NULL,
                locked_until = NULL,
                last_error = NULL
            WHERE id = $1
              AND asset_id = $2
              AND status = 'processing'
              AND lease_token = $3
            "#,
        )
        .bind(job_id)
        .bind(asset_id)
        .bind(lease_token)
        .execute(&mut *tx)
        .await
        .map_err(super::db_err("avatar_asset_cleanup.mark_completed.outbox"))?;

        if result.rows_affected() != 1 {
            tx.rollback().await.map_err(super::db_err(
                "avatar_asset_cleanup.mark_completed.rollback",
            ))?;
            return Ok(false);
        }

        tx.commit()
            .await
            .map_err(super::db_err("avatar_asset_cleanup.mark_completed.commit"))?;
        Ok(true)
    }

    async fn mark_skipped(
        &self,
        job_id: i64,
        asset_id: Uuid,
        lease_token: Uuid,
        reason: &str,
    ) -> Result<bool, RepoError> {
        let safe_reason: String = reason.chars().take(2000).collect();
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(super::db_err("avatar_asset_cleanup.mark_skipped.begin"))?;

        sqlx::query(
            r#"
            UPDATE avatar_assets
            SET status = 'deletion_failed',
                updated_at = NOW()
            WHERE id = $1
              AND status = 'deletion_pending'
              AND is_selected = FALSE
            "#,
        )
        .bind(asset_id)
        .execute(&mut *tx)
        .await
        .map_err(super::db_err("avatar_asset_cleanup.mark_skipped.asset"))?;

        let result = sqlx::query(
            r#"
            UPDATE avatar_asset_cleanup_outbox
            SET
                status = 'skipped',
                completed_at = NOW(),
                updated_at = NOW(),
                lease_token = NULL,
                locked_until = NULL,
                last_error = $4
            WHERE id = $1
              AND asset_id = $2
              AND status = 'processing'
              AND lease_token = $3
            "#,
        )
        .bind(job_id)
        .bind(asset_id)
        .bind(lease_token)
        .bind(safe_reason)
        .execute(&mut *tx)
        .await
        .map_err(super::db_err("avatar_asset_cleanup.mark_skipped.outbox"))?;

        if result.rows_affected() != 1 {
            tx.rollback()
                .await
                .map_err(super::db_err("avatar_asset_cleanup.mark_skipped.rollback"))?;
            return Ok(false);
        }

        tx.commit()
            .await
            .map_err(super::db_err("avatar_asset_cleanup.mark_skipped.commit"))?;
        Ok(true)
    }

    async fn schedule_retry(
        &self,
        job_id: i64,
        lease_token: Uuid,
        available_at: DateTime<Utc>,
        last_error: &str,
    ) -> Result<bool, RepoError> {
        let safe_error: String = last_error.chars().take(2000).collect();
        let result = sqlx::query(
            r#"
            UPDATE avatar_asset_cleanup_outbox
            SET
                status = 'pending',
                available_at = $3,
                last_error = $4,
                updated_at = NOW(),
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
        .map_err(super::db_err("avatar_asset_cleanup.schedule_retry"))?;

        Ok(result.rows_affected() == 1)
    }
}
