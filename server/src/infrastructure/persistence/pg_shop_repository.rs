use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use crate::application::ports::{
    repo_error::RepoError,
    shop_repository::{ShopRepository, ShopSummaryRecord},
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
                membership.member_role AS membership_role,
                COUNT(branch.branch_id)::BIGINT AS branch_count,
                shop.created_at
            FROM shops AS shop
            INNER JOIN shop_memberships AS membership
                ON membership.shop_id = shop.shop_id
               AND membership.user_id = $1
               AND membership.membership_status = 'active'
            LEFT JOIN shop_branches AS branch
                ON branch.shop_id = shop.shop_id
            GROUP BY
                shop.shop_id,
                shop.name,
                shop.description,
                shop.status,
                membership.member_role,
                shop.created_at
            ORDER BY shop.created_at DESC, shop.shop_id
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("shop.list_for_user"))
        .map(|rows| rows.into_iter().map(Into::into).collect())
    }
}

#[derive(sqlx::FromRow)]
struct ShopSummaryRow {
    shop_id: Uuid,
    name: String,
    description: Option<String>,
    status: String,
    membership_role: String,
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
            membership_role: row.membership_role,
            branch_count: row.branch_count,
            created_at: row.created_at,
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
