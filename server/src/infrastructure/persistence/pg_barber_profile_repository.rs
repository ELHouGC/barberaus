use async_trait::async_trait;
use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use crate::application::ports::{
    barber_profile_repository::{
        BarberProfileRepository, BarberSpecialtyRecord, CreateOwnedBarberProfileResult,
        LocalizedSpecialtyName, OwnedBarberProfileRecord,
    },
    repo_error::RepoError,
};

pub struct PgBarberProfileRepository {
    pool: PgPool,
}

impl PgBarberProfileRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl BarberProfileRepository for PgBarberProfileRepository {
    async fn list_active_specialties(&self) -> Result<Vec<BarberSpecialtyRecord>, RepoError> {
        let rows = sqlx::query_as::<_, SpecialtyRow>(
            r#"
            SELECT specialty_key, display_name
            FROM barber_specialties
            WHERE is_active = TRUE
            ORDER BY sort_order, specialty_key
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("barber_profile.list_specialties"))?;

        Ok(rows
            .into_iter()
            .map(|row| BarberSpecialtyRecord {
                specialty_key: row.specialty_key,
                display_name: row.display_name.0,
            })
            .collect())
    }

    async fn get_owned_profile(
        &self,
        user_id: Uuid,
    ) -> Result<Option<OwnedBarberProfileRecord>, RepoError> {
        let row = sqlx::query_as::<_, OwnedProfileRow>(
            r#"
            SELECT barber_id, display_name, specialties, is_listed
            FROM barber_profiles
            WHERE user_id = $1
            "#,
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err("barber_profile.get_owned"))?;

        Ok(row.map(Into::into))
    }

    async fn get_owner_user_id_for_barber(
        &self,
        barber_id: Uuid,
    ) -> Result<Option<Uuid>, RepoError> {
        sqlx::query_scalar::<_, Uuid>(
            "SELECT user_id FROM barber_profiles WHERE barber_id = $1 AND user_id IS NOT NULL",
        )
        .bind(barber_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err("barber_profile.get_owner_user_id"))
    }

    #[tracing::instrument(level = "debug", skip_all, fields(user_id = %user_id))]
    async fn create_owned_profile(
        &self,
        user_id: Uuid,
        display_name: &str,
        specialty_keys: &[String],
    ) -> Result<CreateOwnedBarberProfileResult, RepoError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(db_err("barber_profile.begin_create"))?;

        // Validate the catalogue against the same transaction used to insert.
        // Unknown or inactive keys never reach the public profile record.
        let invalid_specialties = sqlx::query_scalar::<_, String>(
            r#"
            SELECT requested.specialty_key
            FROM unnest($1::TEXT[]) AS requested(specialty_key)
            WHERE NOT EXISTS (
                SELECT 1
                FROM barber_specialties AS specialty
                WHERE specialty.specialty_key = requested.specialty_key
                  AND specialty.is_active = TRUE
            )
            ORDER BY requested.specialty_key
            "#,
        )
        .bind(specialty_keys)
        .fetch_all(&mut *tx)
        .await
        .map_err(db_err("barber_profile.validate_specialties"))?;

        if !invalid_specialties.is_empty() {
            tx.rollback()
                .await
                .map_err(db_err("barber_profile.rollback_invalid_specialties"))?;
            return Ok(CreateOwnedBarberProfileResult::InvalidSpecialties(
                invalid_specialties,
            ));
        }

        // barber_id is generated independently by PostgreSQL. The unique
        // user_id constraint is the concurrency-safe one-profile-per-account guard.
        let row = sqlx::query_as::<_, OwnedProfileRow>(
            r#"
            INSERT INTO barber_profiles (user_id, display_name, specialties, is_listed)
            VALUES ($1, $2, $3, TRUE)
            ON CONFLICT (user_id) DO NOTHING
            RETURNING barber_id, display_name, specialties, is_listed
            "#,
        )
        .bind(user_id)
        .bind(display_name)
        .bind(specialty_keys)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err("barber_profile.create_owned"))?;

        let Some(row) = row else {
            tx.rollback()
                .await
                .map_err(db_err("barber_profile.rollback_duplicate"))?;
            return Ok(CreateOwnedBarberProfileResult::AlreadyOwned);
        };

        tx.commit()
            .await
            .map_err(db_err("barber_profile.commit_create"))?;

        Ok(CreateOwnedBarberProfileResult::Created(row.into()))
    }
}

#[derive(sqlx::FromRow)]
struct SpecialtyRow {
    specialty_key: String,
    display_name: Json<LocalizedSpecialtyName>,
}

#[derive(sqlx::FromRow)]
struct OwnedProfileRow {
    barber_id: Uuid,
    display_name: String,
    specialties: Vec<String>,
    is_listed: bool,
}

impl From<OwnedProfileRow> for OwnedBarberProfileRecord {
    fn from(row: OwnedProfileRow) -> Self {
        Self {
            barber_id: row.barber_id,
            display_name: row.display_name,
            specialties: row.specialties,
            is_listed: row.is_listed,
        }
    }
}

fn db_err(operation: &'static str) -> impl FnOnce(sqlx::Error) -> RepoError {
    move |error| {
        let unavailable = matches!(
            error,
            sqlx::Error::PoolTimedOut | sqlx::Error::PoolClosed | sqlx::Error::Io(_)
        );
        let source = Box::new(error);

        if unavailable {
            RepoError::Unavailable { operation, source }
        } else {
            RepoError::Unexpected { operation, source }
        }
    }
}
