# Manual barber directory provisioning

The first barber profiles are provisioned by an operator. There is no barber self-onboarding or directory administration UI in this milestone.

The migration creates `barber_profiles` as the normalized public-profile write source and installs a trigger that projects each profile into the matching `user_views.barber_profile` section. Discovery and follow handlers read that unified view. Do not write directly to `user_views` or create fake credential records to make a profile discoverable.

Apply database migrations first, including 20261213000001_barber_discovery_profiles.sql. The migration reuses the existing PostGIS locations table and GiST index; do not create another location table or repeat CREATE EXTENSION postgis.

## Provision one barber and one branch

Use only public details that have been verified with the barber or business. Replace every placeholder before running this in psql. Coordinates are decimal WGS84. **PostGIS point order is longitude first, latitude second.**

~~~sql
BEGIN;

-- Creates a public directory identity without a login account.
INSERT INTO barber_profiles (
    display_name,
    business_name,
    profile_image_url,
    profile_image_alt,
    specialties,
    rating,
    available,
    is_listed
)
VALUES (
    '<verified public barber name>',
    '<verified business name or NULL>',
    NULL, -- add an authorized public https image URL only when available
    NULL,
    ARRAY[]::TEXT[], -- add only verified specialties, e.g. ARRAY['Skin fade']
    NULL, -- set only from a verified rating source
    NULL, -- set only when a trustworthy availability workflow exists
    TRUE
)
RETURNING barber_id
\gset

INSERT INTO locations (
    name,
    address,
    location
)
VALUES (
    '<branch name or NULL>',
    '<verified public address or NULL>',
    ST_SetSRID(
        ST_MakePoint(<longitude>, <latitude>),
        4326
    )::geography
)
RETURNING location_id
\gset

INSERT INTO barber_location_assignments (
    barber_id,
    location_id,
    is_primary
)
VALUES (
    :'barber_id',
    :'location_id',
    TRUE
);

COMMIT;
~~~

For a barber with additional branches, insert another locations row for each verified address/coordinate pair, then add another barber_location_assignments row referencing the same barber_id. Keep exactly one branch marked primary for a barber.

Use is_listed = FALSE until the profile and location are verified. Unlisted profiles are excluded from discovery. Avoid approximate or guessed coordinates: the returned distance and radius inclusion are calculated from these points.

## Verify provisioned records

~~~sql
SELECT
    profile.barber_id,
    profile.display_name,
    profile.business_name,
    profile.is_listed,
    location.name AS branch_name,
    location.address,
    ST_Y(location.location::geometry) AS latitude,
    ST_X(location.location::geometry) AS longitude,
    assignment.is_primary
FROM barber_profiles AS profile
JOIN barber_location_assignments AS assignment
  ON assignment.barber_id = profile.barber_id
JOIN locations AS location
  ON location.location_id = assignment.location_id
ORDER BY profile.display_name, assignment.is_primary DESC;
~~~

## Publish, unpublish, and remove

~~~sql
-- Hide a profile without deleting its identity or branch records.
UPDATE barber_profiles SET is_listed = FALSE WHERE barber_id = '<barber-uuid>';

-- Publish after verifying all public fields and at least one branch.
UPDATE barber_profiles SET is_listed = TRUE WHERE barber_id = '<barber-uuid>';

-- Remove a directory profile and its location assignments.
-- The FK cascades to assignments, not to locations. Clean orphaned location
-- rows explicitly; shared locations referenced by another barber are kept.
BEGIN;
DELETE FROM barber_profiles WHERE barber_id = '<barber-uuid>';
DELETE FROM locations AS location
WHERE NOT EXISTS (
    SELECT 1
    FROM barber_location_assignments AS assignment
    WHERE assignment.location_id = location.location_id
);
COMMIT;
~~~

The optional barber_profiles.user_id is reserved for a future verified account claim. Do not create fake user_credentials rows just to publish a barber.
