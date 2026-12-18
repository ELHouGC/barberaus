use deadpool_redis::{Pool, redis::cmd};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    application::error::{AppError, AuthError},
    domain::user::active_workspace::ActiveWorkspace,
    infrastructure::jwt,
    transport::dto::auth::Session,
};

const REFRESH_TOKEN_TTL_SECONDS: usize = 604_800; // 7 days

fn redis_down<E>(e: E) -> AppError
where
    E: std::error::Error + Send + Sync + 'static,
{
    AppError::unavailable("redis", e)
}

#[derive(Serialize, Deserialize)]
struct RefreshSessionMeta {
    pub user_id: Uuid,
    #[serde(rename = "active_workspace", alias = "active_profile")]
    pub active_workspace: ActiveWorkspace,
}

#[tracing::instrument(level = "debug", skip_all, fields(user_id = %user_id))]
pub async fn create_session(
    redis_pool: &Pool,
    user_id: Uuid,
    active_workspace: ActiveWorkspace,
    jwt_secret: &str,
) -> Result<Session, AppError> {
    let access_token = jwt::mint_token(user_id, active_workspace, jwt_secret)?;
    let refresh_token = Uuid::new_v4().to_string();

    let meta = RefreshSessionMeta {
        user_id,
        active_workspace,
    };
    let meta_json = serde_json::to_string(&meta).map_err(AppError::internal)?;

    let mut conn = redis_pool.get().await.map_err(redis_down)?;
    let redis_key = format!("refresh:{refresh_token}");

    let _: () = cmd("SETEX")
        .arg(&redis_key)
        .arg(REFRESH_TOKEN_TTL_SECONDS)
        .arg(&meta_json)
        .query_async(&mut conn)
        .await
        .map_err(redis_down)?;

    Ok(Session {
        access_token,
        refresh_token,
        token_type: "Bearer".to_string(),
        user_id,
        active_workspace,
    })
}

/// Resolve the owner account before rotation consumes the refresh credential.
pub async fn refresh_user_id(
    redis_pool: &Pool,
    refresh_token: &str,
) -> Result<Uuid, AppError> {
    let mut conn = redis_pool.get().await.map_err(redis_down)?;
    let key = format!("refresh:{refresh_token}");
    let session_json: Option<String> = cmd("GET")
        .arg(&key)
        .query_async(&mut conn)
        .await
        .map_err(redis_down)?;

    let raw = session_json.ok_or(AppError::Auth(AuthError::InvalidToken))?;
    let meta: RefreshSessionMeta = serde_json::from_str(&raw).map_err(AppError::internal)?;
    Ok(meta.user_id)
}

/// Rotate a refresh credential without changing its selected workspace.
#[tracing::instrument(level = "debug", skip_all)]
pub async fn rotate_session(
    redis_pool: &Pool,
    old_refresh_token: &str,
    jwt_secret: &str,
) -> Result<Session, AppError> {
    let mut conn = redis_pool.get().await.map_err(redis_down)?;
    let old_key = format!("refresh:{old_refresh_token}");

    let session_json: Option<String> = cmd("GET")
        .arg(&old_key)
        .query_async(&mut conn)
        .await
        .map_err(redis_down)?;

    let meta_raw = session_json.ok_or(AppError::Auth(AuthError::InvalidToken))?;
    let meta: RefreshSessionMeta = serde_json::from_str(&meta_raw).map_err(AppError::internal)?;

    let _: () = cmd("DEL")
        .arg(&old_key)
        .query_async(&mut conn)
        .await
        .map_err(redis_down)?;

    create_session(
        redis_pool,
        meta.user_id,
        meta.active_workspace,
        jwt_secret,
    )
    .await
}

#[tracing::instrument(level = "debug", skip_all, fields(user_id = %_user_id))]
pub async fn terminate_session(
    redis_pool: &Pool,
    _user_id: Uuid,
    jti: &str,
    exp: usize,
    refresh_token: Option<&str>,
) -> Result<(), AppError> {
    let mut conn = redis_pool.get().await.map_err(redis_down)?;

    let now = chrono::Utc::now().timestamp() as usize;
    let ttl_seconds = if exp > now { exp - now } else { 1 };
    let blacklist_key = format!("token_blacklist:{jti}");

    let _: () = cmd("SETEX")
        .arg(&blacklist_key)
        .arg(ttl_seconds)
        .arg("1")
        .query_async(&mut conn)
        .await
        .map_err(redis_down)?;

    if let Some(rt) = refresh_token {
        let refresh_key = format!("refresh:{rt}");
        let _: () = cmd("DEL")
            .arg(&refresh_key)
            .query_async(&mut conn)
            .await
            .map_err(redis_down)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use uuid::Uuid;

    use super::RefreshSessionMeta;
    use crate::domain::user::active_workspace::ActiveWorkspace;

    #[test]
    fn refresh_metadata_reads_legacy_key_and_writes_workspace_key() {
        let user_id = Uuid::new_v4();
        let meta: RefreshSessionMeta = serde_json::from_value(json!({
            "user_id": user_id,
            "active_profile": "BARBER"
        }))
        .unwrap();

        assert_eq!(meta.active_workspace, ActiveWorkspace::Barber);

        let payload = serde_json::to_value(meta).unwrap();
        assert_eq!(payload["active_workspace"], "BARBER");
        assert!(payload.get("active_profile").is_none());
    }
}
