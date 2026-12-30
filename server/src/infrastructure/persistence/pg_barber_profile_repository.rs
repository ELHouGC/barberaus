use async_trait::async_trait;
use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use crate::application::ports::{
    barber_profile_repository::{
        BarberProfileRepository, BarberSpecialtyRecord, LocalizedSpecialtyName,
        OwnedBarberProfileRecord, OwnedMobileServiceAreaRecord,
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

    async fn list_owned_mobile_service_areas(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<OwnedMobileServiceAreaRecord>, RepoError> {
        let rows = sqlx::query_as::<_, OwnedMobileServiceAreaRow>(
            r#"
            SELECT
                area.area_id,
                area.source,
                area.osm_type,
                area.osm_id,
                area.display_name,
                area.country_code,
                area.feature_class,
                area.feature_type,
                area.admin_level
            FROM barber_profiles AS profile
            INNER JOIN barber_mobile_service_areas AS selected
                ON selected.barber_id = profile.barber_id
            INNER JOIN geographic_areas AS area
                ON area.area_id = selected.area_id
            WHERE profile.user_id = $1
            ORDER BY
                area.country_code NULLS LAST,
                lower(area.display_name),
                area.area_id
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("barber_profile.list_owned_mobile_service_areas"))?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn get_owner_user_id_for_barber(
        &self,
        barber_id: Uuid,
    ) -> Result<Option<Uuid>, RepoError> {
        sqlx::query_scalar::<_, Uuid>(
            "SELECT user_id FROM barber_profiles
             WHERE barber_id = $1
               AND user_id IS NOT NULL
               AND user_id <> '00000000-0000-0000-0000-000000000000'::UUID",
        )
        .bind(barber_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err("barber_profile.get_owner_user_id"))
    }

    async fn find_inactive_or_unknown_specialties(
        &self,
        specialty_keys: &[String],
    ) -> Result<Vec<String>, RepoError> {
        sqlx::query_scalar::<_, String>(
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
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("barber_profile.validate_specialties"))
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

#[derive(sqlx::FromRow)]
struct OwnedMobileServiceAreaRow {
    area_id: Uuid,
    source: String,
    osm_type: String,
    osm_id: i64,
    display_name: String,
    country_code: Option<String>,
    feature_class: String,
    feature_type: String,
    admin_level: Option<String>,
}

impl From<OwnedMobileServiceAreaRow> for OwnedMobileServiceAreaRecord {
    fn from(row: OwnedMobileServiceAreaRow) -> Self {
        Self {
            area_id: row.area_id,
            source: row.source,
            osm_type: row.osm_type,
            osm_id: row.osm_id,
            display_name: row.display_name,
            country_code: row.country_code,
            feature_class: row.feature_class,
            feature_type: row.feature_type,
            admin_level: row.admin_level,
        }
    }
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
