use crate::{
    application::error::{AppError, AuthError},
    domain::user::active_workspace::ActiveWorkspace,
};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: Uuid,
    pub jti: String,
    #[serde(rename = "active_workspace", alias = "active_profile")]
    pub active_workspace: ActiveWorkspace,
    pub exp: usize,
}

pub fn mint_token(
    user_id: Uuid,
    active_workspace: ActiveWorkspace,
    secret: &str,
) -> Result<String, AppError> {
    let expiration = chrono::Utc::now()
        .checked_add_signed(chrono::Duration::minutes(15))
        .expect("valid timestamp")
        .timestamp() as usize;
    let jti = Uuid::new_v4().to_string();

    let claims = Claims {
        sub: user_id,
        jti,
        active_workspace,
        exp: expiration,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(e.into()))
}

pub fn decode_token(token: &str, secret: &str) -> Result<Claims, AppError> {
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map(|data| data.claims)
    .map_err(|e| match e.kind() {
        jsonwebtoken::errors::ErrorKind::ExpiredSignature => {
            AppError::Auth(AuthError::TokenExpired)
        }
        _ => AppError::Auth(AuthError::InvalidToken),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use uuid::Uuid;

    use super::{Claims, decode_token, mint_token};
    use crate::domain::user::active_workspace::ActiveWorkspace;

    #[test]
    fn minted_tokens_record_the_selected_workspace() {
        let user_id = Uuid::new_v4();
        let token = mint_token(user_id, ActiveWorkspace::Client, "test-secret").unwrap();

        let claims = decode_token(&token, "test-secret").unwrap();

        assert_eq!(claims.sub, user_id);
        assert_eq!(claims.active_workspace, ActiveWorkspace::Client);
    }

    #[test]
    fn old_active_profile_claims_remain_readable_but_new_claims_use_workspace_name() {
        let user_id = Uuid::new_v4();
        let claims: Claims = serde_json::from_value(json!({
            "sub": user_id,
            "jti": "legacy-session",
            "active_profile": "BARBER",
            "exp": 4_102_444_800_u64
        }))
        .unwrap();

        assert_eq!(claims.active_workspace, ActiveWorkspace::Barber);

        let payload = serde_json::to_value(claims).unwrap();
        assert_eq!(payload["active_workspace"], "BARBER");
        assert!(payload.get("active_profile").is_none());
    }
}
