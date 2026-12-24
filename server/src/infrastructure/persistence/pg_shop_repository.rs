use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use crate::application::ports::{
    repo_error::RepoError,
    shop_repository::{
        PendingShopInvitationRecord, PendingShopJoinRequestRecord,
        PendingShopManagerInvitationRecord, PendingShopOwnershipTransferRecord,
        ShopBranchAssignmentRecord, ShopManagerGrantRecord, ShopMemberRecord, ShopRepository,
        ShopSummaryRecord,
    },
};

pub struct PgShopRepository {
    pool: PgPool,
}

impl PgShopRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ShopRepository for PgShopRepository {
    async fn list_for_user(&self, user_id: Uuid) -> Result<Vec<ShopSummaryRecord>, RepoError> {
        sqlx::query_as::<_, ShopSummaryRow>(
            r#"
            SELECT
                shop.shop_id,
                shop.name,
                shop.description,
                shop.status,
                shop.public_visibility_enabled,
                membership.member_role AS membership_role,
                EXISTS (
                    SELECT 1
                    FROM shop_manager_grants AS manager_grant
                    WHERE manager_grant.shop_id = membership.shop_id
                      AND manager_grant.membership_id = membership.membership_id
                      AND manager_grant.grant_status = 'active'
                ) AS is_manager,
                (
                    SELECT COUNT(*)::BIGINT
                    FROM shop_branches AS branch
                    WHERE branch.shop_id = shop.shop_id
                ) AS branch_count,
                shop.created_at
            FROM shops AS shop
            INNER JOIN shop_memberships AS membership
                ON membership.shop_id = shop.shop_id
               AND membership.user_id = $1
               AND membership.membership_status = 'active'
            ORDER BY shop.created_at DESC, shop.shop_id
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("shop.list_for_user"))
        .map(|rows| rows.into_iter().map(Into::into).collect())
    }

    async fn list_pending_join_requests(
        &self,
        shop_id: Uuid,
        actor_user_id: Uuid,
    ) -> Result<Vec<PendingShopJoinRequestRecord>, RepoError> {
        sqlx::query_as::<_, PendingJoinRequestRow>(
            r#"
            SELECT
                membership.membership_id,
                barber.barber_id,
                barber.display_name,
                membership.created_at AS submitted_at
            FROM shops AS shop
            INNER JOIN shop_memberships AS membership
                ON membership.shop_id = shop.shop_id
               AND membership.membership_status = 'pending_approval'
               AND membership.membership_origin = 'barber_request'
            INNER JOIN barber_profiles AS barber
                ON barber.user_id = membership.user_id
            WHERE shop.shop_id = $1
              AND (
                  shop.owner_user_id = $2
                  OR EXISTS (
                      SELECT 1
                      FROM shop_manager_grants AS manager_grant
                      INNER JOIN shop_memberships AS manager_membership
                          ON manager_membership.shop_id = manager_grant.shop_id
                         AND manager_membership.membership_id = manager_grant.membership_id
                         AND manager_membership.user_id = $2
                         AND manager_membership.membership_status = 'active'
                         AND manager_membership.member_role = 'barber'
                      WHERE manager_grant.shop_id = shop.shop_id
                        AND manager_grant.grant_status = 'active'
                  )
              )
            ORDER BY membership.created_at, membership.membership_id
            "#,
        )
        .bind(shop_id)
        .bind(actor_user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("shop.list_pending_join_requests"))
        .map(|rows| rows.into_iter().map(Into::into).collect())
    }
    async fn list_pending_invitations_for_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<PendingShopInvitationRecord>, RepoError> {
        sqlx::query_as::<_, PendingShopInvitationRow>(
            r#"
            SELECT
                membership.shop_id,
                shop.name AS shop_name,
                membership.membership_id,
                membership.created_at AS invited_at
            FROM shop_memberships AS membership
            INNER JOIN shops AS shop ON shop.shop_id = membership.shop_id
            WHERE membership.user_id = $1
              AND membership.membership_origin = 'shop_invitation'
              AND membership.membership_status = 'pending_acceptance'
            ORDER BY membership.created_at, membership.membership_id
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("shop.list_pending_invitations_for_user"))
        .map(|rows| rows.into_iter().map(Into::into).collect())
    }

    async fn list_pending_manager_invitations_for_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<PendingShopManagerInvitationRecord>, RepoError> {
        sqlx::query_as::<_, PendingShopManagerInvitationRow>(
            r#"
            SELECT
                grant_row.shop_id,
                shop.name AS shop_name,
                grant_row.manager_grant_id,
                grant_row.created_at AS invited_at
            FROM shop_manager_grants AS grant_row
            INNER JOIN shops AS shop ON shop.shop_id = grant_row.shop_id
            INNER JOIN shop_memberships AS membership
                ON membership.shop_id = grant_row.shop_id
               AND membership.membership_id = grant_row.membership_id
               AND membership.user_id = $1
               AND membership.membership_status = 'active'
               AND membership.member_role = 'barber'
            WHERE grant_row.grant_status = 'pending_acceptance'
            ORDER BY grant_row.created_at, grant_row.manager_grant_id
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("shop.list_pending_manager_invitations_for_user"))
        .map(|rows| rows.into_iter().map(Into::into).collect())
    }

    async fn list_manager_grants_for_owner(
        &self,
        shop_id: Uuid,
        owner_user_id: Uuid,
    ) -> Result<Vec<ShopManagerGrantRecord>, RepoError> {
        sqlx::query_as::<_, ShopManagerGrantRow>(
            r#"
            SELECT
                grant_row.manager_grant_id,
                membership.membership_id,
                membership.user_id,
                barber.barber_id,
                barber.display_name,
                grant_row.grant_status AS status,
                grant_row.created_at
            FROM shops AS shop
            INNER JOIN shop_manager_grants AS grant_row
                ON grant_row.shop_id = shop.shop_id
               AND grant_row.grant_status IN ('pending_acceptance', 'active')
            INNER JOIN shop_memberships AS membership
                ON membership.shop_id = grant_row.shop_id
               AND membership.membership_id = grant_row.membership_id
               AND membership.membership_status = 'active'
               AND membership.member_role = 'barber'
            INNER JOIN barber_profiles AS barber
                ON barber.user_id = membership.user_id
            WHERE shop.shop_id = $1
              AND shop.owner_user_id = $2
            ORDER BY grant_row.created_at, grant_row.manager_grant_id
            "#,
        )
        .bind(shop_id)
        .bind(owner_user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("shop.list_manager_grants_for_owner"))
        .map(|rows| rows.into_iter().map(Into::into).collect())
    }

    async fn list_pending_ownership_transfers_for_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<PendingShopOwnershipTransferRecord>, RepoError> {
        sqlx::query_as::<_, PendingOwnershipTransferRow>(
            r#"SELECT transfer.shop_id, shop.name AS shop_name, transfer.transfer_id,
                      transfer.previous_owner_user_id, transfer.previous_owner_role, transfer.created_at AS proposed_at
               FROM shop_ownership_transfers AS transfer
               INNER JOIN shops AS shop ON shop.shop_id=transfer.shop_id
               WHERE transfer.proposed_owner_user_id=$1 AND transfer.transfer_status='pending_acceptance'
               ORDER BY transfer.created_at, transfer.transfer_id"#,
        ).bind(user_id).fetch_all(&self.pool).await
            .map_err(db_err("shop.list_pending_ownership_transfers"))
            .map(|rows| rows.into_iter().map(Into::into).collect())
    }

    async fn list_branch_assignments_for_manager(
        &self,
        shop_id: Uuid,
        actor_user_id: Uuid,
    ) -> Result<Vec<ShopBranchAssignmentRecord>, RepoError> {
        sqlx::query_as::<_, ShopBranchAssignmentRow>(
            r#"
            SELECT
                assignment.assignment_id,
                assignment.membership_id,
                assignment.branch_id,
                branch.display_name AS branch_display_name,
                branch.status AS branch_status,
                barber.barber_id,
                COALESCE(barber.display_name, 'Deleted account') AS display_name,
                assignment.assignment_status,
                assignment.requested_at,
                assignment.decided_at,
                assignment.ended_at
            FROM shops AS shop
            INNER JOIN shop_branch_assignments AS assignment
                ON assignment.shop_id = shop.shop_id
            INNER JOIN shop_branches AS branch
                ON branch.shop_id = assignment.shop_id
               AND branch.branch_id = assignment.branch_id
            INNER JOIN shop_memberships AS membership
                ON membership.shop_id = assignment.shop_id
               AND membership.membership_id = assignment.membership_id
            LEFT JOIN barber_profiles AS barber
                ON barber.user_id = membership.user_id
            WHERE shop.shop_id = $1
              AND (
                  shop.owner_user_id = $2
                  OR EXISTS (
                      SELECT 1
                      FROM shop_manager_grants AS manager_grant
                      INNER JOIN shop_memberships AS manager_membership
                          ON manager_membership.shop_id = manager_grant.shop_id
                         AND manager_membership.membership_id = manager_grant.membership_id
                         AND manager_membership.user_id = $2
                         AND manager_membership.membership_status = 'active'
                         AND manager_membership.member_role = 'barber'
                      WHERE manager_grant.shop_id = shop.shop_id
                        AND manager_grant.grant_status = 'active'
                  )
              )
            ORDER BY assignment.requested_at DESC, assignment.assignment_id
            "#,
        )
        .bind(shop_id)
        .bind(actor_user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("shop.list_branch_assignments_for_manager"))
        .map(|rows| rows.into_iter().map(Into::into).collect())
    }

    async fn list_my_branch_assignments(
        &self,
        shop_id: Uuid,
        member_user_id: Uuid,
    ) -> Result<Vec<ShopBranchAssignmentRecord>, RepoError> {
        sqlx::query_as::<_, ShopBranchAssignmentRow>(
            r#"
            SELECT
                assignment.assignment_id,
                assignment.membership_id,
                assignment.branch_id,
                branch.display_name AS branch_display_name,
                branch.status AS branch_status,
                barber.barber_id,
                COALESCE(barber.display_name, 'Deleted account') AS display_name,
                assignment.assignment_status,
                assignment.requested_at,
                assignment.decided_at,
                assignment.ended_at
            FROM shop_branch_assignments AS assignment
            INNER JOIN shop_branches AS branch
                ON branch.shop_id = assignment.shop_id
               AND branch.branch_id = assignment.branch_id
            INNER JOIN shop_memberships AS membership
                ON membership.shop_id = assignment.shop_id
               AND membership.membership_id = assignment.membership_id
               AND membership.user_id = $2
            LEFT JOIN barber_profiles AS barber
                ON barber.user_id = membership.user_id
            WHERE assignment.shop_id = $1
            ORDER BY assignment.requested_at DESC, assignment.assignment_id
            "#,
        )
        .bind(shop_id)
        .bind(member_user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("shop.list_my_branch_assignments"))
        .map(|rows| rows.into_iter().map(Into::into).collect())
    }

    async fn list_active_members_for_manager(
        &self,
        shop_id: Uuid,
        actor_user_id: Uuid,
    ) -> Result<Vec<ShopMemberRecord>, RepoError> {
        sqlx::query_as::<_, ShopMemberRow>(
            r#"
            SELECT
                membership.membership_id,
                membership.user_id,
                barber.barber_id,
                barber.display_name,
                membership.member_role,
                EXISTS (
                    SELECT 1
                    FROM shop_manager_grants AS manager_grant
                    WHERE manager_grant.shop_id = membership.shop_id
                      AND manager_grant.membership_id = membership.membership_id
                      AND manager_grant.grant_status = 'active'
                ) AS is_manager,
                COALESCE(membership.decided_at, membership.created_at) AS joined_at
            FROM shops AS shop
            INNER JOIN shop_memberships AS membership
                ON membership.shop_id = shop.shop_id
               AND membership.membership_status = 'active'
            INNER JOIN barber_profiles AS barber
                ON barber.user_id = membership.user_id
            WHERE shop.shop_id = $1
              AND (
                  shop.owner_user_id = $2
                  OR EXISTS (
                      SELECT 1
                      FROM shop_manager_grants AS manager_grant
                      INNER JOIN shop_memberships AS manager_membership
                          ON manager_membership.shop_id = manager_grant.shop_id
                         AND manager_membership.membership_id = manager_grant.membership_id
                         AND manager_membership.user_id = $2
                         AND manager_membership.membership_status = 'active'
                         AND manager_membership.member_role = 'barber'
                      WHERE manager_grant.shop_id = shop.shop_id
                        AND manager_grant.grant_status = 'active'
                  )
              )
            ORDER BY
                CASE WHEN membership.member_role = 'owner' THEN 0 ELSE 1 END,
                joined_at,
                membership.membership_id
            "#,
        )
        .bind(shop_id)
        .bind(actor_user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("shop.list_active_members_for_manager"))
        .map(|rows| rows.into_iter().map(Into::into).collect())
    }
}

#[derive(sqlx::FromRow)]
struct PendingShopManagerInvitationRow {
    shop_id: Uuid,
    shop_name: String,
    manager_grant_id: Uuid,
    invited_at: chrono::DateTime<chrono::Utc>,
}

impl From<PendingShopManagerInvitationRow> for PendingShopManagerInvitationRecord {
    fn from(row: PendingShopManagerInvitationRow) -> Self {
        Self {
            shop_id: row.shop_id,
            shop_name: row.shop_name,
            manager_grant_id: row.manager_grant_id,
            invited_at: row.invited_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct PendingOwnershipTransferRow {
    shop_id: Uuid,
    shop_name: String,
    transfer_id: Uuid,
    previous_owner_user_id: Uuid,
    previous_owner_role: String,
    proposed_at: chrono::DateTime<chrono::Utc>,
}
impl From<PendingOwnershipTransferRow> for PendingShopOwnershipTransferRecord {
    fn from(row: PendingOwnershipTransferRow) -> Self {
        Self {
            shop_id: row.shop_id,
            shop_name: row.shop_name,
            transfer_id: row.transfer_id,
            previous_owner_user_id: row.previous_owner_user_id,
            previous_owner_role: row.previous_owner_role,
            proposed_at: row.proposed_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct ShopBranchAssignmentRow {
    assignment_id: Uuid,
    membership_id: Uuid,
    branch_id: Uuid,
    branch_display_name: String,
    branch_status: String,
    barber_id: Option<Uuid>,
    display_name: String,
    assignment_status: String,
    requested_at: chrono::DateTime<chrono::Utc>,
    decided_at: Option<chrono::DateTime<chrono::Utc>>,
    ended_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl From<ShopBranchAssignmentRow> for ShopBranchAssignmentRecord {
    fn from(row: ShopBranchAssignmentRow) -> Self {
        Self {
            assignment_id: row.assignment_id,
            membership_id: row.membership_id,
            branch_id: row.branch_id,
            branch_display_name: row.branch_display_name,
            branch_status: row.branch_status,
            barber_id: row.barber_id,
            display_name: row.display_name,
            assignment_status: row.assignment_status,
            requested_at: row.requested_at,
            decided_at: row.decided_at,
            ended_at: row.ended_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct ShopMemberRow {
    membership_id: Uuid,
    user_id: Uuid,
    barber_id: Uuid,
    display_name: String,
    member_role: String,
    is_manager: bool,
    joined_at: chrono::DateTime<chrono::Utc>,
}

impl From<ShopMemberRow> for ShopMemberRecord {
    fn from(row: ShopMemberRow) -> Self {
        Self {
            membership_id: row.membership_id,
            user_id: row.user_id,
            barber_id: row.barber_id,
            display_name: row.display_name,
            member_role: row.member_role,
            is_manager: row.is_manager,
            joined_at: row.joined_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct ShopManagerGrantRow {
    manager_grant_id: Uuid,
    membership_id: Uuid,
    user_id: Uuid,
    barber_id: Uuid,
    display_name: String,
    status: String,
    created_at: chrono::DateTime<chrono::Utc>,
}

impl From<ShopManagerGrantRow> for ShopManagerGrantRecord {
    fn from(row: ShopManagerGrantRow) -> Self {
        Self {
            manager_grant_id: row.manager_grant_id,
            membership_id: row.membership_id,
            user_id: row.user_id,
            barber_id: row.barber_id,
            display_name: row.display_name,
            status: row.status,
            created_at: row.created_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct PendingShopInvitationRow {
    shop_id: Uuid,
    shop_name: String,
    membership_id: Uuid,
    invited_at: chrono::DateTime<chrono::Utc>,
}

impl From<PendingShopInvitationRow> for PendingShopInvitationRecord {
    fn from(row: PendingShopInvitationRow) -> Self {
        Self {
            shop_id: row.shop_id,
            shop_name: row.shop_name,
            membership_id: row.membership_id,
            invited_at: row.invited_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct ShopSummaryRow {
    shop_id: Uuid,
    name: String,
    description: Option<String>,
    status: String,
    public_visibility_enabled: bool,
    membership_role: String,
    is_manager: bool,
    branch_count: i64,
    created_at: chrono::DateTime<chrono::Utc>,
}

impl From<ShopSummaryRow> for ShopSummaryRecord {
    fn from(row: ShopSummaryRow) -> Self {
        Self {
            shop_id: row.shop_id,
            name: row.name,
            description: row.description,
            status: row.status,
            public_visibility_enabled: row.public_visibility_enabled,
            membership_role: row.membership_role,
            is_manager: row.is_manager,
            branch_count: row.branch_count,
            created_at: row.created_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct PendingJoinRequestRow {
    membership_id: Uuid,
    barber_id: Uuid,
    display_name: String,
    submitted_at: chrono::DateTime<chrono::Utc>,
}

impl From<PendingJoinRequestRow> for PendingShopJoinRequestRecord {
    fn from(row: PendingJoinRequestRow) -> Self {
        Self {
            membership_id: row.membership_id,
            barber_id: row.barber_id,
            display_name: row.display_name,
            submitted_at: row.submitted_at,
        }
    }
}

fn db_err(operation: &'static str) -> impl FnOnce(sqlx::Error) -> RepoError {
    move |error| {
        let unavailable = matches!(
            error,
            sqlx::Error::PoolTimedOut | sqlx::Error::PoolClosed | sqlx::Error::Io(_)
        );
        let source = Box::new(error);

        if unavailable {
            RepoError::Unavailable { operation, source }
        } else {
            RepoError::Unexpected { operation, source }
        }
    }
}
