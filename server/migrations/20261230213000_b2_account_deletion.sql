-- Resumable, non-owner account deletion. Shop ownership must be transferred first.
-- Terminal shop relationship rows are retained with nullable account references.

ALTER TABLE user_credentials
    ADD COLUMN deletion_requested_at TIMESTAMPTZ,
    ADD COLUMN deleted_at TIMESTAMPTZ,
    ADD CONSTRAINT ck_user_credentials_deleted_after_request
        CHECK (deleted_at IS NULL OR deletion_requested_at IS NOT NULL);

CREATE INDEX idx_user_credentials_deletion_pending
    ON user_credentials (deletion_requested_at)
    WHERE deletion_requested_at IS NOT NULL AND deleted_at IS NULL;

ALTER TABLE barber_profiles
    ALTER COLUMN user_id DROP NOT NULL;

ALTER TABLE barber_profiles
    DROP CONSTRAINT IF EXISTS barber_profiles_user_id_fkey;

ALTER TABLE barber_profiles
    ADD CONSTRAINT barber_profiles_user_id_fkey
    FOREIGN KEY (user_id) REFERENCES user_credentials(user_id) ON DELETE SET NULL;

CREATE OR REPLACE FUNCTION reject_pending_account_shop_owner()
RETURNS TRIGGER AS $$
BEGIN
    IF NEW.owner_user_id IS NOT NULL AND EXISTS (
        SELECT 1 FROM user_credentials
        WHERE user_id = NEW.owner_user_id
          AND (deletion_requested_at IS NOT NULL OR deleted_at IS NOT NULL)
    ) THEN
        RAISE EXCEPTION 'account deletion is in progress' USING ERRCODE = '55000';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_reject_pending_account_shop_owner
BEFORE INSERT OR UPDATE OF owner_user_id ON shops
FOR EACH ROW EXECUTE FUNCTION reject_pending_account_shop_owner();

CREATE OR REPLACE FUNCTION reject_pending_account_shop_membership()
RETURNS TRIGGER AS $$
BEGIN
    IF NEW.user_id IS NOT NULL
       AND NEW.membership_status IN ('pending_approval','pending_acceptance','active')
       AND EXISTS (
            SELECT 1 FROM user_credentials
            WHERE user_id = NEW.user_id
              AND (deletion_requested_at IS NOT NULL OR deleted_at IS NOT NULL)
       )
    THEN
        RAISE EXCEPTION 'account deletion is in progress' USING ERRCODE = '55000';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_reject_pending_account_shop_membership
BEFORE INSERT OR UPDATE OF user_id, membership_status ON shop_memberships
FOR EACH ROW EXECUTE FUNCTION reject_pending_account_shop_membership();

CREATE OR REPLACE FUNCTION reject_pending_account_barber_profile()
RETURNS TRIGGER AS $$
BEGIN
    IF NEW.user_id IS NOT NULL AND EXISTS (
        SELECT 1 FROM user_credentials
        WHERE user_id = NEW.user_id
          AND (deletion_requested_at IS NOT NULL OR deleted_at IS NOT NULL)
    ) THEN
        RAISE EXCEPTION 'account deletion is in progress' USING ERRCODE = '55000';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_reject_pending_account_barber_profile
BEFORE INSERT OR UPDATE OF user_id ON barber_profiles
FOR EACH ROW EXECUTE FUNCTION reject_pending_account_barber_profile();

-- User-owned event streams cannot accept new writes after deletion starts.
-- Shop events remain writable so the deletion workflow can terminate relations
-- through the Shop aggregate and preserve the existing owner/manager notifications.
CREATE OR REPLACE FUNCTION reject_pending_account_domain_events()
RETURNS TRIGGER AS $$
DECLARE
    account_uuid UUID;
BEGIN
    IF NEW.aggregate_type IN ('userAccount', 'ClientProfile') THEN
        BEGIN
            account_uuid := NEW.aggregate_id::UUID;
        EXCEPTION WHEN invalid_text_representation THEN
            RETURN NEW;
        END;
    ELSIF NEW.aggregate_type = 'BarberProfile' THEN
        IF NEW.event_type = 'BarberProfileCreated' THEN
            account_uuid := NULLIF(
                NEW.payload->'BarberProfileCreated'->>'owner_user_id', ''
            )::UUID;
        ELSE
            BEGIN
                SELECT user_id INTO account_uuid
                FROM barber_profiles
                WHERE barber_id = NEW.aggregate_id::UUID;
            EXCEPTION WHEN invalid_text_representation THEN
                RETURN NEW;
            END;

            -- A deleted profile is retained only as anonymous historical data.
            -- It must never accept additional aggregate events.
            IF NOT FOUND OR account_uuid IS NULL THEN
                RAISE EXCEPTION 'barber profile owner is no longer active'
                    USING ERRCODE = '55000';
            END IF;
        END IF;
    ELSE
        RETURN NEW;
    END IF;

    IF account_uuid IS NOT NULL AND EXISTS (
        SELECT 1 FROM user_credentials
        WHERE user_id = account_uuid
          AND (deletion_requested_at IS NOT NULL OR deleted_at IS NOT NULL)
    ) THEN
        RAISE EXCEPTION 'account deletion is in progress' USING ERRCODE = '55000';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_reject_pending_account_domain_events
BEFORE INSERT ON events
FOR EACH ROW EXECUTE FUNCTION reject_pending_account_domain_events();

COMMENT ON COLUMN user_credentials.deletion_requested_at IS
    'Non-null while resumable account deletion is in progress. All protected routes are blocked except DELETE /api/v1/me/account.';
COMMENT ON COLUMN user_credentials.deleted_at IS
    'Tombstone timestamp. Direct identity fields are anonymized while required shop/event history remains pseudonymous.';
