-- Once account deletion has started, no new Shop event may create another
-- relationship with that account. The three terminal transitions below remain
-- permitted because AccountDeletionService uses the Shop aggregate to decline
-- invitations, withdraw join requests and leave active memberships.
CREATE OR REPLACE FUNCTION reject_pending_account_domain_events()
RETURNS TRIGGER AS $$
DECLARE
    account_uuid UUID;
BEGIN
    IF NEW.aggregate_type = 'Shop' THEN
        IF NEW.event_type IN (
            'ShopMembershipTerminated',
            'ShopInvitationDeclined',
            'ShopJoinRequestWithdrawn'
        ) THEN
            RETURN NEW;
        END IF;

        IF EXISTS (
            SELECT 1
            FROM user_credentials AS account
            WHERE (account.deletion_requested_at IS NOT NULL OR account.deleted_at IS NOT NULL)
              AND NEW.payload::TEXT LIKE '%' || account.user_id::TEXT || '%'
        ) THEN
            RAISE EXCEPTION 'shop event references an account being deleted'
                USING ERRCODE = '55000';
        END IF;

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

            IF NOT FOUND OR account_uuid IS NULL THEN
                RAISE EXCEPTION 'barber profile owner is no longer active'
                    USING ERRCODE = '55000';
            END IF;
        END IF;
    ELSE
        RETURN NEW;
    END IF;

    IF account_uuid IS NOT NULL AND EXISTS (
        SELECT 1
        FROM user_credentials
        WHERE user_id = account_uuid
          AND (deletion_requested_at IS NOT NULL OR deleted_at IS NOT NULL)
    ) THEN
        RAISE EXCEPTION 'account deletion is in progress'
            USING ERRCODE = '55000';
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql;
