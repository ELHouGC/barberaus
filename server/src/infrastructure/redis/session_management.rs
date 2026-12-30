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

fn validate_refresh_context(
    meta: &RefreshSessionMeta,
    expected_user_id: Uuid,
    expected_workspace: ActiveWorkspace,
) -> Result<(), AppError> {
    if meta.user_id != expected_user_id || meta.active_workspace != expected_workspace {
        return Err(AppError::Auth(AuthError::InvalidToken));
    }

    Ok(())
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

    const CREATE_SESSION_SCRIPT: &str = r#"
        if redis.call("EXISTS", KEYS[1]) == 1 then
            return 0
        end
        redis.call("SETEX", KEYS[2], ARGV[1], ARGV[2])
        return 1
    "#;

    let created: i64 = cmd("EVAL")
        .arg(CREATE_SESSION_SCRIPT)
        .arg(2)
        .arg(format!("account_deletion_pending:{user_id}"))
        .arg(&redis_key)
        .arg(REFRESH_TOKEN_TTL_SECONDS)
        .arg(&meta_json)
        .query_async(&mut conn)
        .await
        .map_err(redis_down)?;
    if created != 1 {
        return Err(AppError::Auth(AuthError::InvalidToken));
    }

    Ok(Session {
        access_token,
        refresh_token,
        token_type: "Bearer".to_string(),
        user_id,
        active_workspace,
    })
}

/// Resolve the owner account before rotation consumes the refresh credential.
pub async fn refresh_user_id(redis_pool: &Pool, refresh_token: &str) -> Result<Uuid, AppError> {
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

/// Atomically replace the current session with one carrying a different workspace.
/// The refresh credential must belong to the same account and current workspace as
/// the access token. The Lua script compares the stored value again before mutation,
/// preventing two concurrent switches/refreshes from consuming the same credential.
#[tracing::instrument(level = "debug", skip_all, fields(user_id = %user_id))]
pub async fn switch_workspace(
    redis_pool: &Pool,
    user_id: Uuid,
    current_workspace: ActiveWorkspace,
    target_workspace: ActiveWorkspace,
    jti: &str,
    exp: usize,
    old_refresh_token: &str,
    jwt_secret: &str,
) -> Result<Session, AppError> {
    let mut conn = redis_pool.get().await.map_err(redis_down)?;
    let old_key = format!("refresh:{old_refresh_token}");

    let old_meta_raw: Option<String> = cmd("GET")
        .arg(&old_key)
        .query_async(&mut conn)
        .await
        .map_err(redis_down)?;
    let old_meta_raw = old_meta_raw.ok_or(AppError::Auth(AuthError::InvalidToken))?;

    let old_meta: RefreshSessionMeta =
        serde_json::from_str(&old_meta_raw).map_err(AppError::internal)?;
    validate_refresh_context(&old_meta, user_id, current_workspace)?;

    let access_token = jwt::mint_token(user_id, target_workspace, jwt_secret)?;
    let refresh_token = Uuid::new_v4().to_string();
    let new_key = format!("refresh:{refresh_token}");
    let new_meta = RefreshSessionMeta {
        user_id,
        active_workspace: target_workspace,
    };
    let new_meta_json = serde_json::to_string(&new_meta).map_err(AppError::internal)?;

    let now = chrono::Utc::now().timestamp() as usize;
    let access_ttl = if exp > now { exp - now } else { 1 };
    let blacklist_key = format!("token_blacklist:{jti}");

    const SWITCH_SCRIPT: &str = r#"
        if redis.call("EXISTS", KEYS[4]) == 1 then
            return -2
        end
        local old_meta = redis.call("GET", KEYS[1])
        if old_meta ~= ARGV[1] then
            return 0
        end
        if redis.call("EXISTS", KEYS[2]) == 1 then
            return -1
        end
        redis.call("SETEX", KEYS[2], ARGV[2], ARGV[3])
        redis.call("DEL", KEYS[1])
        redis.call("SETEX", KEYS[3], ARGV[4], "1")
        return 1
    "#;

    let result: i64 = cmd("EVAL")
        .arg(SWITCH_SCRIPT)
        .arg(4)
        .arg(&old_key)
        .arg(&new_key)
        .arg(&blacklist_key)
        .arg(format!("account_deletion_pending:{user_id}"))
        .arg(&old_meta_raw)
        .arg(REFRESH_TOKEN_TTL_SECONDS)
        .arg(&new_meta_json)
        .arg(access_ttl)
        .query_async(&mut conn)
        .await
        .map_err(redis_down)?;

    match result {
        1 => Ok(Session {
            access_token,
            refresh_token,
            token_type: "Bearer".to_string(),
            user_id,
            active_workspace: target_workspace,
        }),
        0 | -2 => Err(AppError::Auth(AuthError::InvalidToken)),
        _ => Err(AppError::internal(std::io::Error::other(
            "failed to reserve a replacement refresh credential",
        ))),
    }
}

/// Install a permanent deletion marker, then remove all refresh credentials
/// belonging to the account. New sessions and workspace switches check this
/// marker atomically, so they cannot race the scan and recreate credentials.
pub async fn terminate_all_user_sessions(redis_pool: &Pool, user_id: Uuid) -> Result<(), AppError> {
    let mut conn = redis_pool.get().await.map_err(redis_down)?;
    let marker_key = format!("account_deletion_pending:{user_id}");
    let _: () = cmd("SET")
        .arg(&marker_key)
        .arg("1")
        .query_async(&mut conn)
        .await
        .map_err(redis_down)?;

    let mut cursor = 0_u64;
    loop {
        let (next_cursor, keys): (u64, Vec<String>) = cmd("SCAN")
            .arg(cursor)
            .arg("MATCH")
            .arg("refresh:*")
            .arg("COUNT")
            .arg(200)
            .query_async(&mut conn)
            .await
            .map_err(redis_down)?;

        for key in keys {
            let raw: Option<String> = cmd("GET")
                .arg(&key)
                .query_async(&mut conn)
                .await
                .map_err(redis_down)?;
            let Some(raw) = raw else { continue };

            match serde_json::from_str::<RefreshSessionMeta>(&raw) {
                Ok(meta) if meta.user_id == user_id => {
                    let _: usize = cmd("DEL")
                        .arg(&key)
                        .query_async(&mut conn)
                        .await
                        .map_err(redis_down)?;
                }
                Ok(_) => {}
                Err(_) => {
                    // Keep unparseable keys: their owner cannot be established
                    // safely. The DB deletion guard still blocks this account's JWTs.
                    tracing::warn!(
                        "Skipped an unparseable refresh entry during account session cleanup"
                    );
                }
            }
        }

        cursor = next_cursor;
        if cursor == 0 {
            break;
        }
    }

    Ok(())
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

    create_session(redis_pool, meta.user_id, meta.active_workspace, jwt_secret).await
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

    use super::{RefreshSessionMeta, validate_refresh_context};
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

    #[test]
    fn workspace_switch_rejects_a_refresh_credential_from_another_account() {
        let meta = RefreshSessionMeta {
            user_id: Uuid::new_v4(),
            active_workspace: ActiveWorkspace::Client,
        };

        assert!(validate_refresh_context(&meta, Uuid::new_v4(), ActiveWorkspace::Client).is_err());
    }

    #[test]
    fn workspace_switch_rejects_a_refresh_credential_from_another_workspace() {
        let meta = RefreshSessionMeta {
            user_id: Uuid::new_v4(),
            active_workspace: ActiveWorkspace::Barber,
        };

        assert!(validate_refresh_context(&meta, meta.user_id, ActiveWorkspace::Client).is_err());
    }

    #[test]
    fn workspace_switch_accepts_the_matching_account_and_workspace() {
        let user_id = Uuid::new_v4();
        let meta = RefreshSessionMeta {
            user_id,
            active_workspace: ActiveWorkspace::Client,
        };

        assert!(validate_refresh_context(&meta, user_id, ActiveWorkspace::Client).is_ok());
    }
}
