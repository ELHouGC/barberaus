-- Serialize account deletion with new shop, membership, profile and event writes.
--
-- The deletion workflow locks user_credentials before setting deletion_requested_at.
-- These BEFORE triggers take the same row lock before checking that flag, so a
-- concurrent write either commits before deletion starts (and is then cleaned up)
-- or waits and is rejected after the deletion flag commits.

CREATE OR REPLACE FUNCTION reject_pending_account_shop_owner()
RETURNS TRIGGER AS $$
DECLARE
    deletion_blocked BOOLEAN;
BEGIN
    IF NEW.owner_user_id IS NULL THEN
        RETURN NEW;
    END IF;

    SELECT deletion_requested_at IS NOT NULL OR deleted_at IS NOT NULL
    INTO deletion_blocked
    FROM user_credentials
    WHERE user_id = NEW.owner_user_id
    FOR UPDATE;

    IF COALESCE(deletion_blocked, FALSE) THEN
        RAISE EXCEPTION 'account deletion is in progress'
            USING ERRCODE = '55000';
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE OR REPLACE FUNCTION reject_pending_account_shop_membership()
RETURNS TRIGGER AS $$
DECLARE
    deletion_blocked BOOLEAN;
BEGIN
    IF NEW.user_id IS NULL
       OR NEW.membership_status NOT IN ('pending_approval', 'pending_acceptance', 'active')
    THEN
        RETURN NEW;
    END IF;

    SELECT deletion_requested_at IS NOT NULL OR deleted_at IS NOT NULL
    INTO deletion_blocked
    FROM user_credentials
    WHERE user_id = NEW.user_id
    FOR UPDATE;

    IF COALESCE(deletion_blocked, FALSE) THEN
        RAISE EXCEPTION 'account deletion is in progress'
            USING ERRCODE = '55000';
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE OR REPLACE FUNCTION reject_pending_account_barber_profile()
RETURNS TRIGGER AS $$
DECLARE
    deletion_blocked BOOLEAN;
BEGIN
    IF NEW.user_id IS NULL THEN
        RETURN NEW;
    END IF;

    SELECT deletion_requested_at IS NOT NULL OR deleted_at IS NOT NULL
    INTO deletion_blocked
    FROM user_credentials
    WHERE user_id = NEW.user_id
    FOR UPDATE;

    IF COALESCE(deletion_blocked, FALSE) THEN
        RAISE EXCEPTION 'account deletion is in progress'
            USING ERRCODE = '55000';
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE OR REPLACE FUNCTION reject_pending_account_domain_events()
RETURNS TRIGGER AS $$
DECLARE
    account_uuid UUID;
    deletion_blocked BOOLEAN;
    referenced_account RECORD;
BEGIN
    IF NEW.aggregate_type = 'Shop' THEN
        -- These are the only Shop events used to complete account-deletion
        -- cleanup. Domain handlers still authorize the actor and target.
        IF NEW.event_type IN (
            'ShopMembershipTerminated',
            'ShopInvitationDeclined',
            'ShopJoinRequestWithdrawn'
        ) THEN
            RETURN NEW;
        END IF;

        -- Lock every existing account referenced by the event in a stable
        -- order. This closes races with a simultaneous account deletion and
        -- avoids lock-order inversions for events involving two accounts.
        FOR referenced_account IN
            SELECT
                account.user_id,
                (
                    account.deletion_requested_at IS NOT NULL
                    OR account.deleted_at IS NOT NULL
                ) AS deletion_blocked
            FROM user_credentials AS account
            WHERE NEW.payload::TEXT LIKE '%' || account.user_id::TEXT || '%'
            ORDER BY account.user_id
            FOR UPDATE OF account
        LOOP
            IF referenced_account.deletion_blocked THEN
                RAISE EXCEPTION 'shop event references an account being deleted'
                    USING ERRCODE = '55000';
            END IF;
        END LOOP;

        RETURN NEW;
    END IF;

    IF NEW.aggregate_type IN ('userAccount', 'ClientProfile') THEN
        BEGIN
            account_uuid := NEW.aggregate_id::UUID;
        EXCEPTION WHEN invalid_text_representation THEN
            RETURN NEW;
        END;
    ELSIF NEW.aggregate_type = 'BarberProfile' THEN
        IF NEW.event_type = 'BarberProfileCreated' THEN
            account_uuid := NULLIF(
                NEW.payload->'BarberProfileCreated'->>'owner_user_id',
                ''
            )::UUID;
        ELSE
            BEGIN
                SELECT user_id
                INTO account_uuid
                FROM barber_profiles
                WHERE barber_id = NEW.aggregate_id::UUID;
            EXCEPTION WHEN invalid_text_representation THEN
                RETURN NEW;
            END;

            IF NOT FOUND OR account_uuid IS NULL THEN
                RAISE EXCEPTION 'barber profile owner is no longer active'
                    USING ERRCODE = '55000';
            END IF;
        END IF;
    ELSE
        RETURN NEW;
    END IF;

    IF account_uuid IS NULL OR account_uuid = '00000000-0000-0000-0000-000000000000'::UUID THEN
        RAISE EXCEPTION 'domain event requires an active account owner'
            USING ERRCODE = '55000';
    END IF;

    SELECT deletion_requested_at IS NOT NULL OR deleted_at IS NOT NULL
    INTO deletion_blocked
    FROM user_credentials
    WHERE user_id = account_uuid
    FOR UPDATE;

    IF NOT FOUND THEN
        RAISE EXCEPTION 'domain event account does not exist'
            USING ERRCODE = '23503';
    END IF;

    IF COALESCE(deletion_blocked, FALSE) THEN
        RAISE EXCEPTION 'account deletion is in progress'
            USING ERRCODE = '55000';
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql;
