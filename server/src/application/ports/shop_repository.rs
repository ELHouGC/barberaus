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

#[async_trait]
pub trait ShopRepository: Send + Sync {
    /// Lists shops for which the account currently has an active membership.
    async fn list_for_user(&self, user_id: Uuid) -> Result<Vec<ShopSummaryRecord>, RepoError>;
}
