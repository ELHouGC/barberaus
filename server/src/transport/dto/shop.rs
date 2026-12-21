use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    application::{
        error::{AppError, Violation},
        ports::shop_repository::{
            PendingShopInvitationRecord, PendingShopJoinRequestRecord,
            PendingShopManagerInvitationRecord, PendingShopOwnershipTransferRecord,
            ShopBranchAssignmentRecord, ShopManagerGrantRecord, ShopMemberRecord,
            ShopSummaryRecord,
        },
        shop_app::{
            BranchAssignmentCreatedRecord, CreatedBranchRecord, CreatedShopRecord,
            ManagerInvitationRecord, MembershipInvitationRecord, MembershipRequestRecord,
        },
    },
    domain::shop::{aggregate::NewShopBranch, events::FormerOwnerRole},
};

#[derive(Debug, Deserialize)]
pub struct ProposeOwnershipTransferRequest {
    pub proposed_owner_membership_id: Uuid,
    pub previous_owner_role: FormerOwnerRole,
}

#[derive(Debug, Serialize)]
pub struct OwnershipTransferResponse {
    pub transfer_id: Uuid,
    pub status: &'static str,
}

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

#[derive(Debug, Deserialize)]
pub struct SetShopVisibilityRequest {
    pub enabled: bool,
}

impl CreateShopBranchRequest {
    pub fn validate(&self) -> Result<(), AppError> {
        let mut violations = Vec::new();

        if self.display_name.trim().is_empty() {
            violations.push(Violation {
                pointer: "/display_name".to_string(),
                key: "validation.required",
            });
        }
        if !self.location_confirmed {
            violations.push(Violation {
                pointer: "/location_confirmed".to_string(),
                key: "validation.location_confirmation_required",
            });
        }
        if !self.latitude.is_finite() || !(-90.0..=90.0).contains(&self.latitude) {
            violations.push(Violation {
                pointer: "/latitude".to_string(),
                key: "validation.invalid_latitude",
            });
        }
        if !self.longitude.is_finite() || !(-180.0..=180.0).contains(&self.longitude) {
            violations.push(Violation {
                pointer: "/longitude".to_string(),
                key: "validation.invalid_longitude",
            });
        }

        if violations.is_empty() {
            Ok(())
        } else {
            Err(AppError::Validation(violations))
        }
    }

    pub fn into_domain(self) -> NewShopBranch {
        NewShopBranch {
            branch_id: Uuid::new_v4(),
            location_id: Uuid::new_v4(),
            display_name: self.display_name.trim().to_string(),
            address: self.address,
            latitude: self.latitude,
            longitude: self.longitude,
            location_confirmed: self.location_confirmed,
        }
    }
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
        if let Err(AppError::Validation(branch_violations)) = self.first_branch.validate() {
            violations.extend(branch_violations.into_iter().map(|mut violation| {
                violation.pointer = format!("/first_branch{}", violation.pointer);
                violation
            }));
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
            self.first_branch.into_domain(),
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
pub struct MembershipRequestResponse {
    pub shop_id: Uuid,
    pub membership_id: Uuid,
    pub status: &'static str,
}

impl From<MembershipRequestRecord> for MembershipRequestResponse {
    fn from(request: MembershipRequestRecord) -> Self {
        Self {
            shop_id: request.shop_id,
            membership_id: request.membership_id,
            status: request.status,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct InviteShopBarberRequest {
    pub barber_id: Uuid,
}

#[derive(Debug, Serialize)]
pub struct ShopInvitationResponse {
    pub shop_id: Uuid,
    pub membership_id: Uuid,
    pub barber_id: Uuid,
    pub status: &'static str,
}

impl From<MembershipInvitationRecord> for ShopInvitationResponse {
    fn from(invitation: MembershipInvitationRecord) -> Self {
        Self {
            shop_id: invitation.shop_id,
            membership_id: invitation.membership_id,
            barber_id: invitation.barber_id,
            status: invitation.status,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct InviteShopManagerRequest {
    pub barber_id: Uuid,
}

#[derive(Debug, Serialize)]
pub struct ShopManagerInvitationResponse {
    pub shop_id: Uuid,
    pub barber_id: Uuid,
    pub manager_grant_id: Uuid,
    pub status: &'static str,
}

impl From<ManagerInvitationRecord> for ShopManagerInvitationResponse {
    fn from(invitation: ManagerInvitationRecord) -> Self {
        Self {
            shop_id: invitation.shop_id,
            barber_id: invitation.barber_id,
            manager_grant_id: invitation.manager_grant_id,
            status: invitation.status,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PendingShopManagerInvitationResponse {
    pub shop_id: Uuid,
    pub shop_name: String,
    pub manager_grant_id: Uuid,
    pub invited_at: chrono::DateTime<chrono::Utc>,
}

impl From<PendingShopManagerInvitationRecord> for PendingShopManagerInvitationResponse {
    fn from(invitation: PendingShopManagerInvitationRecord) -> Self {
        Self {
            shop_id: invitation.shop_id,
            shop_name: invitation.shop_name,
            manager_grant_id: invitation.manager_grant_id,
            invited_at: invitation.invited_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ShopManagerGrantResponse {
    pub manager_grant_id: Uuid,
    pub membership_id: Uuid,
    pub user_id: Uuid,
    pub barber_id: Uuid,
    pub display_name: String,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl From<ShopManagerGrantRecord> for ShopManagerGrantResponse {
    fn from(grant: ShopManagerGrantRecord) -> Self {
        Self {
            manager_grant_id: grant.manager_grant_id,
            membership_id: grant.membership_id,
            user_id: grant.user_id,
            barber_id: grant.barber_id,
            display_name: grant.display_name,
            status: grant.status,
            created_at: grant.created_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PendingShopInvitationResponse {
    pub shop_id: Uuid,
    pub shop_name: String,
    pub membership_id: Uuid,
    pub invited_at: chrono::DateTime<chrono::Utc>,
}

impl From<PendingShopInvitationRecord> for PendingShopInvitationResponse {
    fn from(invitation: PendingShopInvitationRecord) -> Self {
        Self {
            shop_id: invitation.shop_id,
            shop_name: invitation.shop_name,
            membership_id: invitation.membership_id,
            invited_at: invitation.invited_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PendingShopJoinRequestResponse {
    pub membership_id: Uuid,
    pub barber_id: Uuid,
    pub display_name: String,
    pub submitted_at: chrono::DateTime<chrono::Utc>,
}

impl From<PendingShopJoinRequestRecord> for PendingShopJoinRequestResponse {
    fn from(request: PendingShopJoinRequestRecord) -> Self {
        Self {
            membership_id: request.membership_id,
            barber_id: request.barber_id,
            display_name: request.display_name,
            submitted_at: request.submitted_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ShopMemberResponse {
    pub membership_id: Uuid,
    pub user_id: Uuid,
    pub barber_id: Uuid,
    pub display_name: String,
    pub member_role: String,
    pub is_manager: bool,
    pub joined_at: chrono::DateTime<chrono::Utc>,
}

impl From<ShopMemberRecord> for ShopMemberResponse {
    fn from(member: ShopMemberRecord) -> Self {
        Self {
            membership_id: member.membership_id,
            user_id: member.user_id,
            barber_id: member.barber_id,
            display_name: member.display_name,
            member_role: member.member_role,
            is_manager: member.is_manager,
            joined_at: member.joined_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PendingShopOwnershipTransferResponse {
    pub shop_id: Uuid,
    pub shop_name: String,
    pub transfer_id: Uuid,
    pub previous_owner_user_id: Uuid,
    pub previous_owner_role: String,
    pub proposed_at: chrono::DateTime<chrono::Utc>,
}
impl From<PendingShopOwnershipTransferRecord> for PendingShopOwnershipTransferResponse {
    fn from(t: PendingShopOwnershipTransferRecord) -> Self {
        Self {
            shop_id: t.shop_id,
            shop_name: t.shop_name,
            transfer_id: t.transfer_id,
            previous_owner_user_id: t.previous_owner_user_id,
            previous_owner_role: t.previous_owner_role,
            proposed_at: t.proposed_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct BranchAssignmentCreatedResponse {
    pub assignment_id: Uuid,
    pub branch_id: Uuid,
    pub status: &'static str,
}

impl From<BranchAssignmentCreatedRecord> for BranchAssignmentCreatedResponse {
    fn from(assignment: BranchAssignmentCreatedRecord) -> Self {
        Self {
            assignment_id: assignment.assignment_id,
            branch_id: assignment.branch_id,
            status: assignment.status,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ShopBranchAssignmentResponse {
    pub assignment_id: Uuid,
    pub membership_id: Uuid,
    pub branch_id: Uuid,
    pub branch_display_name: String,
    pub branch_status: String,
    pub barber_id: Option<Uuid>,
    pub display_name: String,
    pub assignment_status: String,
    pub requested_at: chrono::DateTime<chrono::Utc>,
    pub decided_at: Option<chrono::DateTime<chrono::Utc>>,
    pub ended_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl From<ShopBranchAssignmentRecord> for ShopBranchAssignmentResponse {
    fn from(assignment: ShopBranchAssignmentRecord) -> Self {
        Self {
            assignment_id: assignment.assignment_id,
            membership_id: assignment.membership_id,
            branch_id: assignment.branch_id,
            branch_display_name: assignment.branch_display_name,
            branch_status: assignment.branch_status,
            barber_id: assignment.barber_id,
            display_name: assignment.display_name,
            assignment_status: assignment.assignment_status,
            requested_at: assignment.requested_at,
            decided_at: assignment.decided_at,
            ended_at: assignment.ended_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ShopSummaryResponse {
    pub shop_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub status: String,
    pub public_visibility_enabled: bool,
    pub membership_role: String,
    pub is_manager: bool,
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
            public_visibility_enabled: shop.public_visibility_enabled,
            membership_role: shop.membership_role,
            is_manager: shop.is_manager,
            branch_count: shop.branch_count,
            created_at: shop.created_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct BranchCreatedResponse {
    pub shop_id: Uuid,
    pub branch_id: Uuid,
    pub location_id: Uuid,
    pub display_name: String,
}

impl From<(Uuid, CreatedBranchRecord)> for BranchCreatedResponse {
    fn from((shop_id, branch): (Uuid, CreatedBranchRecord)) -> Self {
        Self {
            shop_id,
            branch_id: branch.branch_id,
            location_id: branch.location_id,
            display_name: branch.display_name,
        }
    }
}
