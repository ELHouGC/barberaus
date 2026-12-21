use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::repo_error::RepoError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShopSummaryRecord {
    pub shop_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub status: String,
    pub public_visibility_enabled: bool,
    pub membership_role: String,
    pub is_manager: bool,
    pub branch_count: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingShopJoinRequestRecord {
    pub membership_id: Uuid,
    pub barber_id: Uuid,
    pub display_name: String,
    pub submitted_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingShopInvitationRecord {
    pub shop_id: Uuid,
    pub shop_name: String,
    pub membership_id: Uuid,
    pub invited_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingShopManagerInvitationRecord {
    pub shop_id: Uuid,
    pub shop_name: String,
    pub manager_grant_id: Uuid,
    pub invited_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShopManagerGrantRecord {
    pub manager_grant_id: Uuid,
    pub membership_id: Uuid,
    pub user_id: Uuid,
    pub barber_id: Uuid,
    pub display_name: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingShopOwnershipTransferRecord {
    pub shop_id: Uuid,
    pub shop_name: String,
    pub transfer_id: Uuid,
    pub previous_owner_user_id: Uuid,
    pub previous_owner_role: String,
    pub proposed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShopMemberRecord {
    pub membership_id: Uuid,
    pub user_id: Uuid,
    pub barber_id: Uuid,
    pub display_name: String,
    pub member_role: String,
    pub is_manager: bool,
    pub joined_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShopBranchAssignmentRecord {
    pub assignment_id: Uuid,
    pub membership_id: Uuid,
    pub branch_id: Uuid,
    pub branch_display_name: String,
    pub branch_status: String,
    pub barber_id: Option<Uuid>,
    pub display_name: String,
    pub assignment_status: String,
    pub requested_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
}

#[async_trait]
pub trait ShopRepository: Send + Sync {
    /// Lists shops for which the account currently has an active membership.
    async fn list_for_user(&self, user_id: Uuid) -> Result<Vec<ShopSummaryRecord>, RepoError>;

    /// Lists pending barber requests for the owner or a currently active manager.
    async fn list_pending_join_requests(
        &self,
        shop_id: Uuid,
        actor_user_id: Uuid,
    ) -> Result<Vec<PendingShopJoinRequestRecord>, RepoError>;

    /// Lists only pending invitations addressed to this authenticated account.
    async fn list_pending_invitations_for_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<PendingShopInvitationRecord>, RepoError>;

    /// Lists pending manager invitations addressed to an active barber member.
    async fn list_pending_manager_invitations_for_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<PendingShopManagerInvitationRecord>, RepoError>;

    /// Lists current (pending or active) manager grants for the shop owner.
    async fn list_manager_grants_for_owner(
        &self,
        shop_id: Uuid,
        owner_user_id: Uuid,
    ) -> Result<Vec<ShopManagerGrantRecord>, RepoError>;

    async fn list_pending_ownership_transfers_for_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<PendingShopOwnershipTransferRecord>, RepoError>;

    /// Lists current and historical assignments for the owner or an active manager.
    async fn list_branch_assignments_for_manager(
        &self,
        shop_id: Uuid,
        actor_user_id: Uuid,
    ) -> Result<Vec<ShopBranchAssignmentRecord>, RepoError>;

    /// Lists current and historical assignments belonging to the authenticated member.
    async fn list_my_branch_assignments(
        &self,
        shop_id: Uuid,
        member_user_id: Uuid,
    ) -> Result<Vec<ShopBranchAssignmentRecord>, RepoError>;

    /// Lists active shop members for the owner or an active manager.
    async fn list_active_members_for_manager(
        &self,
        shop_id: Uuid,
        actor_user_id: Uuid,
    ) -> Result<Vec<ShopMemberRecord>, RepoError>;
}
