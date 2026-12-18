-- B2 shop and first-branch foundation.
-- The current development database is disposable; verify this migration sequence
-- from an empty database. Do not use a reset strategy for shared/production data.

CREATE TABLE shops (
    shop_id UUID PRIMARY KEY,
    owner_user_id UUID NOT NULL
        REFERENCES user_credentials(user_id) ON DELETE RESTRICT,
    owner_membership_id UUID NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    description TEXT,
    logo_url TEXT,
    cover_image_url TEXT,
    status TEXT NOT NULL DEFAULT 'draft'
        CHECK (status IN ('draft', 'published', 'closed')),
    public_visibility_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    closed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK (
        (status = 'closed' AND closed_at IS NOT NULL)
        OR (status <> 'closed' AND closed_at IS NULL)
    )
);

CREATE INDEX idx_shops_owner_created
    ON shops (owner_user_id, created_at DESC);

COMMENT ON TABLE shops IS
    'Shared barbershop business identity. Owner identity is independent from barber profile and branch records.';

CREATE TABLE shop_memberships (
    membership_id UUID PRIMARY KEY,
    shop_id UUID NOT NULL REFERENCES shops(shop_id) ON DELETE RESTRICT,
    -- SET NULL preserves historical membership rows while allowing account deletion.
    user_id UUID REFERENCES user_credentials(user_id) ON DELETE SET NULL,
    membership_origin TEXT NOT NULL
        CHECK (membership_origin IN ('owner_created', 'barber_request', 'shop_invitation')),
    membership_status TEXT NOT NULL
        CHECK (membership_status IN (
            'pending_approval',
            'pending_acceptance',
            'active',
            'terminated',
            'rejected',
            'withdrawn'
        )),
    member_role TEXT NOT NULL CHECK (member_role IN ('owner', 'barber')),
    created_by_user_id UUID
        REFERENCES user_credentials(user_id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    decided_at TIMESTAMPTZ,
    ended_at TIMESTAMPTZ,
    UNIQUE (shop_id, membership_id),
    UNIQUE (shop_id, membership_id, user_id),
    CHECK (
        (membership_status IN ('pending_approval', 'pending_acceptance', 'active')
            AND user_id IS NOT NULL)
        OR membership_status IN ('terminated', 'rejected', 'withdrawn')
    ),
    CHECK (
        (member_role = 'owner' AND membership_origin = 'owner_created'
            AND membership_status = 'active')
        OR member_role = 'barber'
        OR (member_role = 'owner' AND membership_status IN ('terminated'))
    )
);

CREATE UNIQUE INDEX idx_shop_memberships_one_active_per_user
    ON shop_memberships (shop_id, user_id)
    WHERE user_id IS NOT NULL AND membership_status = 'active';

CREATE UNIQUE INDEX idx_shop_memberships_one_active_owner
    ON shop_memberships (shop_id)
    WHERE member_role = 'owner' AND membership_status = 'active';

-- Deferred because shop and its initial owner-membership row are inserted
-- together in one projection transaction.
ALTER TABLE shops
    ADD CONSTRAINT fk_shops_owner_membership
    FOREIGN KEY (shop_id, owner_membership_id, owner_user_id)
    REFERENCES shop_memberships (shop_id, membership_id, user_id)
    DEFERRABLE INITIALLY DEFERRED;

CREATE UNIQUE INDEX idx_shop_memberships_one_pending_per_user
    ON shop_memberships (shop_id, user_id)
    WHERE user_id IS NOT NULL
      AND membership_status IN ('pending_approval', 'pending_acceptance');

CREATE INDEX idx_shop_memberships_user_active
    ON shop_memberships (user_id, shop_id)
    WHERE user_id IS NOT NULL AND membership_status = 'active';

COMMENT ON TABLE shop_memberships IS
    'One row per membership lifecycle. Terminated/rejected/withdrawn rows are retained; rejoining creates a new membership_id. Manager permissions are modeled separately from barber branch assignments.';

CREATE TABLE shop_branches (
    branch_id UUID PRIMARY KEY,
    shop_id UUID NOT NULL REFERENCES shops(shop_id) ON DELETE RESTRICT,
    display_name TEXT NOT NULL CHECK (length(trim(display_name)) > 0),
    location_id UUID NOT NULL UNIQUE
        REFERENCES locations(location_id) ON DELETE RESTRICT,
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'deactivated')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (shop_id, branch_id)
);

CREATE UNIQUE INDEX idx_shop_branches_unique_display_name
    ON shop_branches (shop_id, lower(display_name));

CREATE INDEX idx_shop_branches_active_shop
    ON shop_branches (shop_id, branch_id)
    WHERE status = 'active';

COMMENT ON TABLE shop_branches IS
    'A physical shop branch with one canonical PostGIS location. Deactivation is reversible and never deletes branch/location history.';

CREATE TABLE shop_audit_events (
    shop_id UUID NOT NULL REFERENCES shops(shop_id) ON DELETE RESTRICT,
    event_sequence BIGINT NOT NULL CHECK (event_sequence >= 0),
    event_type TEXT NOT NULL,
    actor_user_id UUID REFERENCES user_credentials(user_id) ON DELETE SET NULL,
    event_payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (shop_id, event_sequence)
);

CREATE INDEX idx_shop_audit_events_timeline
    ON shop_audit_events (shop_id, occurred_at DESC);

COMMENT ON TABLE shop_audit_events IS
    'Queryable audit projection of the immutable Shop aggregate event stream. Actor references become null on account deletion; history remains available with a neutral Deleted account label.';
