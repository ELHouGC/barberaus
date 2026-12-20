use std::{collections::BTreeSet, sync::Arc};
use uuid::Uuid;

use crate::{
    application::{
        error::{AppError, Violation},
        ports::barber_profile_repository::{
            BarberProfileRepository, BarberSpecialtyRecord, CreateOwnedBarberProfileResult,
            OwnedBarberProfileRecord,
        },
    },
    domain::errors::UserDomainError,
};

pub struct BarberProfileApp {
    repository: Arc<dyn BarberProfileRepository>,
}

impl BarberProfileApp {
    pub fn new(repository: Arc<dyn BarberProfileRepository>) -> Self {
        Self { repository }
    }

    pub async fn list_active_specialties(&self) -> Result<Vec<BarberSpecialtyRecord>, AppError> {
        self.repository
            .list_active_specialties()
            .await
            .map_err(AppError::from)
    }

    pub async fn get_owned_profile(
        &self,
        user_id: Uuid,
    ) -> Result<Option<OwnedBarberProfileRecord>, AppError> {
        self.repository
            .get_owned_profile(user_id)
            .await
            .map_err(AppError::from)
    }

    pub async fn create_profile(
        &self,
        user_id: Uuid,
        display_name: String,
        specialty_keys: Vec<String>,
    ) -> Result<OwnedBarberProfileRecord, AppError> {
        let display_name = display_name.trim().to_string();
        let mut violations = Vec::new();

        if display_name.is_empty() {
            violations.push(Violation {
                pointer: "/display_name".to_string(),
                key: "validation.required",
            });
        }

        if specialty_keys.is_empty() {
            violations.push(Violation {
                pointer: "/specialties".to_string(),
                key: "validation.required",
            });
        }

        let mut seen = BTreeSet::new();
        for (index, specialty) in specialty_keys.iter().enumerate() {
            if !seen.insert(specialty) {
                violations.push(Violation {
                    pointer: format!("/specialties/{index}"),
                    key: "validation.duplicate",
                });
            }
        }

        if !violations.is_empty() {
            return Err(AppError::Validation(violations));
        }

        match self
            .repository
            .create_owned_profile(user_id, &display_name, &specialty_keys)
            .await
            .map_err(AppError::from)?
        {
            CreateOwnedBarberProfileResult::Created(profile) => Ok(profile),
            CreateOwnedBarberProfileResult::AlreadyOwned => {
                Err(AppError::User(UserDomainError::ProfileAlreadyExists))
            }
            CreateOwnedBarberProfileResult::InvalidSpecialties(invalid) => {
                let violations = specialty_keys
                    .iter()
                    .enumerate()
                    .filter(|(_, key)| invalid.iter().any(|invalid_key| invalid_key == *key))
                    .map(|(index, _)| Violation {
                        pointer: format!("/specialties/{index}"),
                        key: "validation.unsupported_specialty",
                    })
                    .collect();
                Err(AppError::Validation(violations))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, sync::Arc};

    use async_trait::async_trait;
    use uuid::Uuid;

    use super::BarberProfileApp;
    use crate::application::{
        error::AppError,
        ports::{
            barber_profile_repository::{
                BarberProfileRepository, BarberSpecialtyRecord, CreateOwnedBarberProfileResult,
                OwnedBarberProfileRecord,
            },
            repo_error::RepoError,
        },
    };

    struct FakeBarberProfiles;

    #[async_trait]
    impl BarberProfileRepository for FakeBarberProfiles {
        async fn list_active_specialties(&self) -> Result<Vec<BarberSpecialtyRecord>, RepoError> {
            Ok(vec![BarberSpecialtyRecord {
                specialty_key: "fade".to_string(),
                display_name: BTreeMap::from([
                    ("en".to_string(), "Fade cuts".to_string()),
                    ("fr".to_string(), "Coupes dégradées".to_string()),
                ]),
            }])
        }

        async fn get_owned_profile(
            &self,
            _user_id: Uuid,
        ) -> Result<Option<OwnedBarberProfileRecord>, RepoError> {
            Ok(None)
        }

        async fn get_owner_user_id_for_barber(
            &self,
            _barber_id: Uuid,
        ) -> Result<Option<Uuid>, RepoError> {
            Ok(None)
        }

        async fn create_owned_profile(
            &self,
            _user_id: Uuid,
            display_name: &str,
            specialty_keys: &[String],
        ) -> Result<CreateOwnedBarberProfileResult, RepoError> {
            if specialty_keys.len() != 1 || specialty_keys[0] != "fade" {
                return Ok(CreateOwnedBarberProfileResult::InvalidSpecialties(
                    specialty_keys.to_vec(),
                ));
            }

            Ok(CreateOwnedBarberProfileResult::Created(
                OwnedBarberProfileRecord {
                    barber_id: Uuid::new_v4(),
                    display_name: display_name.to_string(),
                    specialties: specialty_keys.to_vec(),
                    is_listed: true,
                },
            ))
        }
    }

    fn app() -> BarberProfileApp {
        BarberProfileApp::new(Arc::new(FakeBarberProfiles))
    }

    #[tokio::test]
    async fn create_requires_a_public_display_name_and_specialty() {
        let result = app()
            .create_profile(Uuid::new_v4(), "  ".to_string(), Vec::new())
            .await;

        let Err(AppError::Validation(errors)) = result else {
            panic!("expected validation errors");
        };
        assert_eq!(errors.len(), 2);
        assert_eq!(errors[0].pointer, "/display_name");
        assert_eq!(errors[1].pointer, "/specialties");
    }

    #[tokio::test]
    async fn create_rejects_duplicate_specialty_keys() {
        let result = app()
            .create_profile(
                Uuid::new_v4(),
                "Barber".to_string(),
                vec!["fade".to_string(), "fade".to_string()],
            )
            .await;

        let Err(AppError::Validation(errors)) = result else {
            panic!("expected validation errors");
        };
        assert_eq!(errors[0].pointer, "/specialties/1");
        assert_eq!(errors[0].key, "validation.duplicate");
    }

    #[tokio::test]
    async fn create_rejects_a_key_outside_the_active_catalogue() {
        let result = app()
            .create_profile(
                Uuid::new_v4(),
                "Barber".to_string(),
                vec!["custom-specialty".to_string()],
            )
            .await;

        let Err(AppError::Validation(errors)) = result else {
            panic!("expected validation errors");
        };
        assert_eq!(errors[0].pointer, "/specialties/0");
        assert_eq!(errors[0].key, "validation.unsupported_specialty");
    }

    #[tokio::test]
    async fn create_trims_display_name_and_returns_a_published_profile() {
        let profile = app()
            .create_profile(
                Uuid::new_v4(),
                "  Barber Name  ".to_string(),
                vec!["fade".to_string()],
            )
            .await
            .unwrap();

        assert_eq!(profile.display_name, "Barber Name");
        assert_eq!(profile.specialties, ["fade"]);
        assert!(profile.is_listed);
    }
}
