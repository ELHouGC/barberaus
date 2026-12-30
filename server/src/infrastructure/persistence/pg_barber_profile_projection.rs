use async_trait::async_trait;
use cqrs_es::{EventEnvelope, Query};
use serde_json::to_value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::barber_profile::{
    aggregate::BarberProfileAggregate, events::BarberProfileEvent,
};

pub struct PgBarberProfileProjectionQuery {
    pool: PgPool,
}

impl PgBarberProfileProjectionQuery {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn project_events(
        &self,
        aggregate_id: &str,
        events: &[EventEnvelope<BarberProfileAggregate>],
    ) -> Result<(), sqlx::Error> {
        for event in events {
            self.apply_event_with_retry(aggregate_id, event).await?;
        }
        Ok(())
    }

    pub async fn event_stream_position(
        &self,
        aggregate_id: &str,
    ) -> Result<(i64, Option<i64>), sqlx::Error> {
        sqlx::query_as(
            r#"
            SELECT COUNT(*)::BIGINT, MAX(sequence)
            FROM events
            WHERE aggregate_type = 'BarberProfile' AND aggregate_id = $1
            "#,
        )
        .bind(aggregate_id)
        .fetch_one(&self.pool)
        .await
    }

    pub async fn is_current(
        &self,
        barber_id: Uuid,
        expected_event_count: i64,
        expected_last_sequence: Option<i64>,
    ) -> Result<bool, sqlx::Error> {
        let (projected_count, projected_last_sequence): (i64, Option<i64>) = sqlx::query_as(
            r#"
                SELECT COUNT(*)::BIGINT, MAX(event_sequence)
                FROM barber_profile_audit_events
                WHERE barber_id = $1
                "#,
        )
        .bind(barber_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(projected_count == expected_event_count
            && projected_last_sequence == expected_last_sequence)
    }

    async fn apply_event_with_retry(
        &self,
        aggregate_id: &str,
        envelope: &EventEnvelope<BarberProfileAggregate>,
    ) -> Result<(), sqlx::Error> {
        let mut attempts = 0_u32;
        loop {
            match self.apply_event(aggregate_id, envelope).await {
                Ok(()) => return Ok(()),
                Err(sqlx::Error::Protocol(message))
                    if message.contains("sequence gap") && attempts < 5 =>
                {
                    let delay_ms = 10_u64.saturating_mul(2_u64.pow(attempts));
                    attempts += 1;
                    tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
                }
                Err(error) => return Err(error),
            }
        }
    }

    async fn apply_event(
        &self,
        aggregate_id: &str,
        envelope: &EventEnvelope<BarberProfileAggregate>,
    ) -> Result<(), sqlx::Error> {
        let barber_id = Uuid::parse_str(aggregate_id).map_err(|error| {
            sqlx::Error::Protocol(format!("invalid BarberProfile aggregate ID: {error}"))
        })?;
        let event_sequence = i64::try_from(envelope.sequence).map_err(|error| {
            sqlx::Error::Protocol(format!(
                "BarberProfile event sequence exceeds BIGINT: {error}"
            ))
        })?;

        let mut tx = self.pool.begin().await?;

        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
            .bind(barber_id.to_string())
            .execute(&mut *tx)
            .await?;

        let last_sequence = sqlx::query_scalar::<_, Option<i64>>(
            "SELECT MAX(event_sequence) FROM barber_profile_audit_events WHERE barber_id = $1",
        )
        .bind(barber_id)
        .fetch_one(&mut *tx)
        .await?;

        match last_sequence {
            Some(last) if event_sequence <= last => {
                let already_projected: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM barber_profile_audit_events WHERE barber_id = $1 AND event_sequence = $2)",
                )
                .bind(barber_id)
                .bind(event_sequence)
                .fetch_one(&mut *tx)
                .await?;

                if already_projected {
                    tx.rollback().await?;
                    return Ok(());
                }

                return Err(sqlx::Error::Protocol(format!(
                    "BarberProfile projection sequence gap: event {event_sequence} is missing before {last} for {barber_id}"
                )));
            }
            Some(last) if event_sequence != last + 1 => {
                return Err(sqlx::Error::Protocol(format!(
                    "BarberProfile projection sequence gap for {barber_id}: expected {}, received {event_sequence}",
                    last + 1
                )));
            }
            None if event_sequence != 1 => {
                return Err(sqlx::Error::Protocol(format!(
                    "BarberProfile projection sequence gap for {barber_id}: expected 1, received {event_sequence}"
                )));
            }
            _ => {}
        }

        let (event_type, actor_user_id, occurred_at) = match &envelope.payload {
            BarberProfileEvent::BarberProfileCreated {
                barber_id: event_barber_id,
                owner_user_id,
                display_name,
                specialties,
                is_listed,
                created_at,
            } => {
                if *event_barber_id != barber_id {
                    return Err(sqlx::Error::Protocol(
                        "BarberProfileCreated barber_id does not match aggregate ID".to_string(),
                    ));
                }

                sqlx::query(
                    r#"
                    INSERT INTO barber_profiles (
                        barber_id, user_id, display_name, specialties, is_listed,
                        created_at, updated_at
                    )
                    VALUES ($1, NULLIF($2, '00000000-0000-0000-0000-000000000000'::UUID), $3, $4, $5, $6, $6)
                    "#,
                )
                .bind(barber_id)
                .bind(owner_user_id)
                .bind(display_name)
                .bind(specialties)
                .bind(is_listed)
                .bind(created_at)
                .execute(&mut *tx)
                .await?;

                ("BarberProfileCreated", *owner_user_id, *created_at)
            }
            BarberProfileEvent::MobileServiceAreasSet {
                barber_id: event_barber_id,
                actor_user_id,
                area_ids,
                updated_at,
            } => {
                if *event_barber_id != barber_id {
                    return Err(sqlx::Error::Protocol(
                        "MobileServiceAreasSet barber_id does not match aggregate ID".to_string(),
                    ));
                }

                // Keep the profile's modification timestamp, selected-area
                // relation and audit event in this same projection transaction.
                let updated_profile = sqlx::query(
                    "UPDATE barber_profiles
                     SET updated_at = $2
                     WHERE barber_id = $1
                       AND (
                           user_id = $3
                           OR (
                               $3 = '00000000-0000-0000-0000-000000000000'::UUID
                               AND user_id IS NULL
                           )
                       )",
                )
                .bind(barber_id)
                .bind(updated_at)
                .bind(actor_user_id)
                .execute(&mut *tx)
                .await?;

                if updated_profile.rows_affected() != 1 {
                    return Err(sqlx::Error::Protocol(
                        "MobileServiceAreasSet owner/profile projection is missing or mismatched"
                            .to_string(),
                    ));
                }

                sqlx::query("DELETE FROM barber_mobile_service_areas WHERE barber_id = $1")
                    .bind(barber_id)
                    .execute(&mut *tx)
                    .await?;

                if !area_ids.is_empty() {
                    sqlx::query(
                        r#"
                        INSERT INTO barber_mobile_service_areas (barber_id, area_id)
                        SELECT $1, selected.area_id
                        FROM UNNEST($2::UUID[]) AS selected(area_id)
                        "#,
                    )
                    .bind(barber_id)
                    .bind(area_ids)
                    .execute(&mut *tx)
                    .await?;
                }

                ("MobileServiceAreasSet", *actor_user_id, *updated_at)
            }
        };

        let event_payload = to_value(&envelope.payload).map_err(|error| {
            sqlx::Error::Protocol(format!("serialize BarberProfile event: {error}"))
        })?;

        sqlx::query(
            r#"
            INSERT INTO barber_profile_audit_events (
                barber_id, event_sequence, event_type, actor_user_id, event_payload, occurred_at
            )
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
        .bind(barber_id)
        .bind(event_sequence)
        .bind(event_type)
        .bind((!actor_user_id.is_nil()).then_some(actor_user_id))
        .bind(event_payload)
        .bind(occurred_at)
        .execute(&mut *tx)
        .await?;

        tx.commit().await
    }
}

#[async_trait]
impl Query<BarberProfileAggregate> for PgBarberProfileProjectionQuery {
    async fn dispatch(&self, aggregate_id: &str, events: &[EventEnvelope<BarberProfileAggregate>]) {
        if let Err(error) = self.project_events(aggregate_id, events).await {
            tracing::error!(
                aggregate_id,
                error = ?error,
                "barber profile projection update failed"
            );
        }
    }
}
