-- Supports the authenticated barber invitation inbox across all shops.
-- The existing pending-membership uniqueness index is shop-leading; this query
-- is user-leading and needs its own partial index for efficient lookup.

CREATE INDEX idx_shop_memberships_pending_invitation_user
    ON shop_memberships (user_id, created_at, membership_id)
    WHERE user_id IS NOT NULL
      AND membership_origin = 'shop_invitation'
      AND membership_status = 'pending_acceptance';
