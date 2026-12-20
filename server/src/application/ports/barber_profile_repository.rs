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

/// Read-side queries and reference-catalogue validation for the
/// BarberProfileAggregate's relational projection.
#[async_trait]
pub trait BarberProfileRepository: Send + Sync {
    async fn list_active_specialties(&self) -> Result<Vec<BarberSpecialtyRecord>, RepoError>;

    async fn get_owned_profile(
        &self,
        user_id: Uuid,
    ) -> Result<Option<OwnedBarberProfileRecord>, RepoError>;

    /// Resolves a profile ID to its required owning account.
    async fn get_owner_user_id_for_barber(
        &self,
        barber_id: Uuid,
    ) -> Result<Option<Uuid>, RepoError>;

    async fn find_inactive_or_unknown_specialties(
        &self,
        specialty_keys: &[String],
    ) -> Result<Vec<String>, RepoError>;
}
