use async_trait::async_trait;
use sqlx::PgPool;

use crate::application::ports::{
    barber_discovery_repository::{
        BarberDiscoveryRepository,
        NearbyBarberRecord,
    },
    repo_error::RepoError,
};

pub struct PgBarberDiscoveryRepository {
    pool: PgPool,
}

impl PgBarberDiscoveryRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl BarberDiscoveryRepository for PgBarberDiscoveryRepository {
    #[tracing::instrument(
        level = "debug",
        skip_all,
        fields(radius_km = radius_km)
    )]
    async fn search_nearby(
        &self,
        latitude: f64,
        longitude: f64,
        radius_km: i32,
    ) -> Result<Vec<NearbyBarberRecord>, RepoError> {
        // GEOGRAPHY coordinates are longitude first. ST_DWithin uses meters
        // for geography and can use idx_locations_geography (GiST).
        let rows = sqlx::query_as::<_, BarberDiscoveryRow>(
            r#"
            SELECT
                profile.barber_id,
                profile.display_name,
                profile.business_name,
                profile.profile_image_url,
                profile.profile_image_alt,
                profile.specialties,
                nearest.location_name,
                nearest.location_address,
                nearest.distance_meters / 1000.0 AS distance_km
            FROM barber_profiles AS profile
            CROSS JOIN LATERAL (
                SELECT
                    location.name AS location_name,
                    location.address AS location_address,
                    ST_Distance(
                        location.location,
                        ST_SetSRID(
                            ST_MakePoint($1, $2),
                            4326
                        )::geography
                    ) AS distance_meters
                FROM barber_location_assignments AS assignment
                INNER JOIN locations AS location
                    ON location.location_id = assignment.location_id
                WHERE assignment.barber_id = profile.barber_id
                  AND ST_DWithin(
                      location.location,
                      ST_SetSRID(
                          ST_MakePoint($1, $2),
                          4326
                      )::geography,
                      $3::double precision
                  )
                ORDER BY distance_meters ASC, location.location_id
                LIMIT 1
            ) AS nearest
            WHERE profile.is_listed = TRUE
            ORDER BY nearest.distance_meters ASC, profile.display_name ASC
            LIMIT 100
            "#,
        )
        .bind(longitude)
        .bind(latitude)
        .bind(radius_km as f64 * 1000.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("barber_discovery.search_nearby"))?;

        Ok(rows
            .into_iter()
            .map(|row| NearbyBarberRecord {
                barber_id: row.barber_id,
                display_name: row.display_name,
                business_name: row.business_name,
                profile_image_url: row.profile_image_url,
                profile_image_alt: row.profile_image_alt,
                specialties: row.specialties,
                location_name: row.location_name,
                location_address: row.location_address,
                distance_km: row.distance_km,
            })
            .collect())
    }
}

#[derive(sqlx::FromRow)]
struct BarberDiscoveryRow {
    barber_id: uuid::Uuid,
    display_name: String,
    business_name: Option<String>,
    profile_image_url: Option<String>,
    profile_image_alt: Option<String>,
    specialties: Vec<String>,
    location_name: Option<String>,
    location_address: Option<String>,
    distance_km: f64,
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
