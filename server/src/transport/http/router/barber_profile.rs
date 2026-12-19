use axum::{
    Router, middleware,
    routing::{get, post},
};

use crate::{
    state::AppState,
    transport::{
        http::handlers::barber_profile::{
            create_my_barber_profile, get_my_barber_profile, list_barber_specialties,
        },
        middlewares::auth::require_auth,
    },
};

pub fn create_router(app_state: AppState) -> Router {
    let public_routes = Router::new().route(
        "/api/v1/catalog/barber-specialties",
        get(list_barber_specialties),
    );

    let protected_routes = Router::new()
        .route(
            "/api/v1/me/barber-profile",
            get(get_my_barber_profile).post(create_my_barber_profile),
        )
        .route_layer(middleware::from_fn_with_state(
            app_state.clone(),
            require_auth,
        ));

    Router::new()
        .merge(public_routes)
        .merge(protected_routes)
        .with_state(app_state)
}
