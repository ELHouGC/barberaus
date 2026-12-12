-- Durable Cloudinary cleanup for client avatars.
--
-- The AvatarRemoved event and its cleanup command are committed atomically:
-- the AFTER INSERT trigger writes the cleanup job in the same transaction
-- as the event-store insert. The worker may therefore safely rely on this row
-- after a process crash.

CREATE TABLE IF NOT EXISTS avatar_asset_cleanup_outbox (
    id BIGSERIAL PRIMARY KEY,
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

-- Serialize avatar mutations with cleanup. The worker takes the same
-- transaction-scoped advisory lock while it verifies the last avatar event
-- and calls Cloudinary, preventing a concurrent re-attach during deletion.
CREATE OR REPLACE FUNCTION lock_client_profile_avatar_mutations()
RETURNS TRIGGER AS $
DECLARE
    updated_asset_url TEXT;
BEGIN
    IF NEW.aggregate_type = 'ClientProfile' THEN
        IF NEW.event_type IN ('AvatarUpdated', 'AvatarRemoved') THEN
            PERFORM pg_advisory_xact_lock(hashtext(NEW.aggregate_id), 73129);
        END IF;

        -- Close the race where an update starts before a removal commits but
        -- reaches the event store after its cleanup job was created. A URL
        -- already queued/being deleted/deleted must be uploaded again to get a
        -- new Cloudinary public ID before it can be attached to the profile.
        IF NEW.event_type = 'AvatarUpdated' THEN
            updated_asset_url := NEW.payload->'AvatarUpdated'->>'avatar_url';

            IF EXISTS (
                SELECT 1
                FROM avatar_asset_cleanup_outbox
                WHERE user_id = NEW.aggregate_id::UUID
                  AND asset_url = updated_asset_url
                  AND status IN ('pending', 'processing', 'completed')
            ) THEN
                RAISE EXCEPTION 'avatar asset is pending or has completed remote deletion'
                    USING ERRCODE = '23514';
            END IF;
        END IF;
    END IF;

    RETURN NEW;
END;
$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_lock_client_profile_avatar_mutations ON events;
CREATE TRIGGER trg_lock_client_profile_avatar_mutations
BEFORE INSERT ON events
FOR EACH ROW
EXECUTE FUNCTION lock_client_profile_avatar_mutations();

-- Payloads use serde's externally-tagged enum representation:
-- AvatarRemoved: {"AvatarRemoved":{"avatar_url":"...","removed_at":"..."}}
-- Avatar replacement: {"AvatarUpdated":{"avatar_url":"new","previous_avatar_url":"old",...}}
CREATE OR REPLACE FUNCTION enqueue_avatar_asset_cleanup()
RETURNS TRIGGER AS $
DECLARE
    removed_asset_url TEXT;
BEGIN
    IF NEW.aggregate_type <> 'ClientProfile' THEN
        RETURN NEW;
    END IF;

    IF NEW.event_type = 'AvatarRemoved' THEN
        removed_asset_url := NEW.payload->'AvatarRemoved'->>'avatar_url';

        IF removed_asset_url IS NULL OR removed_asset_url = '' THEN
            RAISE EXCEPTION 'AvatarRemoved event must contain avatar_url';
        END IF;
    ELSIF NEW.event_type = 'AvatarUpdated' THEN
        -- Initial upload has no previous asset. Replacing an image writes the
        -- source URL being detached into previous_avatar_url.
        removed_asset_url := NULLIF(
            NEW.payload->'AvatarUpdated'->>'previous_avatar_url',
            ''
        );
    ELSE
        RETURN NEW;
    END IF;

    IF removed_asset_url IS NOT NULL THEN
        INSERT INTO avatar_asset_cleanup_outbox (
            user_id,
            source_event_sequence,
            asset_url
        )
        VALUES (
            NEW.aggregate_id::UUID,
            NEW.sequence,
            removed_asset_url
        )
        ON CONFLICT (user_id, source_event_sequence) DO NOTHING;
    END IF;

    RETURN NEW;
END;
$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_enqueue_avatar_asset_cleanup ON events;
CREATE TRIGGER trg_enqueue_avatar_asset_cleanup
AFTER INSERT ON events
FOR EACH ROW
EXECUTE FUNCTION enqueue_avatar_asset_cleanup();

-- Backfill asset removals for both explicit removals and replacements that
-- may predate this migration. Older AvatarUpdated events have no
-- previous_avatar_url field and safely produce no cleanup row.
INSERT INTO avatar_asset_cleanup_outbox (user_id, source_event_sequence, asset_url)
SELECT
    aggregate_id::UUID,
    sequence,
    removed_asset_url
FROM (
    SELECT
        aggregate_id,
        sequence,
        payload->'AvatarRemoved'->>'avatar_url' AS removed_asset_url
    FROM events
    WHERE aggregate_type = 'ClientProfile'
      AND event_type = 'AvatarRemoved'

    UNION ALL

    SELECT
        aggregate_id,
        sequence,
        payload->'AvatarUpdated'->>'previous_avatar_url' AS removed_asset_url
    FROM events
    WHERE aggregate_type = 'ClientProfile'
      AND event_type = 'AvatarUpdated'
) AS detached_assets
WHERE NULLIF(removed_asset_url, '') IS NOT NULL
ON CONFLICT (user_id, source_event_sequence) DO NOTHING;
