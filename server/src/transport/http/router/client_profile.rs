use axum::{
    Router, middleware,
    routing::{get, post, put},
};

use crate::{
    state::AppState,
    transport::{
        http::handlers::barber_discovery::handle_search_barbers,
        http::handlers::client_profile::{
            handle_append_style_preferences, handle_follow_barber_command,
            handle_get_client_profile, handle_get_upload_signature, handle_remove_avatar_command,
            handle_unfollow_barber_command, handle_update_avatar_command,
        },
        http::handlers::location::{handle_reverse_location, handle_search_locations},
        middlewares::auth::require_auth,
    },
};

pub fn create_router(app_state: AppState) -> Router {
    Router::new()
        .route(
            "/api/v1/client/avatar/signature",
            get(handle_get_upload_signature),
        )
        .route(
            "/api/v1/client/avatar",
            post(handle_update_avatar_command).delete(handle_remove_avatar_command),
        )
        .route(
            "/api/v1/me/style-preferences",
            put(handle_append_style_preferences),
        )
        .route("/api/v1/me/profile", get(handle_get_client_profile))
        .route("/api/v1/me/location/reverse", post(handle_reverse_location))
        .route("/api/v1/me/location/search", post(handle_search_locations))
        .route("/api/v1/me/barbers/search", post(handle_search_barbers))
        .route(
            "/api/v1/me/barbers/{barber_id}/follow",
            post(handle_follow_barber_command).delete(handle_unfollow_barber_command),
        )
        .route_layer(middleware::from_fn_with_state(
            app_state.clone(),
            require_auth,
        ))
        .with_state(app_state)
}

#[cfg(test)]
mod tests {
    use axum::{
        Json,
        body::Body,
        extract::State,
        http::{Request, StatusCode},
    };
    use deadpool_redis::{Config as RedisConfig, Runtime};
    use sqlx::postgres::PgPoolOptions;
    use std::sync::Arc;
    use tower::ServiceExt;

    use crate::{
        application::{
            auth_app::AuthApp,
            barber_profile_app::BarberProfileApp,
            ports::{
                account_deletion_repository::AccountDeletionRepository,
                avatar_asset_cleanup_outbox::AvatarAssetCleanupOutbox,
                barber_profile_repository::BarberProfileRepository,
                notification::{
                    NotificationDeliveryChannel, NotificationDispatcher, NotificationOutbox,
                    NotificationRepository,
                },
                repo_error::RepoError,
                style_photo_catalog_repository::{
                    ResolvedPhotoTags, StyleCollection, StylePhoto, StylePhotoCatalogRepository,
                },
                verification_recovery_outbox::VerificationRecoveryOutbox,
            },
            services::{
                account_deletion::AccountDeletionService,
                avatar_asset_cleanup::AvatarAssetCleanupService,
                email_verification::{EmailSender, EmailVerificationService},
                mobile_service_area_catalog::MobileServiceAreaCatalogService,
                notification_outbox_worker::NotificationOutboxWorker,
                notification_realtime_hub::NotificationRealtimeHub,
                style_photo_catalog::StylePhotoCatalogService,
                verification_recovery::VerificationRecoveryService,
            },
        },
        config::Config,
        cqrs::{create_barber_profile_cqrs, create_cqrs_framework},
        domain::user::active_workspace::ActiveWorkspace,
        infrastructure::{
            argon2_password_hasher::Argon2PasswordHasher,
            email_sender::ConsoleEmailSender,
            jwt::Claims,
            persistence::{
                pg_account_deletion_repository::PgAccountDeletionRepository,
                pg_auth_repository::PgUserAuthRepository,
                pg_avatar_asset_cleanup_outbox::PostgresAvatarAssetCleanupOutbox,
                pg_barber_profile_repository::PgBarberProfileRepository,
                pg_email_verification_repository::PostgresEmailVerificationRepo,
                pg_geographic_area_repository::PgGeographicAreaRepository,
                pg_notification_repository::PgNotificationRepository,
                pg_verification_recovery_outbox::PostgresVerificationRecoveryOutbox,
            },
            redis::notification_publisher::RedisNotificationDispatcher,
        },
        state::AppState,
        transport::{
            dto::client_profile::UpdateStylePreferencesRequest,
            http::{
                extractors::auth_context::AuthContext,
                handlers::client_profile::handle_append_style_preferences,
                router::client_profile::create_router,
            },
        },
    };

    struct EmptyStyleCatalog;

    #[async_trait::async_trait]
    impl StylePhotoCatalogRepository for EmptyStyleCatalog {
        async fn list_active_collections(&self) -> Result<Vec<StyleCollection>, RepoError> {
            Ok(Vec::new())
        }

        async fn list_active_photos(
            &self,
            _collection_key: &str,
        ) -> Result<Option<Vec<StylePhoto>>, RepoError> {
            Ok(None)
        }

        async fn resolve_active_photo_tags(
            &self,
            _photo_ids: &[String],
        ) -> Result<Vec<ResolvedPhotoTags>, RepoError> {
            Ok(Vec::new())
        }
    }

    fn test_state() -> AppState {
        let db_pool = PgPoolOptions::new()
            .connect_lazy("postgres://postgres:postgres@localhost/barberos_test")
            .unwrap();
        let redis_pool = RedisConfig::from_url("redis://127.0.0.1")
            .create_pool(Some(Runtime::Tokio1))
            .unwrap();

        let (user_cqrs, client_cqrs, client_view_repo, user_view_repo) =
            create_cqrs_framework(db_pool.clone());
        let user_cqrs = Arc::new(user_cqrs);

        let email_sender: Arc<dyn EmailSender> = Arc::new(ConsoleEmailSender);
        let email_verification = Arc::new(EmailVerificationService::new(
            Arc::new(PostgresEmailVerificationRepo::new(db_pool.clone())),
            email_sender,
            "noreply@example.com".to_string(),
        ));

        let recovery_outbox: Arc<dyn VerificationRecoveryOutbox> =
            Arc::new(PostgresVerificationRecoveryOutbox::new(db_pool.clone()));
        let verification_recovery = Arc::new(VerificationRecoveryService::new(
            db_pool.clone(),
            recovery_outbox,
            Arc::clone(&user_cqrs),
            Arc::clone(&client_cqrs),
            user_view_repo,
            Arc::clone(&client_view_repo),
        ));

        let auth_app = AuthApp::new(
            Arc::new(PgUserAuthRepository::new(db_pool.clone())),
            Arc::new(Argon2PasswordHasher),
            user_cqrs,
            email_verification,
            Arc::clone(&verification_recovery),
        );
        let cloudinary = Arc::new(
            crate::application::services::cloudinary_service::CloudinaryService::from_credentials(
                "test-cloud".to_string(),
                "test-key".to_string(),
                "test-secret".to_string(),
            ),
        );
        let avatar_cleanup_outbox: Arc<dyn AvatarAssetCleanupOutbox> =
            Arc::new(PostgresAvatarAssetCleanupOutbox::new(db_pool.clone()));
        let style_photo_catalog =
            Arc::new(StylePhotoCatalogService::new(Arc::new(EmptyStyleCatalog)));
        let barber_discovery = Arc::new(
            crate::application::services::barber_discovery::BarberDiscoveryService::new(
                Arc::new(
                    crate::infrastructure::persistence::pg_barber_discovery_repository::PgBarberDiscoveryRepository::new(
                        db_pool.clone(),
                    ),
                ),
            ),
        );
        let barber_profile_repository: Arc<dyn BarberProfileRepository> =
            Arc::new(PgBarberProfileRepository::new(db_pool.clone()));
        let mobile_service_area_catalog = Arc::new(MobileServiceAreaCatalogService::new(
            None,
            Arc::new(PgGeographicAreaRepository::new(db_pool.clone())),
        ));
        let barber_profile_app = Arc::new(BarberProfileApp::new(
            create_barber_profile_cqrs(db_pool.clone()),
            Arc::clone(&barber_profile_repository),
            mobile_service_area_catalog,
        ));
        let client_profile_app = Arc::new(
            crate::application::client_profile_app::ClientProfileApp::new(
                client_cqrs,
                Arc::clone(&cloudinary),
                client_view_repo,
                Arc::clone(&avatar_cleanup_outbox),
                Arc::clone(&style_photo_catalog),
                Arc::clone(&barber_discovery),
            ),
        );
        let avatar_asset_cleanup = Arc::new(AvatarAssetCleanupService::new(
            db_pool.clone(),
            avatar_cleanup_outbox,
            cloudinary,
        ));
        let shop_app = Arc::new(crate::application::shop_app::ShopApp::new(
            crate::cqrs::create_shop_cqrs(db_pool.clone()),
            Arc::new(
                crate::infrastructure::persistence::pg_shop_repository::PgShopRepository::new(
                    db_pool.clone(),
                ),
            ),
            Arc::clone(&barber_profile_app),
        ));
        let account_deletion_repository: Arc<dyn AccountDeletionRepository> =
            Arc::new(PgAccountDeletionRepository::new(db_pool.clone()));
        let account_deletion = Arc::new(AccountDeletionService::new(
            account_deletion_repository,
            Arc::clone(&shop_app),
            redis_pool.clone(),
        ));

        let pg_notification_repository = Arc::new(PgNotificationRepository::new(db_pool.clone()));
        let notification_repository: Arc<dyn NotificationRepository> =
            pg_notification_repository.clone();
        let notification_outbox: Arc<dyn NotificationOutbox> = pg_notification_repository;
        let notification_app = Arc::new(
            crate::application::notification_app::NotificationApp::new(notification_repository),
        );
        let notification_dispatcher: Arc<dyn NotificationDispatcher> = Arc::new(
            RedisNotificationDispatcher::new(redis_pool.clone(), "barberaus:test:notifications"),
        );
        let notification_realtime_worker = Arc::new(NotificationOutboxWorker::new(
            NotificationDeliveryChannel::Realtime,
            notification_outbox,
            notification_dispatcher,
        ));
        let notification_realtime_hub = Arc::new(NotificationRealtimeHub::new());

        AppState {
            auth_app,
            account_deletion,
            barber_profile_app,
            shop_app,
            client_profile_app,
            notification_app,
            notification_realtime_hub,
            notification_realtime_worker,
            style_photo_catalog,
            verification_recovery,
            avatar_asset_cleanup,
            location_resolution: Arc::new(
                crate::application::services::location_resolution::LocationResolutionService::new(
                    None,
                ),
            ),
            barber_discovery,
            redis_pool,
            config: Config {
                jwt_secret: "test-secret".to_string(),
                environment: crate::config::AppEnvironment::Development,
                nominatim_base_url: None,
                trust_cloudflare_ip_country: false,
            },
        }
    }

    #[tokio::test]
    async fn notification_inbox_route_rejects_unauthenticated_requests() {
        let response = crate::transport::http::router::notifications::create_router(test_state())
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/v1/me/notifications")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers()["content-type"],
            "application/problem+json"
        );
    }

    #[tokio::test]
    async fn profile_route_rejects_unauthenticated_requests() {
        let response = create_router(test_state())
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/v1/me/profile")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers()["content-type"],
            "application/problem+json"
        );
    }

    #[tokio::test]
    async fn avatar_removal_route_rejects_unauthenticated_requests() {
        let response = create_router(test_state())
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/api/v1/client/avatar")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers()["content-type"],
            "application/problem+json"
        );
    }

    #[tokio::test]
    async fn style_preferences_route_rejects_unauthenticated_requests() {
        let response = create_router(test_state())
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/me/style-preferences")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{ "selected_style_photo_ids": [] }"#))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers()["content-type"],
            "application/problem+json"
        );
    }

    #[tokio::test]
    async fn unknown_photo_id_is_rejected_before_command_execution() {
        let result = handle_append_style_preferences(
            State(test_state()),
            AuthContext::new(Claims {
                sub: uuid::Uuid::new_v4(),
                jti: "test-jti".to_string(),
                active_workspace: ActiveWorkspace::Client,
                exp: 0,
            }),
            Ok(Json(UpdateStylePreferencesRequest {
                selected_style_photo_ids: Some(vec!["unknown-photo".to_string()]),
            })),
        )
        .await;

        assert!(matches!(
            result,
            Err(crate::application::error::AppError::Validation(_))
        ));
    }

    #[tokio::test]
    async fn duplicate_photo_ids_are_rejected_before_command_execution() {
        let result = handle_append_style_preferences(
            State(test_state()),
            AuthContext::new(Claims {
                sub: uuid::Uuid::new_v4(),
                jti: "test-jti".to_string(),
                active_workspace: ActiveWorkspace::Client,
                exp: 0,
            }),
            Ok(Json(UpdateStylePreferencesRequest {
                selected_style_photo_ids: Some(vec![
                    "gents-short-crop".to_string(),
                    "gents-short-crop".to_string(),
                ]),
            })),
        )
        .await;

        assert!(matches!(
            result,
            Err(crate::application::error::AppError::Validation(_))
        ));
    }
    #[tokio::test]
    async fn reverse_location_route_rejects_unauthenticated_requests() {
        let response = create_router(test_state())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/me/location/reverse")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"latitude":36.75,"longitude":3.05}"#))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers()["content-type"],
            "application/problem+json"
        );
    }

    #[tokio::test]
    async fn location_search_route_rejects_unauthenticated_requests() {
        let response = create_router(test_state())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/me/location/search")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"query":"Algiers"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers()["content-type"],
            "application/problem+json"
        );
    }
    #[tokio::test]
    async fn barber_search_route_rejects_unauthenticated_requests() {
        let response = create_router(test_state())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/me/barbers/search")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"latitude":36.75,"longitude":3.05,"radius_km":5}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers()["content-type"],
            "application/problem+json"
        );
    }

    #[tokio::test]
    async fn follow_barber_route_rejects_unauthenticated_requests() {
        let response = create_router(test_state())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/me/barbers/00000000-0000-0000-0000-000000000001/follow")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers()["content-type"],
            "application/problem+json"
        );
    }

    #[tokio::test]
    async fn unfollow_barber_route_rejects_unauthenticated_requests() {
        let response = create_router(test_state())
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/api/v1/me/barbers/00000000-0000-0000-0000-000000000001/follow")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers()["content-type"],
            "application/problem+json"
        );
    }

    #[tokio::test]
    async fn barber_profile_creation_route_rejects_unauthenticated_requests() {
        let response = crate::transport::http::router::barber_profile::create_router(test_state())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/me/barber-profile")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"display_name":"Barber","specialties":["fade"]}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers()["content-type"],
            "application/problem+json"
        );
    }

    #[tokio::test]
    async fn mobile_service_area_list_route_rejects_unauthenticated_requests() {
        let response = crate::transport::http::router::barber_profile::create_router(test_state())
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/v1/me/barber-profile/mobile-service-areas")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers()["content-type"],
            "application/problem+json"
        );
    }

    #[tokio::test]
    async fn mobile_service_area_replace_route_rejects_unauthenticated_requests() {
        let response = crate::transport::http::router::barber_profile::create_router(test_state())
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/me/barber-profile/mobile-service-areas")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"areas":[]}"#))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers()["content-type"],
            "application/problem+json"
        );
    }
}
