use cqrs_es::persist::PersistedEventStore;
use cqrs_es::{AggregateError, CqrsFramework, EventEnvelope, EventStore, persist::GenericQuery};
use postgres_es::{PostgresEventRepository, PostgresViewRepository};
use sqlx::PgPool;
use std::sync::Arc;

use crate::domain::shop::aggregate::{ShopAggregate, ShopCommand};
use crate::domain::views::account_view::AccountView;
use crate::domain::{
    barber_profile::aggregate::{BarberProfileAggregate, BarberProfileCommand},
    errors::{BarberDomainError, ShopDomainError},
    user::{
        account_aggregate::UserAccountAggregate, client_profile_aggregate::ClientProfileAggregate,
    },
};
use crate::infrastructure::persistence::{
    pg_barber_profile_projection::PgBarberProfileProjectionQuery,
    pg_shop_projection::PgShopProjectionQuery,
};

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

pub type BarberProfileEventStore =
    PersistedEventStore<PostgresEventRepository, BarberProfileAggregate>;
pub type BarberProfileCqrsFramework =
    CqrsFramework<BarberProfileAggregate, BarberProfileEventStore>;

#[derive(Debug, thiserror::Error)]
pub enum BarberProfileProjectionRecoveryError {
    #[error("barber profile event store could not load the event stream: {0}")]
    EventStore(#[source] AggregateError<BarberDomainError>),
    #[error("barber profile projection could not be replayed or verified: {0}")]
    Projection(#[from] sqlx::Error),
}

/// Barber profile commands use a dedicated stream per barber_id. The audit
/// projection is replayable from the persisted source events.
pub struct BarberProfileCqrs {
    framework: BarberProfileCqrsFramework,
    replay_store: BarberProfileEventStore,
    projection: Arc<PgBarberProfileProjectionQuery>,
}

impl BarberProfileCqrs {
    pub async fn execute(
        &self,
        aggregate_id: &str,
        command: BarberProfileCommand,
    ) -> Result<(), AggregateError<BarberDomainError>> {
        self.framework.execute(aggregate_id, command).await
    }

    pub async fn load_events(
        &self,
        aggregate_id: &str,
    ) -> Result<Vec<EventEnvelope<BarberProfileAggregate>>, AggregateError<BarberDomainError>> {
        self.replay_store.load_events(aggregate_id).await
    }

    pub async fn ensure_projection(
        &self,
        aggregate_id: &str,
    ) -> Result<usize, BarberProfileProjectionRecoveryError> {
        let barber_id = uuid::Uuid::parse_str(aggregate_id).map_err(|error| {
            sqlx::Error::Protocol(format!(
                "invalid BarberProfile aggregate ID for projection replay: {error}"
            ))
        })?;

        for attempt in 0..3 {
            let (expected_event_count, expected_last_sequence) =
                self.projection.event_stream_position(aggregate_id).await?;

            if self
                .projection
                .is_current(barber_id, expected_event_count, expected_last_sequence)
                .await?
            {
                return usize::try_from(expected_event_count).map_err(|error| {
                    sqlx::Error::Protocol(format!(
                        "BarberProfile event count exceeds usize: {error}"
                    ))
                    .into()
                });
            }

            let events = self
                .replay_store
                .load_events(aggregate_id)
                .await
                .map_err(BarberProfileProjectionRecoveryError::EventStore)?;

            self.projection
                .project_events(aggregate_id, &events)
                .await?;

            let (latest_event_count, latest_last_sequence) =
                self.projection.event_stream_position(aggregate_id).await?;

            if self
                .projection
                .is_current(barber_id, latest_event_count, latest_last_sequence)
                .await?
            {
                return usize::try_from(latest_event_count).map_err(|error| {
                    sqlx::Error::Protocol(format!(
                        "BarberProfile event count exceeds usize: {error}"
                    ))
                    .into()
                });
            }

            if attempt == 2 {
                return Err(BarberProfileProjectionRecoveryError::Projection(
                    sqlx::Error::Protocol(format!(
                        "BarberProfile projection for {barber_id} is still behind its event stream after recovery attempts"
                    )),
                ));
            }
        }

        unreachable!("bounded BarberProfile projection recovery loop always returns")
    }
}

pub fn create_barber_profile_cqrs(pool: PgPool) -> Arc<BarberProfileCqrs> {
    let command_store =
        PersistedEventStore::new_event_store(PostgresEventRepository::new(pool.clone()));
    let replay_store =
        PersistedEventStore::new_event_store(PostgresEventRepository::new(pool.clone()));
    // The command framework owns its query. Keep the recovery handle separate:
    // Query is implemented by the concrete projection type, not by Arc<T>.
    let command_projection = PgBarberProfileProjectionQuery::new(pool.clone());
    let projection = Arc::new(PgBarberProfileProjectionQuery::new(pool));

    let framework = CqrsFramework::new(command_store, vec![Box::new(command_projection)], ());

    Arc::new(BarberProfileCqrs {
        framework,
        replay_store,
        projection,
    })
}

pub type ShopEventStore = PersistedEventStore<PostgresEventRepository, ShopAggregate>;
pub type ShopCqrsFramework = CqrsFramework<ShopAggregate, ShopEventStore>;

#[derive(Debug, thiserror::Error)]
pub enum ShopProjectionRecoveryError {
    #[error("shop event store could not load the event stream: {0}")]
    EventStore(#[source] AggregateError<ShopDomainError>),
    #[error("shop projection could not be replayed or verified: {0}")]
    Projection(#[from] sqlx::Error),
}

/// The command framework and replay reader share the same durable event table.
/// The replay reader is separate because CqrsFramework intentionally hides its
/// EventStore and Query collections.
pub struct ShopCqrs {
    framework: ShopCqrsFramework,
    replay_store: ShopEventStore,
    projection: Arc<PgShopProjectionQuery>,
}

impl ShopCqrs {
    pub async fn execute(
        &self,
        aggregate_id: &str,
        command: ShopCommand,
    ) -> Result<(), AggregateError<ShopDomainError>> {
        self.framework.execute(aggregate_id, command).await
    }

    pub async fn load_events(
        &self,
        aggregate_id: &str,
    ) -> Result<Vec<EventEnvelope<ShopAggregate>>, AggregateError<ShopDomainError>> {
        self.replay_store.load_events(aggregate_id).await
    }

    /// Replays the full event stream in sequence order and verifies that every
    /// committed event has exactly one audit projection. The normal path checks
    /// only the event/projection heads; it loads the full event history only
    /// when repair is needed.
    pub async fn replay_projection(
        &self,
        aggregate_id: &str,
    ) -> Result<usize, ShopProjectionRecoveryError> {
        let shop_id = uuid::Uuid::parse_str(aggregate_id).map_err(|error| {
            sqlx::Error::Protocol(format!(
                "invalid Shop aggregate ID for projection replay: {error}"
            ))
        })?;

        for attempt in 0..3 {
            let (expected_event_count, expected_last_sequence) =
                self.projection.event_stream_position(aggregate_id).await?;

            if self
                .projection
                .is_current(shop_id, expected_event_count, expected_last_sequence)
                .await?
            {
                return usize::try_from(expected_event_count).map_err(|error| {
                    sqlx::Error::Protocol(format!("Shop event count exceeds usize: {error}")).into()
                });
            }

            let events = self
                .replay_store
                .load_events(aggregate_id)
                .await
                .map_err(ShopProjectionRecoveryError::EventStore)?;

            self.projection
                .project_events(aggregate_id, &events)
                .await?;

            // Re-read the event-store head after replay. A concurrent command
            // may have committed another event while this stream was loading.
            let (latest_event_count, latest_last_sequence) =
                self.projection.event_stream_position(aggregate_id).await?;

            if self
                .projection
                .is_current(shop_id, latest_event_count, latest_last_sequence)
                .await?
            {
                return usize::try_from(latest_event_count).map_err(|error| {
                    sqlx::Error::Protocol(format!("Shop event count exceeds usize: {error}")).into()
                });
            }

            if attempt == 2 {
                return Err(ShopProjectionRecoveryError::Projection(
                    sqlx::Error::Protocol(format!(
                        "Shop projection for {shop_id} is still behind its event stream after recovery attempts"
                    )),
                ));
            }
        }

        unreachable!("bounded shop projection recovery loop always returns")
    }
}

/// Shops use one event stream per shop. The relational tables are projections
/// used by the operational/read and PostGIS discovery paths.
pub fn create_shop_cqrs(pool: PgPool) -> Arc<ShopCqrs> {
    let command_store =
        PersistedEventStore::new_event_store(PostgresEventRepository::new(pool.clone()));
    let replay_store =
        PersistedEventStore::new_event_store(PostgresEventRepository::new(pool.clone()));
    let framework = CqrsFramework::new(
        command_store,
        vec![Box::new(PgShopProjectionQuery::new(pool.clone()))],
        (),
    );

    Arc::new(ShopCqrs {
        framework,
        replay_store,
        projection: Arc::new(PgShopProjectionQuery::new(pool)),
    })
}
