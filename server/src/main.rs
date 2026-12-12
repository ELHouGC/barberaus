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
use std::{net::SocketAddr, sync::Arc};
use tower_http::cors::{AllowOrigin, CorsLayer};

use config::Config;
use state::AppState;

async fn health_check() -> &'static str {
    "BarberOS Platform Identity Engine Active"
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

    let redis_cfg = RedisConfig::from_url(redis_url);
    let redis_pool = redis_cfg.create_pool(Some(Runtime::Tokio1))?;

    let app_state = AppState::new(db_pool, redis_pool, config);

    // The outbox is durable in PostgreSQL; this task only polls and processes
    // due jobs. Process restarts are safe because expired leases are reclaimed.
    let recovery_worker = Arc::clone(&app_state.verification_recovery);
    tokio::spawn(async move {
        recovery_worker.run().await;
    });

    // AvatarRemoved events enqueue cleanup jobs transactionally in PostgreSQL.
    // The worker retries provider failures and reclaims expired processing leases.
    let avatar_cleanup_worker = Arc::clone(&app_state.avatar_asset_cleanup);
    tokio::spawn(async move {
        avatar_cleanup_worker.run().await;
    });

    let cors = CorsLayer::new()
        // 1. Explicitly list frontend origins (Do NOT use Any / '*')
        .allow_origin(AllowOrigin::list([
            HeaderValue::from_static("http://localhost:5173"),
            HeaderValue::from_static("http://tauri.localhost"),
            HeaderValue::from_static("tauri://localhost"),
        ]))
        // 2. Allow necessary HTTP methods
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        // 3. Allow standard authentication headers
        .allow_headers([
            header::AUTHORIZATION,
            header::ACCEPT,
            header::CONTENT_TYPE,
            header::COOKIE,
            header::HeaderName::from_static("x-refresh-token"),
        ])
        // 4. Crucial: Allow HttpOnly cookies across origins
        .allow_credentials(true);

    let app = Router::new()
        .route("/health", get(health_check))
        .merge(http::router::auth::create_router(app_state.clone()))
        .merge(http::router::client_profile::create_router(
            app_state.clone(),
        ))
        .merge(http::router::style_photos::create_router(Arc::clone(
            &app_state.style_photo_catalog,
        )))
        .layer(cors);

    let addr = SocketAddr::from(([0, 0, 0, 0], 8080));
    tracing::info!("Server running on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
