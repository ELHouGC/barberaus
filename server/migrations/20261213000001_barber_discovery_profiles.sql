-- Barber discovery uses the existing PostGIS locations table.
-- A public profile can be provisioned before its owner has a Barberaus account.
CREATE TABLE barber_profiles (
    barber_id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID UNIQUE
        REFERENCES user_credentials(user_id) ON DELETE SET NULL,

    display_name TEXT NOT NULL
        CHECK (length(trim(display_name)) > 0),
    business_name TEXT,
    profile_image_url TEXT,
    profile_image_alt TEXT,
    specialties TEXT[] NOT NULL DEFAULT ARRAY[]::TEXT[],
    rating NUMERIC(3,2) CHECK (rating IS NULL OR rating BETWEEN 0 AND 5),
    available BOOLEAN,

    is_listed BOOLEAN NOT NULL DEFAULT FALSE,

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_barber_profiles_listed
    ON barber_profiles (display_name)
    WHERE is_listed = TRUE;

COMMENT ON TABLE barber_profiles IS
    'Canonical public barber directory profiles. user_id is optional so manually provisioned profiles do not require login credentials.';
COMMENT ON COLUMN barber_profiles.specialties IS
    'Only verified services/specialties. Empty means no service claims are published.';
COMMENT ON COLUMN barber_profiles.is_listed IS
    'Admin-controlled publication switch; unlisted profiles are never returned by discovery.';


-- barber_profiles remains the canonical normalized public-profile record.
-- It is queried by barber_id directly; it is not copied into account_views.

-- Preserve existing barber IDs where the earlier location scaffold was already used.
-- Existing account-backed locations now resolve through their canonical profile row.
INSERT INTO barber_profiles (barber_id, user_id, display_name, is_listed)
SELECT
    credentials.user_id,
    credentials.user_id,
    credentials.full_name,
    credentials.is_barber_profile_active
FROM user_credentials AS credentials
WHERE credentials.is_barber_profile_active = TRUE
   OR EXISTS (
        SELECT 1
        FROM barber_location_assignments AS assignment
        WHERE assignment.barber_id = credentials.user_id
   )
ON CONFLICT (barber_id) DO NOTHING;

ALTER TABLE barber_location_assignments
    DROP CONSTRAINT IF EXISTS barber_location_assignments_barber_id_fkey;

ALTER TABLE barber_location_assignments
    ADD CONSTRAINT barber_location_assignments_barber_id_fkey
    FOREIGN KEY (barber_id)
    REFERENCES barber_profiles(barber_id)
    ON DELETE CASCADE;
