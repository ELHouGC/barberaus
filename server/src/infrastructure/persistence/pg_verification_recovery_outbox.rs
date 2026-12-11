use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::application::ports::{
    repo_error::RepoError,
    verification_recovery_outbox::{VerificationRecoveryJob, VerificationRecoveryOutbox},
};

pub struct PostgresVerificationRecoveryOutbox {
    pool: PgPool,
}

impl PostgresVerificationRecoveryOutbox {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl VerificationRecoveryOutbox for PostgresVerificationRecoveryOutbox {
    async fn claim_next(
        &self,
        lease_token: Uuid,
        lease_seconds: i64,
    ) -> Result<Option<VerificationRecoveryJob>, RepoError> {
        let row = sqlx::query(
            r#"
            WITH candidate AS (
                SELECT id
                FROM verification_recovery_outbox
                WHERE message_type = 'complete_email_verification'
                  AND available_at <= NOW()
                  AND (
                    status = 'pending'
                    OR (status = 'processing' AND locked_until <= NOW())
                  )
                ORDER BY available_at ASC, created_at ASC
                FOR UPDATE SKIP LOCKED
                LIMIT 1
            )
            UPDATE verification_recovery_outbox AS job
            SET
                status = 'processing',
                lease_token = $1,
                locked_until = NOW() + ($2::double precision * INTERVAL '1 second'),
                attempt_count = attempt_count + 1,
                updated_at = NOW()
            FROM candidate
            WHERE job.id = candidate.id
            RETURNING job.id, job.user_id, job.attempt_count
            "#,
        )
        .bind(lease_token)
        .bind(lease_seconds as f64)
        .fetch_optional(&self.pool)
        .await
        .map_err(super::db_err("verification_recovery.claim_next"))?;

        Ok(row.map(|row| VerificationRecoveryJob {
            id: row.get("id"),
            user_id: row.get("user_id"),
            attempt_count: row.get("attempt_count"),
        }))
    }

    async fn claim_for_user(
        &self,
        user_id: Uuid,
        lease_token: Uuid,
        lease_seconds: i64,
    ) -> Result<Option<VerificationRecoveryJob>, RepoError> {
        let row = sqlx::query(
            r#"
            WITH candidate AS (
                SELECT id
                FROM verification_recovery_outbox
                WHERE user_id = $1
                  AND message_type = 'complete_email_verification'
                  AND available_at <= NOW()
                  AND (
                    status = 'pending'
                    OR (status = 'processing' AND locked_until <= NOW())
                  )
                ORDER BY available_at ASC, created_at ASC
                FOR UPDATE SKIP LOCKED
                LIMIT 1
            )
            UPDATE verification_recovery_outbox AS job
            SET
                status = 'processing',
                lease_token = $2,
                locked_until = NOW() + ($3::double precision * INTERVAL '1 second'),
                attempt_count = attempt_count + 1,
                updated_at = NOW()
            FROM candidate
            WHERE job.id = candidate.id
            RETURNING job.id, job.user_id, job.attempt_count
            "#,
        )
        .bind(user_id)
        .bind(lease_token)
        .bind(lease_seconds as f64)
        .fetch_optional(&self.pool)
        .await
        .map_err(super::db_err("verification_recovery.claim_for_user"))?;

        Ok(row.map(|row| VerificationRecoveryJob {
            id: row.get("id"),
            user_id: row.get("user_id"),
            attempt_count: row.get("attempt_count"),
        }))
    }

    async fn mark_completed(
        &self,
        job_id: Uuid,
        lease_token: Uuid,
    ) -> Result<bool, RepoError> {
        let result = sqlx::query(
            r#"
            UPDATE verification_recovery_outbox
            SET
                status = 'completed',
                completed_at = NOW(),
                updated_at = NOW(),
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
        .map_err(super::db_err("verification_recovery.mark_completed"))?;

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
            UPDATE verification_recovery_outbox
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
        .map_err(super::db_err("verification_recovery.schedule_retry"))?;

        Ok(result.rows_affected() == 1)
    }
}
