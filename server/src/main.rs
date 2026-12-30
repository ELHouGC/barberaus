mod config;
mod cqrs;
mod domain;
mod infrastructure;
mod state;
mod transport;
use resend_rs::Method;
use transport::http;
mod application;

use axum::{
    Router,
    http::{HeaderValue, header},
    routing::get,
};
use deadpool_redis::{Config as RedisConfig, Runtime};
use sqlx::postgres::PgPoolOptions;
use std::{net::SocketAddr, sync::Arc, time::Duration as StdDuration};
use tokio::{sync::watch, task::JoinHandle, time::timeout};
use tower_http::cors::{AllowOrigin, CorsLayer};

use config::Config;
use infrastructure::redis::notification_subscriber::RedisNotificationSubscriber;
use state::AppState;

const WORKER_SHUTDOWN_TIMEOUT: StdDuration = StdDuration::from_secs(10);

async fn health_check() -> &'static str {
    "BarberOS Platform Identity Engine Active"
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("install SIGTERM handler");

        tokio::select! {
            result = tokio::signal::ctrl_c() => {
                if let Err(error) = result {
                    tracing::error!(?error, "Failed to listen for Ctrl-C");
                }
            }
            _ = terminate.recv() => {
                tracing::info!("Received SIGTERM");
            }
        }
    }

    #[cfg(not(unix))]
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(?error, "Failed to listen for Ctrl-C");
    }
}

async fn await_worker_shutdown(name: &'static str, worker: &mut JoinHandle<()>) {
    match timeout(WORKER_SHUTDOWN_TIMEOUT, &mut *worker).await {
        Ok(Ok(())) => {
            tracing::info!(worker = name, "Background worker shut down cleanly");
        }
        Ok(Err(error)) => {
            tracing::error!(worker = name, ?error, "Background worker task failed");
        }
        Err(_) => {
            tracing::error!(
                worker = name,
                timeout_seconds = WORKER_SHUTDOWN_TIMEOUT.as_secs(),
                "Background worker did not stop before the shutdown deadline; aborting task"
            );
            worker.abort();
            let _ = worker.await;
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dotenv_result = dotenvy::dotenv();

    tracing_subscriber::fmt::init();

    match dotenv_result {
        Ok(path) => {
            tracing::debug!(path = %path.display(), "Loaded environment file");
        }
        Err(error) if error.not_found() => {
            tracing::debug!("No .env file found; using process environment");
        }
        Err(error) => {
            return Err(error.into());
        }
    }

    let db_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let redis_url = std::env::var("REDIS_URL").expect("REDIS_URL must be set");

    let config = Config::from_env();

    let db_pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&db_url)
        .await?;

    let redis_client = deadpool_redis::redis::Client::open(redis_url.as_str())?;
    let redis_cfg = RedisConfig::from_url(redis_url);
    let redis_pool = redis_cfg.create_pool(Some(Runtime::Tokio1))?;

    let app_state = AppState::new(db_pool, redis_pool, config);
    let notification_channel = std::env::var("NOTIFICATION_REDIS_CHANNEL")
        .unwrap_or_else(|_| "barberaus:notifications".to_string());
    let notification_realtime_subscriber = RedisNotificationSubscriber::new(
        redis_client,
        notification_channel,
        Arc::clone(&app_state.notification_realtime_hub),
    );

    let (shutdown_tx, shutdown_rx) = watch::channel(false);

    let account_deletion_worker = Arc::clone(&app_state.account_deletion);
    let account_deletion_shutdown_rx = shutdown_rx.clone();
    let mut account_deletion_worker_handle = tokio::spawn(async move {
        account_deletion_worker
            .run(account_deletion_shutdown_rx)
            .await;
    });

    let recovery_worker = Arc::clone(&app_state.verification_recovery);
    let recovery_shutdown_rx = shutdown_rx.clone();
    let mut recovery_worker_handle = tokio::spawn(async move {
        recovery_worker.run(recovery_shutdown_rx).await;
    });

    let avatar_cleanup_worker = Arc::clone(&app_state.avatar_asset_cleanup);
    let avatar_shutdown_rx = shutdown_rx.clone();
    let mut avatar_cleanup_worker_handle = tokio::spawn(async move {
        avatar_cleanup_worker.run(avatar_shutdown_rx).await;
    });

    let notification_realtime_worker = Arc::clone(&app_state.notification_realtime_worker);
    let notification_worker_shutdown_rx = shutdown_rx.clone();
    let mut notification_worker_handle = tokio::spawn(async move {
        notification_realtime_worker
            .run(notification_worker_shutdown_rx)
            .await;
    });

    let subscriber_shutdown_rx = shutdown_rx.clone();
    let mut notification_subscriber_handle = tokio::spawn(async move {
        notification_realtime_subscriber
            .run(subscriber_shutdown_rx)
            .await;
    });

    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list([
            HeaderValue::from_static("http://localhost:5173"),
            HeaderValue::from_static("http://tauri.localhost"),
            HeaderValue::from_static("tauri://localhost"),
        ]))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::ACCEPT,
            header::CONTENT_TYPE,
            header::COOKIE,
            header::HeaderName::from_static("x-refresh-token"),
        ])
        .allow_credentials(true);

    let app = Router::new()
        .route("/health", get(health_check))
        .merge(http::router::auth::create_router(app_state.clone()))
        .merge(http::router::barber_profile::create_router(
            app_state.clone(),
        ))
        .merge(http::router::shop::create_router(app_state.clone()))
        .merge(http::router::client_profile::create_router(
            app_state.clone(),
        ))
        .merge(http::router::notifications::create_router(
            app_state.clone(),
        ))
        .merge(http::router::style_photos::create_router(Arc::clone(
            &app_state.style_photo_catalog,
        )))
        .layer(cors);

    let addr = SocketAddr::from(([0, 0, 0, 0], 8080));
    tracing::info!("Server running on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    let signal_tx = shutdown_tx.clone();
    let server_result = axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            tracing::info!("Application shutdown requested");
            let _ = signal_tx.send(true);
        })
        .await;

    // Also request shutdown if the HTTP server returns because of an error.
    let _ = shutdown_tx.send(true);

    await_worker_shutdown("account_deletion", &mut account_deletion_worker_handle).await;
    await_worker_shutdown("verification_recovery", &mut recovery_worker_handle).await;
    await_worker_shutdown("avatar_asset_cleanup", &mut avatar_cleanup_worker_handle).await;
    await_worker_shutdown("notification_realtime", &mut notification_worker_handle).await;
    await_worker_shutdown(
        "notification_realtime_subscriber",
        &mut notification_subscriber_handle,
    )
    .await;

    server_result?;
    Ok(())
}
