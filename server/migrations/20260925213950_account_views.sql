-- Account-scoped JSONB projections for the user-account and client-profile aggregates.
-- postgres_es::PostgresViewRepository requires the standard view_id column.
-- The view_id value is the authenticated user_id rendered as UUID text.
CREATE TABLE account_views (
    view_id VARCHAR(255) PRIMARY KEY,
    version BIGINT NOT NULL DEFAULT 0,
    payload JSONB NOT NULL,
    last_updated TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);

COMMENT ON TABLE account_views IS
    'Account-scoped read model. view_id is the authenticated user_id in UUID text form. Contains identity and client-profile data only.';

-- Identity / authentication queries.
CREATE UNIQUE INDEX idx_account_views_identity_email
    ON account_views ((payload->'identity'->>'email'))
    WHERE payload->'identity'->>'email' IS NOT NULL;

CREATE INDEX idx_account_views_identity_verified
    ON account_views (((payload->'identity'->>'is_email_verified')::boolean))
    WHERE payload->'identity'->>'is_email_verified' IS NOT NULL;

-- Client-profile queries.
CREATE INDEX idx_account_views_client_city
    ON account_views ((payload->'client_profile'->>'city'))
    WHERE payload->'client_profile' IS NOT NULL;

CREATE INDEX idx_account_views_client_styles
    ON account_views USING GIN ((payload->'client_profile'->'selected_styles'))
    WHERE payload->'client_profile' IS NOT NULL;

CREATE INDEX idx_account_views_client_followed_barbers
    ON account_views USING GIN ((payload->'client_profile'->'followed_barber_ids'))
    WHERE payload->'client_profile' IS NOT NULL;

CREATE OR REPLACE FUNCTION update_account_views_timestamp()
RETURNS TRIGGER AS $$
BEGIN
    NEW.last_updated = CURRENT_TIMESTAMP;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_update_account_views_timestamp
BEFORE UPDATE ON account_views
FOR EACH ROW
EXECUTE FUNCTION update_account_views_timestamp();
