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
    pub membership_role: String,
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

#[async_trait]
pub trait ShopRepository: Send + Sync {#[async_trait]
pub trait ShopRepository: Send + Sync {
    /// Lists shops for which the account currently has an active membership.
    async fn list_for_user(&self, user_id: Uuid) -> Result<Vec<ShopSummaryRecord>, RepoError>;

    /// Lists pending barber requests only when the caller is the shop owner.
    /// Manager access is enabled when manager-grant commands are implemented.
    async fn list_pending_join_requests(
        &self,
        shop_id: Uuid,
        owner_user_id: Uuid,
    ) -> Result<Vec<PendingShopJoinRequestRecord>, RepoError>;

    /// Lists only pending invitations addressed to this authenticated account.
    async fn list_pending_invitations_for_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<PendingShopInvitationRecord>, RepoError>;
}
