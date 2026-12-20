-- Session workspace is not an account capability.
-- Ownership is canonical in barber_profiles.user_id; never persist the selected
-- workspace as a boolean on user_credentials.
ALTER TABLE user_credentials
    DROP COLUMN IF EXISTS is_barber_profile_active;
