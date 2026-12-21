-- Shared OpenStreetMap administrative boundaries used by barber-owned
-- mobile/home-visit coverage. Physical shop locations remain POINT geography
-- records in the existing locations table.

CREATE TABLE geographic_areas (
    area_id UUID PRIMARY KEY,

    source TEXT NOT NULL CHECK (source = 'openstreetmap'),
    osm_type TEXT NOT NULL CHECK (osm_type IN ('way', 'relation')),
    osm_id BIGINT NOT NULL CHECK (osm_id > 0),

    display_name TEXT NOT NULL CHECK (length(trim(display_name)) > 0),
    country_code TEXT
        CHECK (country_code IS NULL OR country_code ~ '^[a-z]{2}$'),
    feature_class TEXT NOT NULL CHECK (feature_class = 'boundary'),
    feature_type TEXT NOT NULL CHECK (feature_type = 'administrative'),
    admin_level TEXT,

    boundary GEOMETRY(MULTIPOLYGON, 4326) NOT NULL,

    last_refreshed_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT uq_geographic_areas_source_osm_object
        UNIQUE (source, osm_type, osm_id),

    CONSTRAINT ck_geographic_areas_boundary_valid
        CHECK (ST_IsValid(boundary)),
    CONSTRAINT ck_geographic_areas_boundary_non_empty
        CHECK (NOT ST_IsEmpty(boundary)),
    CONSTRAINT ck_geographic_areas_boundary_2d
        CHECK (ST_NDims(boundary) = 2),
    CONSTRAINT ck_geographic_areas_boundary_positive_area
        CHECK (ST_Area(boundary) > 0),
    CONSTRAINT ck_geographic_areas_boundary_wgs84_bounds
        CHECK (
            ST_XMin(Box3D(boundary)) >= -180
            AND ST_XMax(Box3D(boundary)) <= 180
            AND ST_YMin(Box3D(boundary)) >= -90
            AND ST_YMax(Box3D(boundary)) <= 90
        )
);

CREATE INDEX idx_geographic_areas_boundary_gist
    ON geographic_areas USING GIST (boundary);

CREATE INDEX idx_geographic_areas_country_name
    ON geographic_areas (country_code, display_name);

COMMENT ON TABLE geographic_areas IS
    'Shared, validated OpenStreetMap administrative boundaries. Each OSM object is stored once and may be selected by many barber profiles.';
COMMENT ON COLUMN geographic_areas.boundary IS
    'Validated two-dimensional WGS84 MultiPolygon. Physical branch points remain in locations.location.';
COMMENT ON COLUMN geographic_areas.last_refreshed_at IS
    'Last time the OSM object was resolved and its metadata/boundary refreshed from the configured Nominatim source.';

CREATE TABLE barber_mobile_service_areas (
    barber_id UUID NOT NULL
        REFERENCES barber_profiles(barber_id) ON DELETE RESTRICT,
    area_id UUID NOT NULL
        REFERENCES geographic_areas(area_id) ON DELETE RESTRICT,
    selected_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (barber_id, area_id)
);

CREATE INDEX idx_barber_mobile_service_areas_area
    ON barber_mobile_service_areas (area_id, barber_id);

COMMENT ON TABLE barber_mobile_service_areas IS
    'Current barber-owned mobile/home-visit service-area selection. Shop memberships and branch assignments are independent and do not mutate this relation.';
