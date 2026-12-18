use std::collections::BTreeMap;

use async_trait::async_trait;
use uuid::Uuid;

use super::repo_error::RepoError;

pub type LocalizedSpecialtyName = BTreeMap<String, String>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarberSpecialtyRecord {
    pub specialty_key: String,
    pub display_name: LocalizedSpecialtyName,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedBarberProfileRecord {
    pub barber_id: Uuid,
    pub display_name: String,
    pub specialties: Vec<String>,
    pub is_listed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreateOwnedBarberProfileResult {
    Created(OwnedBarberProfileRecord),
    AlreadyOwned,
    InvalidSpecialties(Vec<String>),
}

/// Application port for the owned barber-profile lifecycle and its reference catalogue.
#[async_trait]
pub trait BarberProfileRepository: Send + Sync {
    async fn list_active_specialties(&self) -> Result<Vec<BarberSpecialtyRecord>, RepoError>;

    async fn get_owned_profile(
        &self,
        user_id: Uuid,
    ) -> Result<Option<OwnedBarberProfileRecord>, RepoError>;

    /// Creates a listed profile only when all requested specialty keys are active.
    /// Existing ownership is reported as a business outcome, not a database error.
    async fn create_owned_profile(
        &self,
        user_id: Uuid,
        display_name: &str,
        specialty_keys: &[String],
    ) -> Result<CreateOwnedBarberProfileResult, RepoError>;
}
