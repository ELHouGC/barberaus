use async_trait::async_trait;
use sqlx::{PgPool, types::chrono};
use uuid::Uuid;

use crate::application::ports::{
    geographic_area_repository::{
        GeographicAreaRecord, GeographicAreaRepository, GeographicAreaUpsert,
    },
    repo_error::RepoError,
};

pub struct PgGeographicAreaRepository {
    pool: PgPool,
}

impl PgGeographicAreaRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl GeographicAreaRepository for PgGeographicAreaRepository {
    async fn upsert_area(
        &self,
        area: GeographicAreaUpsert,
    ) -> Result<Option<GeographicAreaRecord>, RepoError> {
        let row = sqlx::query_as::<_, GeographicAreaRow>(
            r#"
            WITH parsed AS MATERIALIZED (
                SELECT ST_SetSRID(ST_GeomFromGeoJSON($10), 4326) AS geometry
            ),
            validated AS MATERIALIZED (
                SELECT
                    CASE
                        WHEN ST_GeometryType(geometry) = 'ST_Polygon'
                            THEN ST_Multi(geometry)
                        ELSE geometry
                    END::geometry(MultiPolygon, 4326) AS boundary
                FROM parsed
                WHERE ST_GeometryType(geometry) IN ('ST_Polygon', 'ST_MultiPolygon')
                  AND ST_IsValid(geometry)
                  AND NOT ST_IsEmpty(geometry)
                  AND ST_NDims(geometry) = 2
                  AND ST_Area(geometry) > 0
                  AND ST_XMin(Box3D(geometry)) >= -180
                  AND ST_XMax(Box3D(geometry)) <= 180
                  AND ST_YMin(Box3D(geometry)) >= -90
                  AND ST_YMax(Box3D(geometry)) <= 90
            )
            INSERT INTO geographic_areas (
                area_id,
                source,
                osm_type,
                osm_id,
                display_name,
                country_code,
                feature_class,
                feature_type,
                admin_level,
                boundary
            )
            SELECT
                $1,
                $2,
                $3,
                $4,
                $5,
                $6,
                $7,
                $8,
                $9,
                boundary
            FROM validated
            ON CONFLICT (source, osm_type, osm_id)
            DO UPDATE SET
                display_name = EXCLUDED.display_name,
                country_code = EXCLUDED.country_code,
                feature_class = EXCLUDED.feature_class,
                feature_type = EXCLUDED.feature_type,
                admin_level = EXCLUDED.admin_level,
                boundary = EXCLUDED.boundary,
                last_refreshed_at = CURRENT_TIMESTAMP,
                updated_at = CURRENT_TIMESTAMP
            RETURNING
                area_id,
                source,
                osm_type,
                osm_id,
                display_name,
                country_code,
                feature_class,
                feature_type,
                admin_level
            "#,
        )
        .bind(area.area_id)
        .bind(area.source)
        .bind(area.osm_type)
        .bind(area.osm_id)
        .bind(area.display_name)
        .bind(area.country_code)
        .bind(area.feature_class)
        .bind(area.feature_type)
        .bind(area.admin_level)
        .bind(area.boundary_geojson.to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err("geographic_area.upsert"))?;

        Ok(row.map(Into::into))
    }
}

#[derive(sqlx::FromRow)]
struct GeographicAreaRow {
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

impl From<GeographicAreaRow> for GeographicAreaRecord {
    fn from(row: GeographicAreaRow) -> Self {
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
