-- Saved avatar photo library and durable Cloudinary deletion.
--
-- Replacing a profile photo adds/selects a new saved asset. The previous asset
-- remains available in avatar_assets. Only AvatarRemoved schedules permanent
-- remote deletion, atomically with the event-store insert.

CREATE TABLE IF NOT EXISTS avatar_assets (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL,
    asset_url TEXT NOT NULL,
    crop_x INTEGER NOT NULL DEFAULT 0 CHECK (crop_x >= 0),
    crop_y INTEGER NOT NULL DEFAULT 0 CHECK (crop_y >= 0),
    crop_width INTEGER NOT NULL CHECK (crop_width > 0),
    crop_height INTEGER NOT NULL CHECK (crop_height > 0),
    status TEXT NOT NULL DEFAULT 'available'
        CHECK (status IN ('available', 'deletion_pending', 'deleted', 'deletion_failed')),
    is_selected BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ,
    UNIQUE (user_id, asset_url),
    CHECK (
        (status = 'available')
        OR (is_selected = FALSE)
    ),
    CHECK (
        (status = 'deleted' AND deleted_at IS NOT NULL)
        OR (status <> 'deleted' AND deleted_at IS NULL)
    )
);

-- There can be only one selected, non-deleted avatar per account.
CREATE UNIQUE INDEX IF NOT EXISTS uq_avatar_assets_one_selected_per_user
    ON avatar_assets (user_id)
    WHERE is_selected = TRUE AND status = 'available';

CREATE INDEX IF NOT EXISTS idx_avatar_assets_library
    ON avatar_assets (user_id, created_at DESC)
    WHERE status = 'available';

CREATE TABLE IF NOT EXISTS avatar_asset_cleanup_outbox (
    id BIGSERIAL PRIMARY KEY,
    asset_id UUID NOT NULL REFERENCES avatar_assets(id) ON DELETE RESTRICT,
    user_id UUID NOT NULL,
    source_event_sequence BIGINT NOT NULL,
    asset_url TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'processing', 'completed', 'skipped')),
    attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
    available_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    lease_token UUID,
    locked_until TIMESTAMPTZ,
    last_error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ,
    UNIQUE (asset_id),
    UNIQUE (user_id, source_event_sequence),
    CHECK (
        (status = 'processing' AND lease_token IS NOT NULL AND locked_until IS NOT NULL)
        OR
        (status <> 'processing' AND lease_token IS NULL AND locked_until IS NULL)
    ),
    CHECK (
        (status IN ('completed', 'skipped') AND completed_at IS NOT NULL)
        OR
        (status IN ('pending', 'processing') AND completed_at IS NULL)
    )
);

CREATE INDEX IF NOT EXISTS idx_avatar_cleanup_claim
    ON avatar_asset_cleanup_outbox (available_at, created_at)
    WHERE status IN ('pending', 'processing');

CREATE INDEX IF NOT EXISTS idx_avatar_cleanup_user
    ON avatar_asset_cleanup_outbox (user_id, source_event_sequence DESC);

-- Serialize profile avatar mutations with remote deletion. The worker takes
-- the same transaction-scoped advisory lock before checking and deleting.
CREATE OR REPLACE FUNCTION lock_client_profile_avatar_mutations()
RETURNS TRIGGER AS $$
DECLARE
    asset_uuid UUID;
    incoming_url TEXT;
    existing_user_id UUID;
    existing_url TEXT;
    existing_status TEXT;
    existing_selected BOOLEAN;
BEGIN
    IF NEW.aggregate_type <> 'ClientProfile' THEN
        RETURN NEW;
    END IF;

    IF NEW.event_type NOT IN ('AvatarUpdated', 'AvatarRemoved') THEN
        RETURN NEW;
    END IF;

    PERFORM pg_advisory_xact_lock(hashtext(NEW.aggregate_id), 73129);

    IF NEW.event_type = 'AvatarUpdated' THEN
        asset_uuid := (NEW.payload->'AvatarUpdated'->>'asset_id')::UUID;
        incoming_url := NEW.payload->'AvatarUpdated'->>'avatar_url';

        IF asset_uuid IS NULL OR NULLIF(incoming_url, '') IS NULL THEN
            RAISE EXCEPTION 'AvatarUpdated requires asset_id and avatar_url';
        END IF;

        SELECT user_id, asset_url, status
        INTO existing_user_id, existing_url, existing_status
        FROM avatar_assets
        WHERE id = asset_uuid;

        IF FOUND THEN
            IF existing_user_id <> NEW.aggregate_id::UUID
                OR existing_url <> incoming_url
                OR existing_status <> 'available'
            THEN
                RAISE EXCEPTION 'Avatar asset identity does not match an available saved asset'
                    USING ERRCODE = '23514';
            END IF;
        ELSIF EXISTS (
            SELECT 1 FROM avatar_assets
            WHERE user_id = NEW.aggregate_id::UUID
              AND asset_url = incoming_url
        ) THEN
            RAISE EXCEPTION 'Cloudinary URL already belongs to a different saved asset ID'
                USING ERRCODE = '23514';
        END IF;
    ELSE
        asset_uuid := (NEW.payload->'AvatarRemoved'->>'asset_id')::UUID;

        SELECT status, is_selected
        INTO existing_status, existing_selected
        FROM avatar_assets
        WHERE id = asset_uuid
          AND user_id = NEW.aggregate_id::UUID;

        IF NOT FOUND OR existing_status <> 'available' OR existing_selected IS DISTINCT FROM TRUE THEN
            RAISE EXCEPTION 'AvatarRemoved must target the currently selected saved asset'
                USING ERRCODE = '23514';
        END IF;
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_lock_client_profile_avatar_mutations ON events;
CREATE TRIGGER trg_lock_client_profile_avatar_mutations
BEFORE INSERT ON events
FOR EACH ROW
EXECUTE FUNCTION lock_client_profile_avatar_mutations();

-- Keep the asset library as a transactional read model of avatar events.
-- AvatarUpdated inserts a new asset or updates/selects an existing asset
-- (the latter is used for crop changes and future library selection).
CREATE OR REPLACE FUNCTION apply_client_profile_avatar_asset_event()
RETURNS TRIGGER AS $$
DECLARE
    asset_uuid UUID;
    asset_url_value TEXT;
    crop_x_value INTEGER;
    crop_y_value INTEGER;
    crop_width_value INTEGER;
    crop_height_value INTEGER;
BEGIN
    IF NEW.aggregate_type <> 'ClientProfile' THEN
        RETURN NEW;
    END IF;

    IF NEW.event_type = 'AvatarUpdated' THEN
        asset_uuid := (NEW.payload->'AvatarUpdated'->>'asset_id')::UUID;
        asset_url_value := NEW.payload->'AvatarUpdated'->>'avatar_url';
        crop_x_value := (NEW.payload->'AvatarUpdated'->'crop_coordinates'->>'x')::INTEGER;
        crop_y_value := (NEW.payload->'AvatarUpdated'->'crop_coordinates'->>'y')::INTEGER;
        crop_width_value := (NEW.payload->'AvatarUpdated'->'crop_coordinates'->>'width')::INTEGER;
        crop_height_value := (NEW.payload->'AvatarUpdated'->'crop_coordinates'->>'height')::INTEGER;

        UPDATE avatar_assets
        SET is_selected = FALSE, updated_at = NOW()
        WHERE user_id = NEW.aggregate_id::UUID
          AND is_selected = TRUE
          AND id <> asset_uuid;

        INSERT INTO avatar_assets (
            id, user_id, asset_url, crop_x, crop_y, crop_width, crop_height,
            status, is_selected
        )
        VALUES (
            asset_uuid, NEW.aggregate_id::UUID, asset_url_value,
            crop_x_value, crop_y_value, crop_width_value, crop_height_value,
            'available', TRUE
        )
        ON CONFLICT (id) DO UPDATE
        SET crop_x = EXCLUDED.crop_x,
            crop_y = EXCLUDED.crop_y,
            crop_width = EXCLUDED.crop_width,
            crop_height = EXCLUDED.crop_height,
            is_selected = TRUE,
            updated_at = NOW();

    ELSIF NEW.event_type = 'AvatarRemoved' THEN
        asset_uuid := (NEW.payload->'AvatarRemoved'->>'asset_id')::UUID;

        UPDATE avatar_assets
        SET status = 'deletion_pending',
            is_selected = FALSE,
            updated_at = NOW()
        WHERE id = asset_uuid
          AND user_id = NEW.aggregate_id::UUID
          AND status = 'available';

        INSERT INTO avatar_asset_cleanup_outbox (
            asset_id, user_id, source_event_sequence, asset_url
        )
        SELECT id, user_id, NEW.sequence, asset_url
        FROM avatar_assets
        WHERE id = asset_uuid
          AND user_id = NEW.aggregate_id::UUID
        ON CONFLICT (asset_id) DO NOTHING;
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_apply_client_profile_avatar_asset_event ON events;
CREATE TRIGGER trg_apply_client_profile_avatar_asset_event
AFTER INSERT ON events
FOR EACH ROW
EXECUTE FUNCTION apply_client_profile_avatar_asset_event();
