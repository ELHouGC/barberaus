use std::{collections::BTreeSet, sync::Arc};
use uuid::Uuid;

use crate::{
    application::{
        error::{AppError, Violation},
        ports::barber_profile_repository::{
            BarberProfileRepository, BarberSpecialtyRecord, OwnedBarberProfileRecord,
        },
    },
    cqrs::BarberProfileCqrs,
    domain::{
        errors::{BarberDomainError, UserDomainError},
        barber_profile::aggregate::{BarberProfileCommand, barber_profile_id_for_user},
    },
};

pub struct BarberProfileApp {
    cqrs: Arc<BarberProfileCqrs>,
    repository: Arc<dyn BarberProfileRepository>,
}

impl BarberProfileApp {
    pub fn new(
        cqrs: Arc<BarberProfileCqrs>,
        repository: Arc<dyn BarberProfileRepository>,
    ) -> Self {
        Self { cqrs, repository }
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
        let barber_id = barber_profile_id_for_user(user_id);
        self.cqrs.ensure_projection(&barber_id.to_string())
            .await
            .map_err(AppError::from)?;
        self.repository
            .get_owned_profile(user_id)
            .await
            .map_err(AppError::from)
    }

    /// Shop workflows use the canonical profile projection to resolve an
    /// account-owned barber identity. The ShopAggregate remains authoritative
    /// for shop membership, invitations, managers, branches and assignments.
    pub async fn get_owner_user_id_for_barber(
        &self,
        barber_id: Uuid,
    ) -> Result<Option<Uuid>, AppError> {
        self.cqrs.ensure_projection(&barber_id.to_string())
            .await
            .map_err(AppError::from)?;
        self.repository
            .get_owner_user_id_for_barber(barber_id)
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
        validate_profile_input(&display_name, &specialty_keys)?;

        let barber_id = barber_profile_id_for_user(user_id);

        // Repair a previously committed event before deciding whether this
        // account already owns a profile (e.g. client lost the prior response).
        self.cqrs.ensure_projection(&barber_id.to_string())
            .await
            .map_err(AppError::from)?;

        if self
            .repository
            .get_owned_profile(user_id)
            .await
            .map_err(AppError::from)?
            .is_some()
        {
            return Err(AppError::User(UserDomainError::ProfileAlreadyExists));
        }

        let invalid = self
            .repository
            .find_inactive_or_unknown_specialties(&specialty_keys)
            .await
            .map_err(AppError::from)?;
        if !invalid.is_empty() {
            return Err(invalid_specialty_error(&specialty_keys, &invalid));
        }

        self.cqrs
            .execute(
                &barber_id.to_string(),
                BarberProfileCommand::CreateProfile {
                    barber_id,
                    owner_user_id: user_id,
                    display_name,
                    specialties: specialty_keys,
                },
            )
            .await
            .map_err(AppError::from)?;

        // Query dispatch is asynchronous and reports errors through its
        // handler. Verify/repair the relational projection before returning.
        self.cqrs.ensure_projection(&barber_id.to_string())
            .await
            .map_err(AppError::from)?;

        self.repository
            .get_owned_profile(user_id)
            .await
            .map_err(AppError::from)?
            .ok_or_else(|| {
                AppError::internal(std::io::Error::other(
                    "BarberProfileCreated was committed but its profile projection is missing",
                ))
            })
    }
}

fn validate_profile_input(
    display_name: &str,
    specialty_keys: &[String],
) -> Result<(), AppError> {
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

    if violations.is_empty() {
        Ok(())
    } else {
        Err(AppError::Validation(violations))
    }
}

fn invalid_specialty_error(
    specialty_keys: &[String],
    invalid: &[String],
) -> AppError {
    let violations = specialty_keys
        .iter()
        .enumerate()
        .filter(|(_, key)| invalid.iter().any(|invalid_key| invalid_key == *key))
        .map(|(index, _)| Violation {
            pointer: format!("/specialties/{index}"),
            key: "validation.unsupported_specialty",
        })
        .collect();
    AppError::Validation(violations)
}

#[cfg(test)]
mod tests {
    use super::validate_profile_input;
    use crate::application::error::AppError;

    #[test]
    fn create_requires_a_public_display_name_and_specialty() {
        let Err(AppError::Validation(errors)) =
            validate_profile_input("", &Vec::<String>::new())
        else {
            panic!("expected validation errors");
        };

        assert_eq!(errors.len(), 2);
        assert_eq!(errors[0].pointer, "/display_name");
        assert_eq!(errors[1].pointer, "/specialties");
    }

    #[test]
    fn create_rejects_duplicate_specialty_keys() {
        let keys = vec!["fade".to_string(), "fade".to_string()];
        let Err(AppError::Validation(errors)) = validate_profile_input("Barber", &keys) else {
            panic!("expected validation errors");
        };

        assert_eq!(errors[0].pointer, "/specialties/1");
        assert_eq!(errors[0].key, "validation.duplicate");
    }

    #[test]
    fn create_trims_display_name_before_validation() {
        assert!(validate_profile_input("Barber Name", &["fade".to_string()]).is_ok());
        assert!(validate_profile_input("", &["fade".to_string()]).is_err());
    }
}
