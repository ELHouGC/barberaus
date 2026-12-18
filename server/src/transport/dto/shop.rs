use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    application::{
        error::{AppError, Violation},
        ports::shop_repository::ShopSummaryRecord,
        shop_app::CreatedShopRecord,
    },
    domain::shop::aggregate::NewShopBranch,
};

#[derive(Debug, Deserialize)]
pub struct CreateShopBranchRequest {
    pub display_name: String,
    pub address: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
    pub location_confirmed: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateShopRequest {
    pub name: String,
    pub description: Option<String>,
    pub first_branch: CreateShopBranchRequest,
}

impl CreateShopRequest {
    pub fn validate(&self) -> Result<(), AppError> {
        let mut violations = Vec::new();

        if self.name.trim().is_empty() {
            violations.push(Violation {
                pointer: "/name".to_string(),
                key: "validation.required",
            });
        }
        if self.first_branch.display_name.trim().is_empty() {
            violations.push(Violation {
                pointer: "/first_branch/display_name".to_string(),
                key: "validation.required",
            });
        }
        if !self.first_branch.location_confirmed {
            violations.push(Violation {
                pointer: "/first_branch/location_confirmed".to_string(),
                key: "validation.location_confirmation_required",
            });
        }
        if !self.first_branch.latitude.is_finite()
            || !(-90.0..=90.0).contains(&self.first_branch.latitude)
        {
            violations.push(Violation {
                pointer: "/first_branch/latitude".to_string(),
                key: "validation.invalid_latitude",
            });
        }
        if !self.first_branch.longitude.is_finite()
            || !(-180.0..=180.0).contains(&self.first_branch.longitude)
        {
            violations.push(Violation {
                pointer: "/first_branch/longitude".to_string(),
                key: "validation.invalid_longitude",
            });
        }

        if violations.is_empty() {
            Ok(())
        } else {
            Err(AppError::Validation(violations))
        }
    }

    pub fn into_first_branch(self) -> (String, Option<String>, NewShopBranch) {
        (
            self.name.trim().to_string(),
            self.description
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty()),
            NewShopBranch {
                branch_id: Uuid::new_v4(),
                location_id: Uuid::new_v4(),
                display_name: self.first_branch.display_name.trim().to_string(),
                address: self.first_branch.address,
                latitude: self.first_branch.latitude,
                longitude: self.first_branch.longitude,
                location_confirmed: self.first_branch.location_confirmed,
            },
        )
    }
}

#[derive(Debug, Serialize)]
pub struct ShopCreatedResponse {
    pub shop_id: Uuid,
    pub name: String,
    pub status: &'static str,
    pub first_branch_id: Uuid,
    pub first_location_id: Uuid,
}

impl From<CreatedShopRecord> for ShopCreatedResponse {
    fn from(shop: CreatedShopRecord) -> Self {
        Self {
            shop_id: shop.shop_id,
            name: shop.name,
            status: "draft",
            first_branch_id: shop.branch_id,
            first_location_id: shop.location_id,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ShopSummaryResponse {
    pub shop_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub status: String,
    pub membership_role: String,
    pub branch_count: i64,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl From<ShopSummaryRecord> for ShopSummaryResponse {
    fn from(shop: ShopSummaryRecord) -> Self {
        Self {
            shop_id: shop.shop_id,
            name: shop.name,
            description: shop.description,
            status: shop.status,
            membership_role: shop.membership_role,
            branch_count: shop.branch_count,
            created_at: shop.created_at,
        }
    }
}
