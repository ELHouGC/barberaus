use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use crate::application::ports::{
    repo_error::RepoError,
    shop_repository::{
        PendingShopInvitationRecord, PendingShopJoinRequestRecord, ShopRepository,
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

    async fn list_pending_join_requests(
        &self,
        shop_id: Uuid,
        owner_user_id: Uuid,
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
              AND shop.owner_user_id = $2
            ORDER BY membership.created_at, membership.membership_id
            "#,
        )
        .bind(shop_id)
        .bind(owner_user_id)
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
struct ShopSummaryRow {}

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
