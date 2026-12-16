// Application orchestration for the client profile aggregate.
use cqrs_es::persist::ViewRepository;
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    application::{
        error::{AppError, ConflictKind, Resource},
        ports::avatar_asset_cleanup_outbox::AvatarAssetCleanupOutbox,
        services::{
            cloudinary_service::CloudinaryService, style_photo_catalog::StylePhotoCatalogService,
        },
    },
    cqrs::{ClientProfileCqrsFramework, ClientProfileViewRepository},
    domain::{
        errors::ClientDomainError,
        user::{client_profile_aggregate::ClientProfileCommand, value_objects::AvatarUpload},
    },
    transport::dto::client_profile::{
        ClientProfileResponse, SignatureResponse, StylePreferencesResponse,
    },
};

pub struct ClientProfileApp {
    cqrs: Arc<ClientProfileCqrsFramework>,
    view_repo: Arc<ClientProfileViewRepository>,
    pub cloudinary: Arc<CloudinaryService>,
    avatar_cleanup_outbox: Arc<dyn AvatarAssetCleanupOutbox>,
    style_photo_catalog: Arc<StylePhotoCatalogService>,
}

impl ClientProfileApp {
    pub fn new(
        cqrs: Arc<ClientProfileCqrsFramework>,
        cloudinary: Arc<CloudinaryService>,
        view_repo: Arc<ClientProfileViewRepository>,
        avatar_cleanup_outbox: Arc<dyn AvatarAssetCleanupOutbox>,
        style_photo_catalog: Arc<StylePhotoCatalogService>,
    ) -> Self {
        Self {
            cqrs,
            view_repo,
            cloudinary,
            avatar_cleanup_outbox,
            style_photo_catalog,
        }
    }

    pub async fn generate_avatar_signature(
        &self,
        user_id: Uuid,
    ) -> Result<SignatureResponse, AppError> {
        let folder = crate::transport::dto::avatar_url::avatar_folder(user_id);
        self.cloudinary.generate_upload_signature(&folder)
    }

    pub async fn get_profile(&self, user_id: Uuid) -> Result<ClientProfileResponse, AppError> {
        let aggregate_id = user_id.to_string();

        let view = self
            .view_repo
            .load(&aggregate_id)
            .await
            .map_err(AppError::internal)?
            .ok_or(AppError::NotFound(Resource::User))?;

        map_client_profile(view.client_profile)
    }

    pub async fn update_avatar(&self, input: AvatarUpload) -> Result<(), AppError> {
        // Never reattach an asset whose remote deletion has already been
        // scheduled or completed. The database event trigger repeats this
        // guard under the avatar-mutation advisory lock to close races.
        if self
            .avatar_cleanup_outbox
            .is_asset_scheduled_for_deletion(input.user_id, &input.avatar_url)
            .await?
        {
            return Err(AppError::Conflict(
                ConflictKind::AvatarAssetPendingDeletion,
            ));
        }

        let aggregate_id = input.user_id.to_string();

        let command = ClientProfileCommand::UpdateAvatar {
            asset_id: input.asset_id,
            avatar_url: input.avatar_url,
            crop_coordinates: input.crop_coordinates,
        };

        self.cqrs.execute(&aggregate_id, command).await?;

        Ok(())
    }

    pub async fn remove_avatar(&self, user_id: Uuid) -> Result<(), AppError> {
        let aggregate_id = user_id.to_string();
        self.cqrs
            .execute(&aggregate_id, ClientProfileCommand::RemoveAvatar)
            .await?;
        Ok(())
    }

    pub async fn append_style_preferences(
        &self,
        user_id: Uuid,
        selected_photo_ids: Vec<String>,
    ) -> Result<StylePreferencesResponse, AppError> {
        // Resolve request IDs against active catalog rows before writing a
        // domain event. The aggregate receives semantic tags, never photo IDs.
        let selected_styles = self
            .style_photo_catalog
            .resolve_style_ids(&selected_photo_ids)
            .await?;
        let aggregate_id = user_id.to_string();

        self.cqrs
            .execute(
                &aggregate_id,
                ClientProfileCommand::AppendStylePreferences { selected_styles },
            )
            .await?;

        let view = self
            .view_repo
            .load(&aggregate_id)
            .await
            .map_err(AppError::internal)?
            .ok_or(AppError::NotFound(Resource::User))?;
        let client_profile = view.client_profile.ok_or(AppError::ClientProfile(
            ClientDomainError::ProfileNotInitialized,
        ))?;

        Ok(StylePreferencesResponse {
            selected_styles: client_profile.selected_styles,
        })
    }

    pub async fn follow_barber(&self, user_id: Uuid, barber_id: Uuid) -> Result<(), AppError> {
        // 1. Load the target barber's unified user view.
        let barber_aggregate_id = barber_id.to_string();

        let barber_view = self
            .view_repo
            .load(&barber_aggregate_id)
            .await
            .map_err(AppError::internal)?
            .ok_or(AppError::NotFound(Resource::User))?;

        // 2. Verify that the barber profile exists and is initialized.
        let has_initialized_profile = barber_view
            .barber_profile
            .as_ref()
            .is_some_and(|profile| profile.is_initialized);

        if !has_initialized_profile {
            return Err(AppError::NotFound(Resource::BarberProfile));
        }

        // 3. Execute the follow command against the client's aggregate.
        let aggregate_id = user_id.to_string();
        let command = ClientProfileCommand::FollowBarber { barber_id };
        self.cqrs.execute(&aggregate_id, command).await?;

        Ok(())
    }

    pub async fn unfollow_barber(&self, user_id: Uuid, barber_id: Uuid) -> Result<(), AppError> {
        let aggregate_id = user_id.to_string();
        self.cqrs
            .execute(
                &aggregate_id,
                ClientProfileCommand::UnfollowBarber { barber_id },
            )
            .await?;
        Ok(())
    }
}

fn map_client_profile(
    client_profile: Option<crate::domain::views::unified_user_view::ClientProfileViewSection>,
) -> Result<ClientProfileResponse, AppError> {
    let profile = client_profile.ok_or(AppError::ClientProfile(
        ClientDomainError::ProfileNotInitialized,
    ))?;

    if !profile.is_initialized {
        return Err(AppError::ClientProfile(
            ClientDomainError::ProfileNotInitialized,
        ));
    }

    Ok(ClientProfileResponse::from(profile))
}

#[cfg(test)]
mod profile_read_tests {
    use super::map_client_profile;
    use crate::{
        application::error::AppError,
        domain::errors::ClientDomainError,
        domain::views::unified_user_view::ClientProfileViewSection,
    };

    #[test]
    fn missing_profile_is_reported_as_not_initialized() {
        assert!(matches!(
            map_client_profile(None),
            Err(AppError::ClientProfile(
                ClientDomainError::ProfileNotInitialized
            ))
        ));
    }

    #[test]
    fn incomplete_profile_is_reported_as_not_initialized() {
        assert!(matches!(
            map_client_profile(Some(ClientProfileViewSection::default())),
            Err(AppError::ClientProfile(
                ClientDomainError::ProfileNotInitialized
            ))
        ));
    }
}
