use axum::{extract::FromRequestParts, http::request::Parts};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    application::error::{AccessError, AppError},
    domain::user::active_workspace::ActiveWorkspace,
    infrastructure::jwt::Claims,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthContext {
    pub claims: Claims,
}

#[allow(dead_code)]
impl AuthContext {
    pub fn new(claims: Claims) -> Self {
        Self { claims }
    }

    pub fn user_id(&self) -> Uuid {
        self.claims.sub
    }

    pub fn active_workspace(&self) -> ActiveWorkspace {
        self.claims.active_workspace
    }

    pub fn jti(&self) -> &str {
        &self.claims.jti
    }

    pub fn exp(&self) -> usize {
        self.claims.exp
    }
}

impl<S> FromRequestParts<S> for AuthContext
where
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let claims = parts.extensions.get::<Claims>().cloned().ok_or_else(|| {
            AppError::internal("AuthContext used on a route without the require_auth middleware")
        })?;

        Ok(AuthContext::new(claims))
    }
}

/// Authenticated context for endpoints that belong exclusively to the Barber
/// workspace. This is a transport-level workspace boundary; it does not grant
/// access to any particular shop. Shop membership and role authorization must
/// still be checked by the Shop application/domain layer.
#[derive(Debug, Clone)]
pub struct BarberAuthContext(AuthContext);

impl BarberAuthContext {
    pub fn user_id(&self) -> Uuid {
        self.0.user_id()
    }
}

impl<S> FromRequestParts<S> for BarberAuthContext
where
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let auth = <AuthContext as FromRequestParts<S>>::from_request_parts(parts, state).await?;

        if auth.active_workspace() != ActiveWorkspace::Barber {
            return Err(AppError::Access(AccessError::Forbidden));
        }

        Ok(Self(auth))
    }
}

#[cfg(test)]
mod barber_workspace_tests {
    use axum::{extract::FromRequestParts, http::Request};
    use uuid::Uuid;

    use super::BarberAuthContext;
    use crate::{
        application::error::{AccessError, AppError},
        domain::user::active_workspace::ActiveWorkspace,
        infrastructure::jwt::Claims,
    };

    fn parts_with_workspace(workspace: ActiveWorkspace) -> (axum::http::request::Parts, Uuid) {
        let user_id = Uuid::new_v4();
        let (mut parts, _) = Request::new(()).into_parts();
        parts.extensions.insert(Claims {
            sub: user_id,
            jti: Uuid::new_v4().to_string(),
            active_workspace: workspace,
            exp: 4_102_444_800,
        });
        (parts, user_id)
    }

    #[tokio::test]
    async fn barber_workspace_context_accepts_barber_sessions() {
        let (mut parts, user_id) = parts_with_workspace(ActiveWorkspace::Barber);

        let context =
            <BarberAuthContext as FromRequestParts<()>>::from_request_parts(&mut parts, &())
                .await
                .expect("BARBER workspace should be accepted");

        assert_eq!(context.user_id(), user_id);
    }

    #[tokio::test]
    async fn barber_workspace_context_rejects_client_sessions() {
        let (mut parts, _) = parts_with_workspace(ActiveWorkspace::Client);

        let error =
            <BarberAuthContext as FromRequestParts<()>>::from_request_parts(&mut parts, &())
                .await
                .expect_err("CLIENT workspace must not access shop endpoints");

        assert!(matches!(
            error,
            AppError::Access(AccessError::Forbidden)
        ));
    }

    #[tokio::test]
    async fn barber_workspace_context_requires_authenticated_claims() {
        let (mut parts, _) = Request::new(()).into_parts();

        let error =
            <BarberAuthContext as FromRequestParts<()>>::from_request_parts(&mut parts, &())
                .await
                .expect_err("workspace context must require auth middleware claims");

        assert!(matches!(error, AppError::Internal(_)));
    }
}
