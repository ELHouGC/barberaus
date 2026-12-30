pub mod pg_barber_profile_projection;
use crate::application::ports::repo_error::RepoError;

pub mod pg_account_deletion_repository;
pub mod pg_auth_repository;
pub mod pg_avatar_asset_cleanup_outbox;
pub mod pg_barber_discovery_repository;
pub mod pg_barber_profile_repository;
pub mod pg_email_verification_repository;
pub mod pg_geographic_area_repository;
pub mod pg_notification_repository;
pub mod pg_style_photo_catalog_repository;
pub mod pg_verification_recovery_outbox;

/// Converts a sqlx error into our repository error.
fn db_err(operation: &'static str) -> impl FnOnce(sqlx::Error) -> RepoError {
    move |err| {
        let unavailable = matches!(
            err,
            sqlx::Error::PoolTimedOut | sqlx::Error::PoolClosed | sqlx::Error::Io(_)
        );
        let source = Box::new(err);

        if unavailable {
            RepoError::Unavailable { operation, source }
        } else {
            RepoError::Unexpected { operation, source }
        }
    }
}
pub mod pg_shop_projection;
pub mod pg_shop_repository;

#[cfg(test)]
mod pg_account_deletion_repository_e2e;

#[cfg(test)]
mod barber_discovery_e2e;

#[cfg(test)]
mod pg_geographic_area_repository_e2e;

#[cfg(test)]
mod barber_profile_projection_e2e;

#[cfg(test)]
mod shop_projection_e2e;

#[cfg(test)]
mod shop_authorization_e2e;

#[cfg(test)]
mod pg_notification_repository_e2e;
