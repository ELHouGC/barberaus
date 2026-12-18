use axum::{extract::FromRequestParts, http::request::Parts};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    application::error::AppError,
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
