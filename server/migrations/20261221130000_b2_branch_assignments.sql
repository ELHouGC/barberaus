-- B2 barber-to-branch assignment lifecycle.
-- Assignment rows are retained after rejection, withdrawal, cancellation or ending.
-- A member may hold multiple branch assignments, but only one pending/active
-- assignment for a given shop membership and branch at a time.

CREATE TABLE shop_branch_assignments (
    assignment_id UUID PRIMARY KEY,
    shop_id UUID NOT NULL,
    membership_id UUID NOT NULL,
    branch_id UUID NOT NULL,
    assignment_status TEXT NOT NULL
        CHECK (assignment_status IN (
            'pending_approval',
            'active',
            'rejected',
            'withdrawn',
            'cancelled',
            'ended'
        )),
    requested_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    decided_by_user_id UUID
        REFERENCES user_credentials(user_id) ON DELETE SET NULL,
    decided_at TIMESTAMPTZ,
    ended_by_user_id UUID
        REFERENCES user_credentials(user_id) ON DELETE SET NULL,
    ended_at TIMESTAMPTZ,
    FOREIGN KEY (shop_id, membership_id)
        REFERENCES shop_memberships(shop_id, membership_id) ON DELETE RESTRICT,
    FOREIGN KEY (shop_id, branch_id)
        REFERENCES shop_branches(shop_id, branch_id) ON DELETE RESTRICT,
    CHECK (
        (assignment_status = 'pending_approval'
            AND decided_at IS NULL AND ended_at IS NULL)
        OR (assignment_status = 'active'
            AND decided_at IS NOT NULL AND ended_at IS NULL)
        OR (assignment_status = 'rejected'
            AND decided_at IS NOT NULL AND ended_at IS NOT NULL)
        OR (assignment_status IN ('withdrawn', 'cancelled')
            AND ended_at IS NOT NULL)
        OR (assignment_status = 'ended'
            AND decided_at IS NOT NULL AND ended_at IS NOT NULL)
    )
);

CREATE UNIQUE INDEX idx_shop_branch_assignments_one_current
    ON shop_branch_assignments (shop_id, membership_id, branch_id)
    WHERE assignment_status IN ('pending_approval', 'active');

CREATE INDEX idx_shop_branch_assignments_shop_branch_status
    ON shop_branch_assignments (shop_id, branch_id, assignment_status);

CREATE INDEX idx_shop_branch_assignments_membership_history
    ON shop_branch_assignments (shop_id, membership_id, requested_at DESC);
