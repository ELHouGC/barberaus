-- Barber profiles are owned domain entities. A profile cannot exist
-- without a Barberaus account; manually provisioned/accountless directory rows
-- are no longer supported. Writes are projected from BarberProfileAggregate.
CREATE TABLE barber_profiles (
    barber_id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL UNIQUE
        REFERENCES user_credentials(user_id) ON DELETE RESTRICT,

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
    'Canonical relational projection of BarberProfileAggregate. Every profile belongs to exactly one Barberaus account.';
COMMENT ON COLUMN barber_profiles.specialties IS
    'Only verified service/specialty keys. Empty means no service claims are published.';
COMMENT ON COLUMN barber_profiles.is_listed IS
    'The aggregate controls publication. Unlisted profiles are never returned by discovery.';

-- An independently queryable audit timeline complements the immutable events
-- table. It deliberately has no FK to barber_profiles so a future profile
-- removal policy can preserve the historical timeline.
CREATE TABLE barber_profile_audit_events (
    barber_id UUID NOT NULL,
    event_sequence BIGINT NOT NULL CHECK (event_sequence >= 1),
    event_type TEXT NOT NULL,
    actor_user_id UUID REFERENCES user_credentials(user_id) ON DELETE SET NULL,
    event_payload JSONB NOT NULL,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (barber_id, event_sequence)
);

CREATE INDEX idx_barber_profile_audit_timeline
    ON barber_profile_audit_events (barber_id, occurred_at DESC);

COMMENT ON TABLE barber_profile_audit_events IS
    'Queryable audit projection of the immutable BarberProfileAggregate event stream.';

-- Existing location assignments are retained as a legacy scaffold for now,
-- but every referenced barber must have an account-owned profile.
ALTER TABLE barber_location_assignments
    DROP CONSTRAINT IF EXISTS barber_location_assignments_barber_id_fkey;

ALTER TABLE barber_location_assignments
    ADD CONSTRAINT barber_location_assignments_barber_id_fkey
    FOREIGN KEY (barber_id)
    REFERENCES barber_profiles(barber_id)
    ON DELETE RESTRICT;
