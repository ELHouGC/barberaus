use std::collections::HashMap;

use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use crate::application::ports::{
    barber_discovery_repository::{
        BarberDiscoveryRepository, BarberWorkArrangementRecord, NearbyBarberRecord,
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
        // Shop and mobile eligibility are independent paths. UNION ALL keeps
        // every qualifying arrangement; the selected_barbers CTE limits
        // distinct barber identities before arrangements are materialized.
        let rows = sqlx::query_as::<_, BarberDiscoveryRow>(
            r#"
            WITH search_point AS (
                SELECT
                    ST_SetSRID(ST_MakePoint($1, $2), 4326) AS point_geometry,
                    ST_SetSRID(ST_MakePoint($1, $2), 4326)::geography AS point_geography
            ),
            shop_arrangements AS (
                SELECT
                    profile.barber_id,
                    profile.display_name,
                    shop.shop_id,
                    shop.name AS shop_name,
                    branch.branch_id,
                    branch.display_name AS branch_name,
                    location.name AS location_name,
                    location.address AS location_address,
                    ST_Distance(location.location, search_point.point_geography) / 1000.0
                        AS distance_km,
                    NULL::uuid AS area_id,
                    NULL::text AS area_name,
                    NULL::text AS country_code
                FROM barber_profiles AS profile
                INNER JOIN shop_memberships AS membership
                    ON membership.user_id = profile.user_id
                   AND membership.membership_status = 'active'
                INNER JOIN shops AS shop
                    ON shop.shop_id = membership.shop_id
                   AND shop.status = 'published'
                   AND shop.public_visibility_enabled = TRUE
                INNER JOIN shop_branch_assignments AS assignment
                    ON assignment.shop_id = membership.shop_id
                   AND assignment.membership_id = membership.membership_id
                   AND assignment.assignment_status = 'active'
                INNER JOIN shop_branches AS branch
                    ON branch.shop_id = assignment.shop_id
                   AND branch.branch_id = assignment.branch_id
                   AND branch.status = 'active'
                INNER JOIN locations AS location
                    ON location.location_id = branch.location_id
                CROSS JOIN search_point
                WHERE profile.is_listed = TRUE
                  AND ST_DWithin(
                      location.location,
                      search_point.point_geography,
                      $3::double precision
                  )
            ),
            mobile_arrangements AS (
                SELECT
                    profile.barber_id,
                    profile.display_name,
                    NULL::uuid AS shop_id,
                    NULL::text AS shop_name,
                    NULL::uuid AS branch_id,
                    NULL::text AS branch_name,
                    NULL::text AS location_name,
                    NULL::text AS location_address,
                    NULL::double precision AS distance_km,
                    area.area_id,
                    area.display_name AS area_name,
                    area.country_code
                FROM barber_profiles AS profile
                INNER JOIN barber_mobile_service_areas AS selection
                    ON selection.barber_id = profile.barber_id
                INNER JOIN geographic_areas AS area
                    ON area.area_id = selection.area_id
                CROSS JOIN search_point
                WHERE profile.is_listed = TRUE
                  AND ST_Covers(area.boundary, search_point.point_geometry)
            ),
            shop_arrangements_typed AS (
                SELECT
                    'shop_branch'::text AS arrangement_kind,
                    shop_arrangements.*
                FROM shop_arrangements
            ),
            mobile_arrangements_typed AS (
                SELECT
                    'mobile_service_area'::text AS arrangement_kind,
                    mobile_arrangements.*
                FROM mobile_arrangements
            ),
            eligible_arrangements AS (
                SELECT * FROM shop_arrangements_typed
                UNION ALL
                SELECT * FROM mobile_arrangements_typed
            ),
            selected_barbers AS (
                SELECT
                    barber_id,
                    MIN(display_name) AS display_name,
                    MIN(distance_km) AS nearest_branch_distance_km
                FROM eligible_arrangements
                GROUP BY barber_id
                ORDER BY
                    MIN(distance_km) ASC NULLS LAST,
                    MIN(display_name) ASC,
                    barber_id ASC
                LIMIT 100
            ),
            nearest_shop AS (
                SELECT DISTINCT ON (shop_arrangements.barber_id)
                    shop_arrangements.barber_id,
                    shop_arrangements.location_name,
                    shop_arrangements.location_address
                FROM shop_arrangements
                INNER JOIN selected_barbers
                    ON selected_barbers.barber_id = shop_arrangements.barber_id
                ORDER BY
                    shop_arrangements.barber_id,
                    shop_arrangements.distance_km,
                    shop_arrangements.shop_id,
                    shop_arrangements.branch_id
            )
            SELECT
                profile.barber_id,
                profile.display_name,
                profile.business_name,
                profile.profile_image_url,
                profile.profile_image_alt,
                profile.specialties,
                COALESCE(followers.follower_count, 0) AS follower_count,
                profile.rating::double precision AS rating,
                profile.available,
                nearest_shop.location_name,
                nearest_shop.location_address,
                selected_barbers.nearest_branch_distance_km AS distance_km,
                arrangement.arrangement_kind,
                arrangement.shop_id AS arrangement_shop_id,
                arrangement.shop_name AS arrangement_shop_name,
                arrangement.branch_id AS arrangement_branch_id,
                arrangement.branch_name AS arrangement_branch_name,
                arrangement.location_name AS arrangement_location_name,
                arrangement.location_address AS arrangement_location_address,
                arrangement.distance_km AS arrangement_distance_km,
                arrangement.area_id AS arrangement_area_id,
                arrangement.area_name AS arrangement_area_name,
                arrangement.country_code AS arrangement_country_code
            FROM selected_barbers
            INNER JOIN barber_profiles AS profile
                ON profile.barber_id = selected_barbers.barber_id
            INNER JOIN eligible_arrangements AS arrangement
                ON arrangement.barber_id = profile.barber_id
            LEFT JOIN nearest_shop
                ON nearest_shop.barber_id = profile.barber_id
            LEFT JOIN LATERAL (
                SELECT COUNT(*)::integer AS follower_count
                FROM account_views AS client_view
                WHERE (client_view.payload->'client_profile'->'followed_barber_ids')
                      ? profile.barber_id::text
            ) AS followers ON TRUE
            ORDER BY
                selected_barbers.nearest_branch_distance_km ASC NULLS LAST,
                profile.display_name ASC,
                profile.barber_id ASC,
                CASE arrangement.arrangement_kind
                    WHEN 'shop_branch' THEN 0
                    ELSE 1
                END,
                arrangement.distance_km ASC NULLS LAST,
                arrangement.shop_id,
                arrangement.branch_id,
                arrangement.area_id
            "#,
        )
        .bind(longitude)
        .bind(latitude)
        .bind(radius_km as f64 * 1000.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("barber_discovery.search_nearby"))?;

        let mut barbers = Vec::<NearbyBarberRecord>::new();
        let mut barber_indexes = HashMap::<Uuid, usize>::new();

        for row in rows {
            let barber_id = row.barber_id;
            let arrangement = row.work_arrangement()?;

            let index = match barber_indexes.get(&barber_id) {
                Some(index) => *index,
                None => {
                    let index = barbers.len();
                    barbers.push(NearbyBarberRecord {
                        barber_id,
                        display_name: row.display_name,
                        business_name: row.business_name,
                        profile_image_url: row.profile_image_url,
                        profile_image_alt: row.profile_image_alt,
                        specialties: row.specialties,
                        follower_count: row.follower_count,
                        rating: row.rating,
                        available: row.available,
                        location_name: row.location_name,
                        location_address: row.location_address,
                        distance_km: row.distance_km,
                        work_arrangements: Vec::new(),
                    });
                    barber_indexes.insert(barber_id, index);
                    index
                }
            };

            barbers[index].work_arrangements.push(arrangement);
        }

        Ok(barbers)
    }

    async fn profile_exists(&self, barber_id: uuid::Uuid) -> Result<bool, RepoError> {
        sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (SELECT 1 FROM barber_profiles WHERE barber_id = $1)",
        )
        .bind(barber_id)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err("barber_profile.exists"))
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
    follower_count: i32,
    rating: Option<f64>,
    available: Option<bool>,
    location_name: Option<String>,
    location_address: Option<String>,
    distance_km: Option<f64>,
    arrangement_kind: String,
    arrangement_shop_id: Option<Uuid>,
    arrangement_shop_name: Option<String>,
    arrangement_branch_id: Option<Uuid>,
    arrangement_branch_name: Option<String>,
    arrangement_location_name: Option<String>,
    arrangement_location_address: Option<String>,
    arrangement_distance_km: Option<f64>,
    arrangement_area_id: Option<Uuid>,
    arrangement_area_name: Option<String>,
    arrangement_country_code: Option<String>,
}

impl BarberDiscoveryRow {
    fn work_arrangement(&self) -> Result<BarberWorkArrangementRecord, RepoError> {
        match self.arrangement_kind.as_str() {
            "shop_branch" => Ok(BarberWorkArrangementRecord::ShopBranch {
                shop_id: self
                    .arrangement_shop_id
                    .ok_or_else(invalid_arrangement_row)?,
                shop_name: self
                    .arrangement_shop_name
                    .clone()
                    .ok_or_else(invalid_arrangement_row)?,
                branch_id: self
                    .arrangement_branch_id
                    .ok_or_else(invalid_arrangement_row)?,
                branch_name: self
                    .arrangement_branch_name
                    .clone()
                    .ok_or_else(invalid_arrangement_row)?,
                location_name: self.arrangement_location_name.clone(),
                location_address: self.arrangement_location_address.clone(),
                distance_km: self
                    .arrangement_distance_km
                    .ok_or_else(invalid_arrangement_row)?,
            }),
            "mobile_service_area" => Ok(BarberWorkArrangementRecord::MobileServiceArea {
                area_id: self
                    .arrangement_area_id
                    .ok_or_else(invalid_arrangement_row)?,
                area_name: self
                    .arrangement_area_name
                    .clone()
                    .ok_or_else(invalid_arrangement_row)?,
                country_code: self.arrangement_country_code.clone(),
            }),
            _ => Err(invalid_arrangement_row()),
        }
    }
}

fn invalid_arrangement_row() -> RepoError {
    RepoError::Unexpected {
        operation: "barber_discovery.decode_arrangement",
        source: Box::new(std::io::Error::other(
            "discovery query returned an invalid work-arrangement row",
        )),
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
