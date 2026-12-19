use cqrs_es::persist::PersistedEventStore;
use cqrs_es::{CqrsFramework, persist::GenericQuery};
use postgres_es::{PostgresEventRepository, PostgresViewRepository};
use sqlx::PgPool;
use std::sync::Arc;

use crate::domain::shop::aggregate::ShopAggregate;
use crate::domain::user::{
    account_aggregate::UserAccountAggregate, client_profile_aggregate::ClientProfileAggregate,
};
use crate::domain::views::account_view::AccountView;
use crate::infrastructure::persistence::pg_shop_projection::PgShopProjectionQuery;

pub type UserEventStore = PersistedEventStore<PostgresEventRepository, UserAccountAggregate>;
pub type UserCqrsFramework = CqrsFramework<UserAccountAggregate, UserEventStore>;

pub type ClientProfileEventStore =
    PersistedEventStore<PostgresEventRepository, ClientProfileAggregate>;
pub type ClientProfileCqrsFramework =
    CqrsFramework<ClientProfileAggregate, ClientProfileEventStore>;

// View repository type for read-side queries
pub type ClientProfileViewRepository = PostgresViewRepository<AccountView, ClientProfileAggregate>;
pub type UserAccountViewRepository = PostgresViewRepository<AccountView, UserAccountAggregate>;

pub fn create_cqrs_framework(
    pool: PgPool,
) -> (
    UserCqrsFramework,
    Arc<ClientProfileCqrsFramework>,
    Arc<ClientProfileViewRepository>,
    Arc<UserAccountViewRepository>,
) {
    // 1. Client Profile View Query Setup
    let client_view_repo = Arc::new(ClientProfileViewRepository::new(
        "account_views",
        pool.clone(),
    ));
    let mut client_view_query = GenericQuery::new(Arc::clone(&client_view_repo));
    client_view_query.use_error_handler(Box::new(|error| {
        tracing::error!(?error, "Client-profile projection update failed");
    }));

    let client_repo = PostgresEventRepository::new(pool.clone());
    let client_event_store = PersistedEventStore::new_event_store(client_repo);
    let client_cqrs = Arc::new(CqrsFramework::new(
        client_event_store,
        vec![Box::new(client_view_query)],
        (),
    ));

    // 2. User Account View Query & Saga Setup
    let user_account_view_repo = Arc::new(PostgresViewRepository::<
        AccountView,
        UserAccountAggregate,
    >::new("account_views", pool.clone()));
    let mut user_view_query = GenericQuery::new(Arc::clone(&user_account_view_repo));
    user_view_query.use_error_handler(Box::new(|error| {
        tracing::error!(?error, "User-account projection update failed");
    }));

    let user_repo = PostgresEventRepository::new(pool);
    let user_event_store = PersistedEventStore::new_event_store(user_repo);
    // Client-profile initialization is now owned by the durable verification
    // recovery outbox worker, not by an in-process best-effort saga.
    let user_cqrs = CqrsFramework::new(user_event_store, vec![Box::new(user_view_query)], ());

    (
        user_cqrs,
        client_cqrs,
        client_view_repo,
        user_account_view_repo,
    )
}

pub type ShopEventStore = PersistedEventStore<PostgresEventRepository, ShopAggregate>;
pub type ShopCqrsFramework = CqrsFramework<ShopAggregate, ShopEventStore>;

/// Shops use one event stream per shop. The relational tables are projections
/// used by the operational/read and PostGIS discovery paths.
pub fn create_shop_cqrs(pool: PgPool) -> Arc<ShopCqrsFramework> {
    let event_repository = PostgresEventRepository::new(pool.clone());
    let event_store = PersistedEventStore::new_event_store(event_repository);
    let projection = PgShopProjectionQuery::new(pool);

    Arc::new(CqrsFramework::new(
        event_store,
        vec![Box::new(projection)],
        (),
    ))
}
