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


-- Project the normalized public profile write model into the existing unified
-- user_views read model. Account/client sections, when present, are preserved.
CREATE OR REPLACE FUNCTION sync_barber_profile_to_user_view()
RETURNS TRIGGER AS $$
DECLARE
    target_barber_id UUID;
    profile_payload JSONB;
BEGIN
    IF TG_OP = 'DELETE' THEN
        UPDATE user_views
        SET
            version = version + 1,
            payload = COALESCE(payload, '{}'::jsonb) - 'barber_profile',
            last_updated = CURRENT_TIMESTAMP
        WHERE view_id = OLD.barber_id::text;
        RETURN OLD;
    END IF;

    target_barber_id := NEW.barber_id;
    profile_payload := jsonb_build_object(
        'is_initialized', TRUE,
        'display_name', NEW.display_name,
        'is_listed', NEW.is_listed,
        'business_name', NEW.business_name,
        'city', NULL,
        'follower_count', 0,
        'image_url', NEW.profile_image_url,
        'image_alt', NEW.profile_image_alt,
        'specialties', to_jsonb(NEW.specialties),
        'rating', NEW.rating,
        'available', NEW.available
    );

    INSERT INTO user_views (view_id, version, payload, last_updated)
    VALUES (
        target_barber_id::text,
        0,
        jsonb_build_object(
            'user_id', target_barber_id,
            'identity', NULL,
            'client_profile', NULL,
            'barber_profile', profile_payload,
            'updated_at', CURRENT_TIMESTAMP
        ),
        CURRENT_TIMESTAMP
    )
    ON CONFLICT (view_id) DO UPDATE
    SET
        version = user_views.version + 1,
        payload = jsonb_set(
            jsonb_set(
                COALESCE(user_views.payload, '{}'::jsonb),
                '{user_id}',
                COALESCE(user_views.payload->'user_id', to_jsonb(target_barber_id)),
                TRUE
            ),
            '{barber_profile}',
            profile_payload,
            TRUE
        ) || jsonb_build_object('updated_at', CURRENT_TIMESTAMP),
        last_updated = CURRENT_TIMESTAMP;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_sync_barber_profile_to_user_view
AFTER INSERT OR UPDATE OF
    display_name, business_name, profile_image_url, profile_image_alt,
    specialties, rating, available, is_listed
ON barber_profiles
FOR EACH ROW
EXECUTE FUNCTION sync_barber_profile_to_user_view();

CREATE TRIGGER trg_remove_barber_profile_from_user_view
AFTER DELETE ON barber_profiles
FOR EACH ROW
EXECUTE FUNCTION sync_barber_profile_to_user_view();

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
