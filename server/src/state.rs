use deadpool_redis::Pool as RedisPool;
use sqlx::PgPool;
use std::sync::Arc;

use crate::{
    application::{
        auth_app::AuthApp,
        barber_profile_app::BarberProfileApp,
        client_profile_app::ClientProfileApp,
        notification_app::NotificationApp,
        ports::{
            account_deletion_repository::AccountDeletionRepository,
            avatar_asset_cleanup_outbox::AvatarAssetCleanupOutbox,
            barber_profile_repository::BarberProfileRepository,
            geographic_area_repository::GeographicAreaRepository,
            location_resolver::LocationResolver,
            notification::{
                NotificationDeliveryChannel, NotificationDispatcher, NotificationOutbox,
                NotificationRepository,
            },
            shop_repository::ShopRepository,
            style_photo_catalog_repository::StylePhotoCatalogRepository,
            verification_recovery_outbox::VerificationRecoveryOutbox,
        },
        services::{
            account_deletion::AccountDeletionService,
            avatar_asset_cleanup::AvatarAssetCleanupService,
            barber_discovery::BarberDiscoveryService,
            cloudinary_service::CloudinaryService,
            email_verification::{EmailSender, EmailVerificationService},
            location_resolution::LocationResolutionService,
            mobile_service_area_catalog::MobileServiceAreaCatalogService,
            notification_outbox_worker::NotificationOutboxWorker,
            notification_realtime_hub::NotificationRealtimeHub,
            style_photo_catalog::StylePhotoCatalogService,
            verification_recovery::VerificationRecoveryService,
        },
        shop_app::ShopApp,
    },
    config::{AppEnvironment, Config},
    cqrs::{create_barber_profile_cqrs, create_cqrs_framework, create_shop_cqrs},
    infrastructure::{
        argon2_password_hasher::Argon2PasswordHasher,
        email_sender::{ConsoleEmailSender, ResendEmailSender},
        nominatim::reverse_geocoder::NominatimReverseGeocoder,
        persistence::{
            pg_account_deletion_repository::PgAccountDeletionRepository,
            pg_auth_repository::PgUserAuthRepository,
            pg_avatar_asset_cleanup_outbox::PostgresAvatarAssetCleanupOutbox,
            pg_barber_discovery_repository::PgBarberDiscoveryRepository,
            pg_barber_profile_repository::PgBarberProfileRepository,
            pg_email_verification_repository::PostgresEmailVerificationRepo,
            pg_geographic_area_repository::PgGeographicAreaRepository,
            pg_notification_repository::PgNotificationRepository,
            pg_shop_repository::PgShopRepository,
            pg_style_photo_catalog_repository::PostgresStylePhotoCatalogRepository,
            pg_verification_recovery_outbox::PostgresVerificationRecoveryOutbox,
        },
        redis::notification_publisher::RedisNotificationDispatcher,
    },
};

#[derive(Clone)]
pub struct AppState {
    pub auth_app: AuthApp,
    pub account_deletion: Arc<AccountDeletionService>,
    pub barber_profile_app: Arc<BarberProfileApp>,
    pub shop_app: Arc<ShopApp>,
    pub client_profile_app: Arc<ClientProfileApp>,
    pub notification_app: Arc<NotificationApp>,
    pub notification_realtime_hub: Arc<NotificationRealtimeHub>,
    pub notification_realtime_worker: Arc<NotificationOutboxWorker>,
    pub style_photo_catalog: Arc<StylePhotoCatalogService>,
    pub verification_recovery: Arc<VerificationRecoveryService>,
    pub avatar_asset_cleanup: Arc<AvatarAssetCleanupService>,
    pub location_resolution: Arc<LocationResolutionService>,
    pub barber_discovery: Arc<BarberDiscoveryService>,
    pub redis_pool: RedisPool,
    pub config: Config,
}

impl AppState {
    pub fn new(db_pool: PgPool, redis_pool: RedisPool, config: Config) -> Self {
        let auth_repo = Arc::new(PgUserAuthRepository::new(db_pool.clone()));

        let email_sender: Arc<dyn EmailSender> = match config.environment {
            AppEnvironment::Development => Arc::new(ConsoleEmailSender),
            AppEnvironment::Production => {
                let resend_api_key = std::env::var("RESEND_API_KEY")
                    .expect("RESEND_API_KEY must be set in production");
                Arc::new(ResendEmailSender::new(&resend_api_key))
            }
        };

        let verification_repo = Arc::new(PostgresEmailVerificationRepo::new(db_pool.clone()));
        let verification_service = Arc::new(EmailVerificationService::new(
            verification_repo,
            email_sender,
            std::env::var("FROM_EMAIL").expect("FROM_EMAIL must be set"),
        ));

        let outbox_repo: Arc<dyn VerificationRecoveryOutbox> =
            Arc::new(PostgresVerificationRecoveryOutbox::new(db_pool.clone()));

        let (
            user_cqrs,
            client_profile_cqrs_framework,
            client_profile_view_repo,
            user_account_view_repo,
        ) = create_cqrs_framework(db_pool.clone());
        let user_cqrs = Arc::new(user_cqrs);

        let verification_recovery = Arc::new(VerificationRecoveryService::new(
            db_pool.clone(),
            outbox_repo,
            Arc::clone(&user_cqrs),
            Arc::clone(&client_profile_cqrs_framework),
            user_account_view_repo,
            Arc::clone(&client_profile_view_repo),
        ));

        let password_hasher = Arc::new(Argon2PasswordHasher);
        let auth_app = AuthApp::new(
            auth_repo,
            password_hasher,
            user_cqrs,
            verification_service,
            Arc::clone(&verification_recovery),
        );
        let cloudinary_service =
            Arc::new(CloudinaryService::new().expect("Failed to initialize Cloudinary service"));

        let avatar_cleanup_outbox: Arc<dyn AvatarAssetCleanupOutbox> =
            Arc::new(PostgresAvatarAssetCleanupOutbox::new(db_pool.clone()));
        let avatar_asset_cleanup = Arc::new(AvatarAssetCleanupService::new(
            db_pool.clone(),
            Arc::clone(&avatar_cleanup_outbox),
            Arc::clone(&cloudinary_service),
        ));

        let style_catalog_repository: Arc<dyn StylePhotoCatalogRepository> =
            Arc::new(PostgresStylePhotoCatalogRepository::new(db_pool.clone()));
        let style_photo_catalog = Arc::new(StylePhotoCatalogService::new(style_catalog_repository));

        let location_resolver: Option<Arc<dyn LocationResolver>> =
            config.nominatim_base_url.as_deref().map(|base_url| {
                Arc::new(
                    NominatimReverseGeocoder::new(base_url)
                        .expect("NOMINATIM_BASE_URL must be a valid HTTP(S) URL"),
                ) as Arc<dyn LocationResolver>
            });
        let location_resolution =
            Arc::new(LocationResolutionService::new(location_resolver.clone()));
        let geographic_area_repository: Arc<dyn GeographicAreaRepository> =
            Arc::new(PgGeographicAreaRepository::new(db_pool.clone()));
        let mobile_service_area_catalog = Arc::new(MobileServiceAreaCatalogService::new(
            location_resolver,
            geographic_area_repository,
        ));

        let barber_discovery_repository =
            Arc::new(PgBarberDiscoveryRepository::new(db_pool.clone()));
        let barber_discovery = Arc::new(BarberDiscoveryService::new(barber_discovery_repository));

        let barber_profile_repository: Arc<dyn BarberProfileRepository> =
            Arc::new(PgBarberProfileRepository::new(db_pool.clone()));
        let barber_profile_cqrs = create_barber_profile_cqrs(db_pool.clone());
        let barber_profile_app = Arc::new(BarberProfileApp::new(
            barber_profile_cqrs,
            Arc::clone(&barber_profile_repository),
            mobile_service_area_catalog,
        ));

        let shop_repository: Arc<dyn ShopRepository> =
            Arc::new(PgShopRepository::new(db_pool.clone()));
        let shop_app = Arc::new(ShopApp::new(
            create_shop_cqrs(db_pool.clone()),
            shop_repository,
            Arc::clone(&barber_profile_app),
        ));

        let account_deletion_repository: Arc<dyn AccountDeletionRepository> =
            Arc::new(PgAccountDeletionRepository::new(db_pool.clone()));
        let account_deletion = Arc::new(AccountDeletionService::new(
            account_deletion_repository,
            Arc::clone(&shop_app),
            redis_pool.clone(),
        ));

        let client_profile_app = Arc::new(ClientProfileApp::new(
            client_profile_cqrs_framework,
            cloudinary_service,
            client_profile_view_repo,
            avatar_cleanup_outbox,
            Arc::clone(&style_photo_catalog),
            Arc::clone(&barber_discovery),
        ));

        let pg_notification_repository = Arc::new(PgNotificationRepository::new(db_pool.clone()));
        let notification_repository: Arc<dyn NotificationRepository> =
            pg_notification_repository.clone();
        let notification_outbox: Arc<dyn NotificationOutbox> = pg_notification_repository;
        let notification_app = Arc::new(NotificationApp::new(notification_repository));
        let notification_realtime_hub = Arc::new(NotificationRealtimeHub::new());

        let redis_notification_channel = std::env::var("NOTIFICATION_REDIS_CHANNEL")
            .unwrap_or_else(|_| "barberaus:notifications".to_string());
        assert!(
            !redis_notification_channel.trim().is_empty(),
            "NOTIFICATION_REDIS_CHANNEL must not be empty"
        );
        let notification_dispatcher: Arc<dyn NotificationDispatcher> = Arc::new(
            RedisNotificationDispatcher::new(redis_pool.clone(), redis_notification_channel),
        );
        let notification_realtime_worker = Arc::new(NotificationOutboxWorker::new(
            NotificationDeliveryChannel::Realtime,
            notification_outbox,
            notification_dispatcher,
        ));

        Self {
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
            location_resolution,
            barber_discovery,
            redis_pool,
            config,
        }
    }
}
