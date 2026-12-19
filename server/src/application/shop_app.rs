use std::sync::Arc;
use uuid::Uuid;

use crate::{
    application::{
        error::{AccessError, AppError},
        ports::{
            barber_profile_repository::BarberProfileRepository,
            shop_repository::{ShopRepository, ShopSummaryRecord},
        },
    },
    cqrs::ShopCqrsFramework,
    domain::shop::aggregate::{NewShopBranch, ShopCommand},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedShopRecord {
    pub shop_id: Uuid,
    pub branch_id: Uuid,
    pub location_id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedBranchRecord {
    pub branch_id: Uuid,
    pub location_id: Uuid,
    pub display_name: String,
}

pub struct ShopApp {
    cqrs: Arc<ShopCqrsFramework>,
    repository: Arc<dyn ShopRepository>,
    barber_profiles: Arc<dyn BarberProfileRepository>,
}

impl ShopApp {
    pub fn new(
        cqrs: Arc<ShopCqrsFramework>,
        repository: Arc<dyn ShopRepository>,
        barber_profiles: Arc<dyn BarberProfileRepository>,
    ) -> Self {
        Self {
            cqrs,
            repository,
            barber_profiles,
        }
    }

    /// Creates a private draft shop and its first confirmed physical branch.
    /// The authenticated account is the only owner identity accepted here.
    pub async fn create_shop(
        &self,
        owner_user_id: Uuid,
        name: String,
        description: Option<String>,
        first_branch: NewShopBranch,
    ) -> Result<CreatedShopRecord, AppError> {
        if self
            .barber_profiles
            .get_owned_profile(owner_user_id)
            .await?
            .is_none()
        {
            return Err(AppError::Access(AccessError::Forbidden));
        }

        let shop_id = Uuid::new_v4();
        let branch_id = first_branch.branch_id;
        let location_id = first_branch.location_id;
        let normalized_name = name.trim().to_string();

        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::CreateShop {
                    shop_id,
                    owner_user_id,
                    owner_membership_id: Uuid::new_v4(),
                    name: normalized_name.clone(),
                    description,
                    first_branch,
                },
            )
            .await?;

        // Query dispatch is synchronous after the event commit but infallible
        // at the CQRS framework boundary. Confirm the operational projection
        // is visible before reporting the create as complete.
        let projected = self.repository.list_for_user(owner_user_id).await?;
        if !projected.iter().any(|shop| shop.shop_id == shop_id) {
            return Err(AppError::unavailable(
                "shop_projection",
                std::io::Error::other("Shop was created but its read projection is not available"),
            ));
        }

        Ok(CreatedShopRecord {
            shop_id,
            branch_id,
            location_id,
            name: normalized_name,
        })
    }

    pub async fn add_branch(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
        display_name: String,
        address: Option<String>,
        latitude: f64,
        longitude: f64,
        location_confirmed: bool,
    ) -> Result<CreatedBranchRecord, AppError> {
        let branch_id = Uuid::new_v4();
        let location_id = Uuid::new_v4();

        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::AddBranch {
                    actor_user_id,
                    branch: NewShopBranch {
                        branch_id,
                        location_id,
                        display_name: display_name.trim().to_string(),
                        address,
                        latitude,
                        longitude,
                        location_confirmed,
                    },
                },
            )
            .await?;

        Ok(CreatedBranchRecord {
            branch_id,
            location_id,
            display_name: display_name.trim().to_string(),
        })
    }

    pub async fn deactivate_branch(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
        branch_id: Uuid,
    ) -> Result<(), AppError> {
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DeactivateBranch {
                    actor_user_id,
                    branch_id,
                },
            )
            .await?;
        Ok(())
    }

    pub async fn reactivate_branch(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
        branch_id: Uuid,
    ) -> Result<(), AppError> {
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::ReactivateBranch {
                    actor_user_id,
                    branch_id,
                },
            )
            .await?;
        Ok(())
    }

    pub async fn list_for_user(&self, user_id: Uuid) -> Result<Vec<ShopSummaryRecord>, AppError> {
        self.repository
            .list_for_user(user_id)
            .await
            .map_err(Into::into)
    }
}
