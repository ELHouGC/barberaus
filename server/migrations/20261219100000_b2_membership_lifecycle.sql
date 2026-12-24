-- B2.2 membership authority and lifecycle data model.
-- Memberships are historical lifecycle records: rejoining creates a new membership_id.
-- Manager authority and ownership proposals are separate from barber membership
-- and branch assignments. No branch-assignment workflow is introduced here.

-- A pending request/invitation can be explicitly cancelled (for example by
-- account deletion or an authorized shop action). Preserve the row as history.
ALTER TABLE shop_memberships
    DROP CONSTRAINT IF EXISTS shop_memberships_membership_status_check,
    DROP CONSTRAINT IF EXISTS shop_memberships_check;

ALTER TABLE shop_memberships
    ADD CONSTRAINT shop_memberships_membership_status_check
        CHECK (membership_status IN (
            'pending_approval',
            'pending_acceptance',
            'active',
            'terminated',
            'rejected',
            'withdrawn',
            'cancelled'
        )),
    ADD CONSTRAINT shop_memberships_user_status_check
        CHECK (
            (
                membership_status IN ('pending_approval', 'pending_acceptance', 'active')
                AND user_id IS NOT NULL
            )
            OR membership_status IN ('terminated', 'rejected', 'withdrawn', 'cancelled')
        ),
    ADD CONSTRAINT shop_memberships_pending_origin_check
        CHECK (
            (membership_status <> 'pending_approval'
                OR (membership_origin = 'barber_request' AND member_role = 'barber'))
            AND
            (membership_status <> 'pending_acceptance'
                OR (membership_origin = 'shop_invitation' AND member_role = 'barber'))
        ),
    ADD CONSTRAINT shop_memberships_lifecycle_timestamps_check
        CHECK (
            (
                membership_status IN ('pending_approval', 'pending_acceptance')
                AND decided_at IS NULL
                AND ended_at IS NULL
            )
            OR (
                membership_status = 'active'
                AND decided_at IS NOT NULL
                AND ended_at IS NULL
            )
            OR (
                membership_status IN ('terminated', 'rejected', 'withdrawn', 'cancelled')
                AND ended_at IS NOT NULL
            )
        );

COMMENT ON COLUMN shop_memberships.membership_origin IS
    'Join path: owner_created, barber_request, or shop_invitation. The origin is retained after the membership becomes active or terminates.';
COMMENT ON COLUMN shop_memberships.membership_status IS
    'Membership lifecycle: pending_approval for barber requests; pending_acceptance for shop invitations; active; and retained terminal states terminated, rejected, withdrawn, or cancelled. Rejoining creates a new membership row.';

-- Manager is an additional permission granted to an existing active barber
-- member. It is deliberately not a member_role and does not imply a branch
-- assignment. A grant row retains invitation, acceptance and revocation history.
CREATE TABLE shop_manager_grants (
    manager_grant_id UUID PRIMARY KEY,
    shop_id UUID NOT NULL,
    membership_id UUID NOT NULL,
    grant_origin TEXT NOT NULL
        CHECK (grant_origin IN ('owner_invitation', 'ownership_transfer')),
    grant_status TEXT NOT NULL
        CHECK (grant_status IN (
            'pending_acceptance',
            'active',
            'declined',
            'revoked',
            'cancelled'
        )),
    granted_by_user_id UUID
        REFERENCES user_credentials(user_id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    decided_at TIMESTAMPTZ,
    ended_at TIMESTAMPTZ,
    UNIQUE (shop_id, manager_grant_id),
    FOREIGN KEY (shop_id, membership_id)
        REFERENCES shop_memberships (shop_id, membership_id)
        ON DELETE RESTRICT,
    CHECK (
        (
            grant_status = 'pending_acceptance'
            AND decided_at IS NULL
            AND ended_at IS NULL
        )
        OR (
            grant_status = 'active'
            AND decided_at IS NOT NULL
            AND ended_at IS NULL
        )
        OR (
            grant_status IN ('declined', 'revoked', 'cancelled')
            AND decided_at IS NOT NULL
            AND ended_at IS NOT NULL
        )
    ),
    CHECK (
        grant_origin <> 'ownership_transfer'
        OR grant_status IN ('active', 'revoked', 'cancelled')
    )
);

-- A member cannot have overlapping active and pending manager grants. A
-- declined/revoked/cancelled grant remains as history and may be re-invited.
CREATE UNIQUE INDEX idx_shop_manager_grants_one_current_per_membership
    ON shop_manager_grants (shop_id, membership_id)
    WHERE grant_status IN ('pending_acceptance', 'active');

CREATE INDEX idx_shop_manager_grants_active_by_shop
    ON shop_manager_grants (shop_id, membership_id)
    WHERE grant_status = 'active';

CREATE INDEX idx_shop_manager_grants_history
    ON shop_manager_grants (shop_id, created_at DESC);

COMMENT ON TABLE shop_manager_grants IS
    'Separate manager-permission lifecycle for an existing active barber membership. Authorization must also require the linked membership to remain active. Only the shop owner may create or revoke an owner-invitation grant; accepted ownership transfer may create a manager grant for the former owner.';

-- Ownership transfer is a two-party proposal against an already active
-- membership. Acceptance must atomically update both membership roles, the
-- shops owner pointer, manager grants and the aggregate audit projection.
CREATE TABLE shop_ownership_transfers (
    transfer_id UUID PRIMARY KEY,
    shop_id UUID NOT NULL REFERENCES shops(shop_id) ON DELETE RESTRICT,
    from_membership_id UUID NOT NULL,
    proposed_owner_membership_id UUID NOT NULL,
    previous_owner_user_id UUID
        REFERENCES user_credentials(user_id) ON DELETE SET NULL,
    proposed_owner_user_id UUID
        REFERENCES user_credentials(user_id) ON DELETE SET NULL,
    previous_owner_role TEXT NOT NULL
        CHECK (previous_owner_role IN ('barber', 'manager')),
    transfer_status TEXT NOT NULL
        CHECK (transfer_status IN (
            'pending_acceptance',
            'accepted',
            'rejected',
            'withdrawn',
            'cancelled'
        )),
    decided_by_user_id UUID
        REFERENCES user_credentials(user_id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    decided_at TIMESTAMPTZ,
    ended_at TIMESTAMPTZ,
    FOREIGN KEY (shop_id, from_membership_id)
        REFERENCES shop_memberships (shop_id, membership_id)
        ON DELETE RESTRICT,
    FOREIGN KEY (shop_id, proposed_owner_membership_id)
        REFERENCES shop_memberships (shop_id, membership_id)
        ON DELETE RESTRICT,
    CHECK (from_membership_id <> proposed_owner_membership_id),
    CHECK (
        (
            transfer_status = 'pending_acceptance'
            AND decided_at IS NULL
            AND ended_at IS NULL
        )
        OR (
            transfer_status IN ('accepted', 'rejected')
            AND decided_at IS NOT NULL
            AND ended_at IS NOT NULL
        )
        OR (
            transfer_status IN ('withdrawn', 'cancelled')
            AND ended_at IS NOT NULL
        )
    )
);

-- There can be only one unresolved proposal per shop, and a target cannot
-- receive multiple simultaneous proposals for the same shop.
CREATE UNIQUE INDEX idx_shop_ownership_transfers_one_pending_per_shop
    ON shop_ownership_transfers (shop_id)
    WHERE transfer_status = 'pending_acceptance';

CREATE UNIQUE INDEX idx_shop_ownership_transfers_one_pending_per_target
    ON shop_ownership_transfers (shop_id, proposed_owner_membership_id)
    WHERE transfer_status = 'pending_acceptance';

CREATE INDEX idx_shop_ownership_transfers_history
    ON shop_ownership_transfers (shop_id, created_at DESC);

COMMENT ON TABLE shop_ownership_transfers IS
    'Historical two-party ownership proposals. The target must be an existing active shop member and must accept. Acceptance is projected atomically; the previous owner becomes a barber member or receives manager permission as selected in the proposal.';

COMMENT ON COLUMN shop_ownership_transfers.previous_owner_role IS
    'Role selected for the former owner after acceptance: barber or manager. Manager permission is represented by a shop_manager_grants row, not by a membership role.';
