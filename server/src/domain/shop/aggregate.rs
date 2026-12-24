use chrono::Utc;
use cqrs_es::{Aggregate, event_sink::EventSink};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::errors::ShopDomainError;

use super::events::{
    FormerOwnerRole, ShopBranchAssignmentEndKind, ShopBranchSnapshot, ShopEvent,
    ShopMembershipTerminationKind, ShopOwnershipTransferSnapshot, ShopOwnershipTransferStatus,
    ShopStatusBeforeClosure,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShopMembershipOrigin {
    OwnerCreated,
    BarberRequest,
    ShopInvitation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShopMembershipStatus {
    PendingApproval,
    PendingAcceptance,
    Active,
    Terminated,
    Rejected,
    Withdrawn,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShopMembershipRole {
    Owner,
    Barber,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopMembershipSnapshot {
    pub membership_id: Uuid,
    pub user_id: Uuid,
    pub origin: ShopMembershipOrigin,
    pub status: ShopMembershipStatus,
    pub role: ShopMembershipRole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShopManagerGrantOrigin {
    OwnerInvitation,
    OwnershipTransfer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShopManagerGrantStatus {
    PendingAcceptance,
    Active,
    Declined,
    Revoked,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopManagerGrantSnapshot {
    pub manager_grant_id: Uuid,
    pub membership_id: Uuid,
    pub origin: ShopManagerGrantOrigin,
    pub status: ShopManagerGrantStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShopBranchAssignmentStatus {
    PendingApproval,
    Active,
    Rejected,
    Withdrawn,
    Cancelled,
    Ended,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopBranchAssignmentSnapshot {
    pub assignment_id: Uuid,
    pub membership_id: Uuid,
    pub branch_id: Uuid,
    pub status: ShopBranchAssignmentStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShopStatus {
    Draft,
    Published,
    Closed,
}

impl Default for ShopStatus {
    fn default() -> Self {
        Self::Draft
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewShopBranch {
    pub branch_id: Uuid,
    pub location_id: Uuid,
    pub display_name: String,
    pub address: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
    pub location_confirmed: bool,
}

impl NewShopBranch {
    fn validate(&self) -> Result<(), ShopDomainError> {
        if self.display_name.trim().is_empty() {
            return Err(ShopDomainError::InvalidBranchName);
        }

        if !self.location_confirmed {
            return Err(ShopDomainError::LocationNotConfirmed);
        }

        if !self.latitude.is_finite()
            || !(-90.0..=90.0).contains(&self.latitude)
            || !self.longitude.is_finite()
            || !(-180.0..=180.0).contains(&self.longitude)
        {
            return Err(ShopDomainError::InvalidCoordinates);
        }

        Ok(())
    }

    fn into_snapshot(self) -> ShopBranchSnapshot {
        ShopBranchSnapshot {
            branch_id: self.branch_id,
            location_id: self.location_id,
            display_name: self.display_name.trim().to_string(),
            address: self
                .address
                .map(|address| address.trim().to_string())
                .filter(|address| !address.is_empty()),
            latitude: self.latitude,
            longitude: self.longitude,
            is_active: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ShopCommand {
    CreateShop {
        shop_id: Uuid,
        owner_user_id: Uuid,
        owner_membership_id: Uuid,
        name: String,
        description: Option<String>,
        first_branch: NewShopBranch,
    },
    AddBranch {
        actor_user_id: Uuid,
        branch: NewShopBranch,
    },
    DeactivateBranch {
        actor_user_id: Uuid,
        branch_id: Uuid,
    },
    ReactivateBranch {
        actor_user_id: Uuid,
        branch_id: Uuid,
    },
    PublishShop {
        actor_user_id: Uuid,
    },
    SetPublicVisibility {
        actor_user_id: Uuid,
        enabled: bool,
    },
    CloseShop {
        actor_user_id: Uuid,
    },
    ReopenShop {
        actor_user_id: Uuid,
    },
    RequestBranchAssignment {
        actor_user_id: Uuid,
        branch_id: Uuid,
        assignment_id: Uuid,
    },
    DecideBranchAssignment {
        actor_user_id: Uuid,
        assignment_id: Uuid,
        approved: bool,
    },
    WithdrawBranchAssignment {
        actor_user_id: Uuid,
        assignment_id: Uuid,
    },
    EndBranchAssignment {
        actor_user_id: Uuid,
        assignment_id: Uuid,
    },
    RequestToJoin {
        applicant_user_id: Uuid,
        membership_id: Uuid,
    },
    DecideJoinRequest {
        actor_user_id: Uuid,
        membership_id: Uuid,
        approved: bool,
    },
    WithdrawJoinRequest {
        actor_user_id: Uuid,
        membership_id: Uuid,
    },
    InviteBarber {
        actor_user_id: Uuid,
        invited_user_id: Uuid,
        membership_id: Uuid,
    },
    DecideShopInvitation {
        actor_user_id: Uuid,
        membership_id: Uuid,
        accepted: bool,
    },
    InviteManager {
        actor_user_id: Uuid,
        manager_user_id: Uuid,
        manager_grant_id: Uuid,
    },
    DecideManagerInvitation {
        actor_user_id: Uuid,
        manager_grant_id: Uuid,
        accepted: bool,
    },
    CancelManagerInvitation {
        actor_user_id: Uuid,
        manager_grant_id: Uuid,
    },
    RevokeManagerGrant {
        actor_user_id: Uuid,
        manager_grant_id: Uuid,
    },
    TerminateMembership {
        actor_user_id: Uuid,
        membership_id: Uuid,
    },
    LeaveShop {
        actor_user_id: Uuid,
    },
    ProposeOwnershipTransfer {
        actor_user_id: Uuid,
        transfer_id: Uuid,
        proposed_owner_membership_id: Uuid,
        previous_owner_role: FormerOwnerRole,
    },
    DecideOwnershipTransfer {
        actor_user_id: Uuid,
        transfer_id: Uuid,
        accepted: bool,
        previous_owner_manager_grant_id: Uuid,
    },
    WithdrawOwnershipTransfer {
        actor_user_id: Uuid,
        transfer_id: Uuid,
    },
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ShopAggregate {
    pub shop_id: Option<Uuid>,
    pub owner_user_id: Option<Uuid>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub status: ShopStatus,
    /// Owner-controlled visibility preference. Draft shops remain private
    /// regardless of this preference.
    pub public_visibility_enabled: bool,
    /// State restored by ReopenShop after a temporary closure.
    pub status_before_closure: Option<ShopStatusBeforeClosure>,
    pub branches: Vec<ShopBranchSnapshot>,
    pub memberships: Vec<ShopMembershipSnapshot>,
    pub manager_grants: Vec<ShopManagerGrantSnapshot>,
    pub ownership_transfers: Vec<ShopOwnershipTransferSnapshot>,
    pub branch_assignments: Vec<ShopBranchAssignmentSnapshot>,
}

impl ShopAggregate {
    fn require_owner(&self, actor_user_id: Uuid) -> Result<(), ShopDomainError> {
        if self.owner_user_id != Some(actor_user_id) {
            return Err(ShopDomainError::Forbidden);
        }

        Ok(())
    }

    fn require_owner_or_manager(&self, actor_user_id: Uuid) -> Result<(), ShopDomainError> {
        if self.owner_user_id == Some(actor_user_id) {
            return Ok(());
        }

        let is_active_manager = self.manager_grants.iter().any(|grant| {
            grant.status == ShopManagerGrantStatus::Active
                && self.memberships.iter().any(|membership| {
                    membership.membership_id == grant.membership_id
                        && membership.user_id == actor_user_id
                        && membership.status == ShopMembershipStatus::Active
                        && membership.role == ShopMembershipRole::Barber
                })
        });

        if !is_active_manager {
            return Err(ShopDomainError::Forbidden);
        }

        Ok(())
    }

    fn ensure_open_for_management(&self) -> Result<(), ShopDomainError> {
        if self.status == ShopStatus::Closed {
            return Err(ShopDomainError::ShopClosed);
        }

        Ok(())
    }

    fn validate_branch_name_unique(&self, name: &str) -> Result<(), ShopDomainError> {
        let normalized = name.trim().to_lowercase();
        if self
            .branches
            .iter()
            .any(|branch| branch.display_name.trim().to_lowercase() == normalized)
        {
            return Err(ShopDomainError::BranchNameAlreadyExists);
        }

        Ok(())
    }

    fn manager_grants_to_end(&self, membership_id: Uuid) -> (Vec<Uuid>, Vec<Uuid>) {
        let cancelled = self
            .manager_grants
            .iter()
            .filter(|grant| {
                grant.membership_id == membership_id
                    && grant.status == ShopManagerGrantStatus::PendingAcceptance
            })
            .map(|grant| grant.manager_grant_id)
            .collect();
        let revoked = self
            .manager_grants
            .iter()
            .filter(|grant| {
                grant.membership_id == membership_id
                    && grant.status == ShopManagerGrantStatus::Active
            })
            .map(|grant| grant.manager_grant_id)
            .collect();
        (cancelled, revoked)
    }

    fn ownership_transfers_to_cancel(&self, membership_id: Uuid) -> Vec<Uuid> {
        self.ownership_transfers
            .iter()
            .filter(|transfer| {
                transfer.proposed_owner_membership_id == membership_id
                    && transfer.status == ShopOwnershipTransferStatus::PendingAcceptance
            })
            .map(|transfer| transfer.transfer_id)
            .collect()
    }

    fn branch_assignments_to_end(&self, membership_id: Uuid) -> (Vec<Uuid>, Vec<Uuid>) {
        let cancelled = self
            .branch_assignments
            .iter()
            .filter(|assignment| {
                assignment.membership_id == membership_id
                    && assignment.status == ShopBranchAssignmentStatus::PendingApproval
            })
            .map(|assignment| assignment.assignment_id)
            .collect();
        let ended = self
            .branch_assignments
            .iter()
            .filter(|assignment| {
                assignment.membership_id == membership_id
                    && assignment.status == ShopBranchAssignmentStatus::Active
            })
            .map(|assignment| assignment.assignment_id)
            .collect();
        (cancelled, ended)
    }

    fn pending_branch_assignments_for_branch(&self, branch_id: Uuid) -> Vec<Uuid> {
        self.branch_assignments
            .iter()
            .filter(|assignment| {
                assignment.branch_id == branch_id
                    && assignment.status == ShopBranchAssignmentStatus::PendingApproval
            })
            .map(|assignment| assignment.assignment_id)
            .collect()
    }
}

impl Aggregate for ShopAggregate {
    type Command = ShopCommand;
    type Event = ShopEvent;
    type Error = ShopDomainError;
    type Services = ();

    const TYPE: &'static str = "Shop";

    async fn handle(
        &mut self,
        command: Self::Command,
        _services: &Self::Services,
        sink: &EventSink<Self>,
    ) -> Result<(), Self::Error> {
        match command {
            ShopCommand::CreateShop {
                shop_id,
                owner_user_id,
                owner_membership_id,
                name,
                description,
                first_branch,
            } => {
                if self.shop_id.is_some() {
                    return Err(ShopDomainError::ShopAlreadyExists);
                }

                let name = name.trim().to_string();
                if name.is_empty() {
                    return Err(ShopDomainError::InvalidShopName);
                }

                first_branch.validate()?;
                let first_branch = first_branch.into_snapshot();

                sink.write(
                    ShopEvent::ShopCreated {
                        shop_id,
                        owner_user_id,
                        owner_membership_id,
                        name,
                        description: description
                            .map(|value| value.trim().to_string())
                            .filter(|value| !value.is_empty()),
                        first_branch,
                        created_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ShopCommand::AddBranch {
                actor_user_id,
                branch,
            } => {
                let shop_id = self.shop_id.ok_or(ShopDomainError::ShopNotFound)?;
                self.require_owner(actor_user_id)?;
                self.ensure_open_for_management()?;
                branch.validate()?;
                self.validate_branch_name_unique(&branch.display_name)?;

                sink.write(
                    ShopEvent::ShopBranchAdded {
                        shop_id,
                        branch: branch.into_snapshot(),
                        actor_user_id,
                        created_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ShopCommand::DeactivateBranch {
                actor_user_id,
                branch_id,
            } => {
                self.require_owner(actor_user_id)?;
                self.ensure_open_for_management()?;

                let branch = self
                    .branches
                    .iter()
                    .find(|branch| branch.branch_id == branch_id)
                    .ok_or(ShopDomainError::BranchNotFound)?;

                // A repeated deactivation already satisfies the requested state.
                if branch.is_active {
                    let cancelled_assignment_ids =
                        self.pending_branch_assignments_for_branch(branch_id);
                    sink.write(
                        ShopEvent::ShopBranchDeactivated {
                            branch_id,
                            actor_user_id,
                            cancelled_assignment_ids,
                            changed_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                }
            }
            ShopCommand::ReactivateBranch {
                actor_user_id,
                branch_id,
            } => {
                self.require_owner(actor_user_id)?;
                self.ensure_open_for_management()?;

                let branch = self
                    .branches
                    .iter()
                    .find(|branch| branch.branch_id == branch_id)
                    .ok_or(ShopDomainError::BranchNotFound)?;

                // A repeated reactivation is also a no-op.
                if !branch.is_active {
                    sink.write(
                        ShopEvent::ShopBranchReactivated {
                            branch_id,
                            actor_user_id,
                            changed_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                }
            }
            ShopCommand::PublishShop { actor_user_id } => {
                self.shop_id.ok_or(ShopDomainError::ShopNotFound)?;
                self.require_owner(actor_user_id)?;
                match self.status {
                    ShopStatus::Draft => {
                        sink.write(
                            ShopEvent::ShopPublished {
                                actor_user_id,
                                published_at: Utc::now(),
                            },
                            self,
                        )
                        .await;
                    }
                    ShopStatus::Published => {}
                    ShopStatus::Closed => return Err(ShopDomainError::ShopClosed),
                }
            }
            ShopCommand::SetPublicVisibility {
                actor_user_id,
                enabled,
            } => {
                self.shop_id.ok_or(ShopDomainError::ShopNotFound)?;
                self.require_owner(actor_user_id)?;
                if self.public_visibility_enabled != enabled {
                    sink.write(
                        ShopEvent::ShopPublicVisibilityChanged {
                            actor_user_id,
                            enabled,
                            changed_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                }
            }
            ShopCommand::CloseShop { actor_user_id } => {
                self.shop_id.ok_or(ShopDomainError::ShopNotFound)?;
                self.require_owner(actor_user_id)?;
                let previous_status = match self.status {
                    ShopStatus::Draft => Some(ShopStatusBeforeClosure::Draft),
                    ShopStatus::Published => Some(ShopStatusBeforeClosure::Published),
                    ShopStatus::Closed => None,
                };
                if let Some(previous_status) = previous_status {
                    sink.write(
                        ShopEvent::ShopClosed {
                            actor_user_id,
                            previous_status,
                            closed_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                }
            }
            ShopCommand::ReopenShop { actor_user_id } => {
                self.shop_id.ok_or(ShopDomainError::ShopNotFound)?;
                self.require_owner(actor_user_id)?;
                if self.status != ShopStatus::Closed {
                    return Err(ShopDomainError::ShopNotClosed);
                }
                let restored_status = self
                    .status_before_closure
                    .ok_or(ShopDomainError::InvalidState)?;
                sink.write(
                    ShopEvent::ShopReopened {
                        actor_user_id,
                        restored_status,
                        reopened_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ShopCommand::RequestBranchAssignment {
                actor_user_id,
                branch_id,
                assignment_id,
            } => {
                self.shop_id.ok_or(ShopDomainError::ShopNotFound)?;
                self.ensure_open_for_management()?;

                let membership = self
                    .memberships
                    .iter()
                    .find(|membership| {
                        membership.user_id == actor_user_id
                            && membership.status == ShopMembershipStatus::Active
                    })
                    .ok_or(ShopDomainError::MembershipNotActive)?;
                let membership_id = membership.membership_id;

                let branch = self
                    .branches
                    .iter()
                    .find(|branch| branch.branch_id == branch_id)
                    .ok_or(ShopDomainError::BranchNotFound)?;
                if !branch.is_active {
                    return Err(ShopDomainError::BranchNotActive);
                }

                if self.branch_assignments.iter().any(|assignment| {
                    assignment.membership_id == membership_id
                        && assignment.branch_id == branch_id
                        && matches!(
                            assignment.status,
                            ShopBranchAssignmentStatus::PendingApproval
                                | ShopBranchAssignmentStatus::Active
                        )
                }) {
                    return Err(ShopDomainError::BranchAssignmentAlreadyCurrent);
                }
                if self
                    .branch_assignments
                    .iter()
                    .any(|assignment| assignment.assignment_id == assignment_id)
                {
                    return Err(ShopDomainError::BranchAssignmentAlreadyExists);
                }

                sink.write(
                    ShopEvent::ShopBranchAssignmentRequested {
                        assignment_id,
                        membership_id,
                        branch_id,
                        requested_by_user_id: actor_user_id,
                        requested_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ShopCommand::DecideBranchAssignment {
                actor_user_id,
                assignment_id,
                approved,
            } => {
                self.shop_id.ok_or(ShopDomainError::ShopNotFound)?;
                self.require_owner_or_manager(actor_user_id)?;

                let assignment = self
                    .branch_assignments
                    .iter()
                    .find(|assignment| assignment.assignment_id == assignment_id)
                    .ok_or(ShopDomainError::BranchAssignmentNotFound)?;
                if assignment.status != ShopBranchAssignmentStatus::PendingApproval {
                    return Err(ShopDomainError::BranchAssignmentNotPending);
                }
                let membership_id = assignment.membership_id;
                let branch_id = assignment.branch_id;
                let membership = self
                    .memberships
                    .iter()
                    .find(|membership| membership.membership_id == membership_id)
                    .ok_or(ShopDomainError::MembershipNotFound)?;
                if membership.status != ShopMembershipStatus::Active {
                    return Err(ShopDomainError::MembershipNotActive);
                }
                let member_user_id = membership.user_id;
                let branch = self
                    .branches
                    .iter()
                    .find(|branch| branch.branch_id == branch_id)
                    .ok_or(ShopDomainError::BranchNotFound)?;

                if approved {
                    self.ensure_open_for_management()?;
                    if !branch.is_active {
                        return Err(ShopDomainError::BranchNotActive);
                    }
                    sink.write(
                        ShopEvent::ShopBranchAssignmentApproved {
                            assignment_id,
                            membership_id,
                            branch_id,
                            member_user_id,
                            actor_user_id,
                            decided_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                } else {
                    sink.write(
                        ShopEvent::ShopBranchAssignmentRejected {
                            assignment_id,
                            membership_id,
                            branch_id,
                            member_user_id,
                            actor_user_id,
                            decided_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                }
            }
            ShopCommand::WithdrawBranchAssignment {
                actor_user_id,
                assignment_id,
            } => {
                let assignment = self
                    .branch_assignments
                    .iter()
                    .find(|assignment| assignment.assignment_id == assignment_id)
                    .ok_or(ShopDomainError::BranchAssignmentNotFound)?;
                if assignment.status != ShopBranchAssignmentStatus::PendingApproval {
                    return Err(ShopDomainError::BranchAssignmentNotPending);
                }
                let membership = self
                    .memberships
                    .iter()
                    .find(|membership| membership.membership_id == assignment.membership_id)
                    .ok_or(ShopDomainError::MembershipNotFound)?;
                if membership.user_id != actor_user_id {
                    return Err(ShopDomainError::Forbidden);
                }

                sink.write(
                    ShopEvent::ShopBranchAssignmentWithdrawn {
                        assignment_id,
                        membership_id: assignment.membership_id,
                        branch_id: assignment.branch_id,
                        member_user_id: actor_user_id,
                        withdrawn_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ShopCommand::EndBranchAssignment {
                actor_user_id,
                assignment_id,
            } => {
                self.shop_id.ok_or(ShopDomainError::ShopNotFound)?;
                let assignment = self
                    .branch_assignments
                    .iter()
                    .find(|assignment| assignment.assignment_id == assignment_id)
                    .ok_or(ShopDomainError::BranchAssignmentNotFound)?;
                if assignment.status != ShopBranchAssignmentStatus::Active {
                    return Err(ShopDomainError::BranchAssignmentNotActive);
                }
                let membership = self
                    .memberships
                    .iter()
                    .find(|membership| membership.membership_id == assignment.membership_id)
                    .ok_or(ShopDomainError::MembershipNotFound)?;
                let member_user_id = membership.user_id;
                let actor_is_member = actor_user_id == member_user_id;
                if !actor_is_member {
                    self.require_owner_or_manager(actor_user_id)?;
                    let actor_is_owner = self.owner_user_id == Some(actor_user_id);
                    let target_is_manager = membership.role == ShopMembershipRole::Owner
                        || self.manager_grants.iter().any(|grant| {
                            grant.membership_id == assignment.membership_id
                                && grant.status == ShopManagerGrantStatus::Active
                        });
                    if !actor_is_owner && target_is_manager {
                        return Err(ShopDomainError::Forbidden);
                    }
                }

                let kind = if actor_is_member {
                    ShopBranchAssignmentEndKind::Voluntary
                } else {
                    ShopBranchAssignmentEndKind::RemovedByShop
                };
                sink.write(
                    ShopEvent::ShopBranchAssignmentEnded {
                        assignment_id,
                        membership_id: assignment.membership_id,
                        branch_id: assignment.branch_id,
                        member_user_id,
                        actor_user_id,
                        kind,
                        ended_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ShopCommand::RequestToJoin {
                applicant_user_id,
                membership_id,
            } => {
                let _shop_id = self.shop_id.ok_or(ShopDomainError::ShopNotFound)?;
                self.ensure_open_for_management()?;

                if self.memberships.iter().any(|membership| {
                    membership.user_id == applicant_user_id
                        && membership.status == ShopMembershipStatus::Active
                }) {
                    return Err(ShopDomainError::MembershipAlreadyActive);
                }

                if self.memberships.iter().any(|membership| {
                    membership.user_id == applicant_user_id
                        && matches!(
                            membership.status,
                            ShopMembershipStatus::PendingApproval
                                | ShopMembershipStatus::PendingAcceptance
                        )
                }) {
                    return Err(ShopDomainError::MembershipAlreadyPending);
                }

                if self
                    .memberships
                    .iter()
                    .any(|membership| membership.membership_id == membership_id)
                {
                    return Err(ShopDomainError::MembershipAlreadyExists);
                }

                sink.write(
                    ShopEvent::ShopJoinRequestSubmitted {
                        membership_id,
                        applicant_user_id,
                        submitted_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ShopCommand::DecideJoinRequest {
                actor_user_id,
                membership_id,
                approved,
            } => {
                self.require_owner_or_manager(actor_user_id)?;

                let request = self
                    .memberships
                    .iter()
                    .find(|membership| membership.membership_id == membership_id)
                    .ok_or(ShopDomainError::MembershipRequestNotFound)?;

                if request.origin != ShopMembershipOrigin::BarberRequest
                    || request.status != ShopMembershipStatus::PendingApproval
                {
                    return Err(ShopDomainError::MembershipRequestNotPending);
                }
                if approved {
                    self.ensure_open_for_management()?;
                }
                let applicant_user_id = request.user_id;

                if approved {
                    sink.write(
                        ShopEvent::ShopJoinRequestApproved {
                            membership_id,
                            applicant_user_id,
                            actor_user_id,
                            decided_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                } else {
                    sink.write(
                        ShopEvent::ShopJoinRequestRejected {
                            membership_id,
                            applicant_user_id,
                            actor_user_id,
                            decided_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                }
            }
            ShopCommand::WithdrawJoinRequest {
                actor_user_id,
                membership_id,
            } => {
                let request = self
                    .memberships
                    .iter()
                    .find(|membership| membership.membership_id == membership_id)
                    .ok_or(ShopDomainError::MembershipRequestNotFound)?;
                if request.user_id != actor_user_id {
                    return Err(ShopDomainError::Forbidden);
                }
                if request.origin != ShopMembershipOrigin::BarberRequest
                    || request.status != ShopMembershipStatus::PendingApproval
                {
                    return Err(ShopDomainError::MembershipRequestNotPending);
                }
                sink.write(
                    ShopEvent::ShopJoinRequestWithdrawn {
                        membership_id,
                        applicant_user_id: actor_user_id,
                        withdrawn_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ShopCommand::InviteBarber {
                actor_user_id,
                invited_user_id,
                membership_id,
            } => {
                let _shop_id = self.shop_id.ok_or(ShopDomainError::ShopNotFound)?;
                self.require_owner(actor_user_id)?;
                self.ensure_open_for_management()?;
                if self.memberships.iter().any(|m| {
                    m.user_id == invited_user_id && m.status == ShopMembershipStatus::Active
                }) {
                    return Err(ShopDomainError::MembershipAlreadyActive);
                }
                if self.memberships.iter().any(|m| {
                    m.user_id == invited_user_id
                        && matches!(
                            m.status,
                            ShopMembershipStatus::PendingApproval
                                | ShopMembershipStatus::PendingAcceptance
                        )
                }) {
                    return Err(ShopDomainError::MembershipAlreadyPending);
                }
                if self
                    .memberships
                    .iter()
                    .any(|m| m.membership_id == membership_id)
                {
                    return Err(ShopDomainError::MembershipAlreadyExists);
                }
                sink.write(
                    ShopEvent::ShopBarberInvited {
                        membership_id,
                        invited_user_id,
                        invited_by_user_id: actor_user_id,
                        invited_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ShopCommand::DecideShopInvitation {
                actor_user_id,
                membership_id,
                accepted,
            } => {
                let _shop_id = self.shop_id.ok_or(ShopDomainError::ShopNotFound)?;
                let invitation = self
                    .memberships
                    .iter()
                    .find(|m| m.membership_id == membership_id)
                    .ok_or(ShopDomainError::MembershipInvitationNotFound)?;
                if invitation.user_id != actor_user_id {
                    return Err(ShopDomainError::Forbidden);
                }
                if invitation.origin != ShopMembershipOrigin::ShopInvitation
                    || invitation.status != ShopMembershipStatus::PendingAcceptance
                {
                    return Err(ShopDomainError::MembershipInvitationNotPending);
                }
                if accepted {
                    self.ensure_open_for_management()?;
                }
                let invited_user_id = invitation.user_id;
                if accepted {
                    sink.write(
                        ShopEvent::ShopInvitationAccepted {
                            membership_id,
                            invited_user_id,
                            accepted_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                } else {
                    sink.write(
                        ShopEvent::ShopInvitationDeclined {
                            membership_id,
                            invited_user_id,
                            declined_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                }
            }
            ShopCommand::InviteManager {
                actor_user_id,
                manager_user_id,
                manager_grant_id,
            } => {
                let _shop_id = self.shop_id.ok_or(ShopDomainError::ShopNotFound)?;
                self.require_owner(actor_user_id)?;
                self.ensure_open_for_management()?;

                let membership = self
                    .memberships
                    .iter()
                    .find(|membership| {
                        membership.user_id == manager_user_id
                            && membership.status == ShopMembershipStatus::Active
                            && membership.role == ShopMembershipRole::Barber
                    })
                    .ok_or(ShopDomainError::ManagerMembershipNotEligible)?;
                let membership_id = membership.membership_id;
                if self.manager_grants.iter().any(|grant| {
                    grant.membership_id == membership_id
                        && matches!(
                            grant.status,
                            ShopManagerGrantStatus::PendingAcceptance
                                | ShopManagerGrantStatus::Active
                        )
                }) {
                    return Err(ShopDomainError::ManagerGrantAlreadyCurrent);
                }
                if self
                    .manager_grants
                    .iter()
                    .any(|grant| grant.manager_grant_id == manager_grant_id)
                {
                    return Err(ShopDomainError::ManagerGrantAlreadyExists);
                }
                sink.write(
                    ShopEvent::ShopManagerInvited {
                        manager_grant_id,
                        membership_id,
                        manager_user_id,
                        invited_by_user_id: actor_user_id,
                        invited_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ShopCommand::DecideManagerInvitation {
                actor_user_id,
                manager_grant_id,
                accepted,
            } => {
                let _shop_id = self.shop_id.ok_or(ShopDomainError::ShopNotFound)?;
                let grant = self
                    .manager_grants
                    .iter()
                    .find(|grant| grant.manager_grant_id == manager_grant_id)
                    .ok_or(ShopDomainError::ManagerInvitationNotFound)?;
                if grant.status != ShopManagerGrantStatus::PendingAcceptance {
                    return Err(ShopDomainError::ManagerInvitationNotPending);
                }
                let membership_id = grant.membership_id;
                let membership = self
                    .memberships
                    .iter()
                    .find(|membership| membership.membership_id == membership_id)
                    .ok_or(ShopDomainError::ManagerMembershipNotEligible)?;
                let manager_user_id = membership.user_id;
                if manager_user_id != actor_user_id {
                    return Err(ShopDomainError::Forbidden);
                }
                if membership.status != ShopMembershipStatus::Active
                    || membership.role != ShopMembershipRole::Barber
                {
                    return Err(ShopDomainError::ManagerMembershipNotEligible);
                }
                if accepted {
                    self.ensure_open_for_management()?;
                    sink.write(
                        ShopEvent::ShopManagerInvitationAccepted {
                            manager_grant_id,
                            membership_id,
                            manager_user_id,
                            accepted_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                } else {
                    sink.write(
                        ShopEvent::ShopManagerInvitationDeclined {
                            manager_grant_id,
                            membership_id,
                            manager_user_id,
                            declined_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                }
            }
            ShopCommand::CancelManagerInvitation {
                actor_user_id,
                manager_grant_id,
            } => {
                self.require_owner(actor_user_id)?;
                let grant = self
                    .manager_grants
                    .iter()
                    .find(|grant| grant.manager_grant_id == manager_grant_id)
                    .ok_or(ShopDomainError::ManagerInvitationNotFound)?;
                if grant.status != ShopManagerGrantStatus::PendingAcceptance {
                    return Err(ShopDomainError::ManagerInvitationNotPending);
                }
                let membership_id = grant.membership_id;
                let manager_user_id = self
                    .memberships
                    .iter()
                    .find(|membership| membership.membership_id == membership_id)
                    .ok_or(ShopDomainError::ManagerMembershipNotEligible)?
                    .user_id;

                sink.write(
                    ShopEvent::ShopManagerInvitationCancelled {
                        manager_grant_id,
                        membership_id,
                        manager_user_id,
                        cancelled_by_user_id: actor_user_id,
                        cancelled_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ShopCommand::RevokeManagerGrant {
                actor_user_id,
                manager_grant_id,
            } => {
                self.require_owner(actor_user_id)?;
                let grant = self
                    .manager_grants
                    .iter()
                    .find(|grant| grant.manager_grant_id == manager_grant_id)
                    .ok_or(ShopDomainError::ManagerGrantNotFound)?;
                if grant.status != ShopManagerGrantStatus::Active {
                    return Err(ShopDomainError::ManagerGrantNotActive);
                }
                let membership_id = grant.membership_id;
                let manager_user_id = self
                    .memberships
                    .iter()
                    .find(|membership| membership.membership_id == membership_id)
                    .ok_or(ShopDomainError::ManagerMembershipNotEligible)?
                    .user_id;

                sink.write(
                    ShopEvent::ShopManagerGrantRevoked {
                        manager_grant_id,
                        membership_id,
                        manager_user_id,
                        revoked_by_user_id: actor_user_id,
                        revoked_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ShopCommand::TerminateMembership {
                actor_user_id,
                membership_id,
            } => {
                self.shop_id.ok_or(ShopDomainError::ShopNotFound)?;
                self.require_owner_or_manager(actor_user_id)?;

                let membership = self
                    .memberships
                    .iter()
                    .find(|membership| membership.membership_id == membership_id)
                    .ok_or(ShopDomainError::MembershipNotFound)?;
                if membership.status != ShopMembershipStatus::Active {
                    return Err(ShopDomainError::MembershipNotActive);
                }
                if membership.role == ShopMembershipRole::Owner {
                    return Err(ShopDomainError::CannotTerminateOwner);
                }

                let member_user_id = membership.user_id;
                let target_is_manager = self.manager_grants.iter().any(|grant| {
                    grant.membership_id == membership_id
                        && grant.status == ShopManagerGrantStatus::Active
                });
                let actor_is_owner = self.owner_user_id == Some(actor_user_id);
                if target_is_manager && !actor_is_owner {
                    return Err(ShopDomainError::CannotTerminateManager);
                }

                let (cancelled_manager_grant_ids, revoked_manager_grant_ids) =
                    self.manager_grants_to_end(membership_id);
                let cancelled_ownership_transfer_ids =
                    self.ownership_transfers_to_cancel(membership_id);
                let (cancelled_branch_assignment_ids, ended_branch_assignment_ids) =
                    self.branch_assignments_to_end(membership_id);
                sink.write(
                    ShopEvent::ShopMembershipTerminated {
                        membership_id,
                        member_user_id,
                        actor_user_id,
                        kind: ShopMembershipTerminationKind::RemovedByShop,
                        cancelled_manager_grant_ids,
                        revoked_manager_grant_ids,
                        cancelled_ownership_transfer_ids,
                        cancelled_branch_assignment_ids,
                        ended_branch_assignment_ids,
                        terminated_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ShopCommand::LeaveShop { actor_user_id } => {
                self.shop_id.ok_or(ShopDomainError::ShopNotFound)?;
                let membership = self
                    .memberships
                    .iter()
                    .find(|membership| {
                        membership.user_id == actor_user_id
                            && membership.status == ShopMembershipStatus::Active
                    })
                    .ok_or(ShopDomainError::MembershipNotActive)?;
                if membership.role == ShopMembershipRole::Owner {
                    return Err(ShopDomainError::OwnerMustTransferBeforeLeaving);
                }

                let membership_id = membership.membership_id;
                let (cancelled_manager_grant_ids, revoked_manager_grant_ids) =
                    self.manager_grants_to_end(membership_id);
                let cancelled_ownership_transfer_ids =
                    self.ownership_transfers_to_cancel(membership_id);
                let (cancelled_branch_assignment_ids, ended_branch_assignment_ids) =
                    self.branch_assignments_to_end(membership_id);
                sink.write(
                    ShopEvent::ShopMembershipTerminated {
                        membership_id,
                        member_user_id: actor_user_id,
                        actor_user_id,
                        kind: ShopMembershipTerminationKind::VoluntaryLeave,
                        cancelled_manager_grant_ids,
                        revoked_manager_grant_ids,
                        cancelled_ownership_transfer_ids,
                        cancelled_branch_assignment_ids,
                        ended_branch_assignment_ids,
                        terminated_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ShopCommand::ProposeOwnershipTransfer {
                actor_user_id,
                transfer_id,
                proposed_owner_membership_id,
                previous_owner_role,
            } => {
                self.require_owner(actor_user_id)?;
                self.ensure_open_for_management()?;
                if self.ownership_transfers.iter().any(|transfer| {
                    transfer.status == ShopOwnershipTransferStatus::PendingAcceptance
                }) {
                    return Err(ShopDomainError::OwnershipTransferAlreadyPending);
                }
                let current_owner = self
                    .memberships
                    .iter()
                    .find(|m| {
                        m.user_id == actor_user_id
                            && m.role == ShopMembershipRole::Owner
                            && m.status == ShopMembershipStatus::Active
                    })
                    .ok_or(ShopDomainError::MembershipNotActive)?;
                let target = self
                    .memberships
                    .iter()
                    .find(|m| m.membership_id == proposed_owner_membership_id)
                    .ok_or(ShopDomainError::MembershipNotFound)?;
                if target.status != ShopMembershipStatus::Active
                    || target.role != ShopMembershipRole::Barber
                    || target.membership_id == current_owner.membership_id
                {
                    return Err(ShopDomainError::OwnershipTransferTargetNotEligible);
                }
                if self
                    .ownership_transfers
                    .iter()
                    .any(|t| t.transfer_id == transfer_id)
                {
                    return Err(ShopDomainError::OwnershipTransferAlreadyExists);
                }
                sink.write(
                    ShopEvent::ShopOwnershipTransferProposed {
                        transfer_id,
                        from_membership_id: current_owner.membership_id,
                        proposed_owner_membership_id,
                        previous_owner_user_id: actor_user_id,
                        proposed_owner_user_id: target.user_id,
                        previous_owner_role,
                        proposed_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ShopCommand::DecideOwnershipTransfer {
                actor_user_id,
                transfer_id,
                accepted,
                previous_owner_manager_grant_id,
            } => {
                let transfer = self
                    .ownership_transfers
                    .iter()
                    .find(|t| t.transfer_id == transfer_id)
                    .ok_or(ShopDomainError::OwnershipTransferNotFound)?;
                if transfer.status != ShopOwnershipTransferStatus::PendingAcceptance {
                    return Err(ShopDomainError::OwnershipTransferNotPending);
                }
                if transfer.proposed_owner_user_id != actor_user_id {
                    return Err(ShopDomainError::Forbidden);
                }
                let target = self
                    .memberships
                    .iter()
                    .find(|m| m.membership_id == transfer.proposed_owner_membership_id)
                    .ok_or(ShopDomainError::MembershipNotFound)?;
                if target.status != ShopMembershipStatus::Active
                    || target.role != ShopMembershipRole::Barber
                {
                    return Err(ShopDomainError::OwnershipTransferTargetNotEligible);
                }
                if accepted {
                    self.ensure_open_for_management()?;
                    let previous_owner_grant_id = match transfer.previous_owner_role {
                        FormerOwnerRole::Manager => Some(previous_owner_manager_grant_id),
                        FormerOwnerRole::Barber => None,
                    };
                    sink.write(
                        ShopEvent::ShopOwnershipTransferAccepted {
                            transfer_id,
                            from_membership_id: transfer.from_membership_id,
                            proposed_owner_membership_id: transfer.proposed_owner_membership_id,
                            previous_owner_user_id: transfer.previous_owner_user_id,
                            proposed_owner_user_id: transfer.proposed_owner_user_id,
                            previous_owner_role: transfer.previous_owner_role,
                            previous_owner_manager_grant_id: previous_owner_grant_id,
                            accepted_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                } else {
                    sink.write(
                        ShopEvent::ShopOwnershipTransferRejected {
                            transfer_id,
                            proposed_owner_user_id: actor_user_id,
                            rejected_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                }
            }
            ShopCommand::WithdrawOwnershipTransfer {
                actor_user_id,
                transfer_id,
            } => {
                let transfer = self
                    .ownership_transfers
                    .iter()
                    .find(|t| t.transfer_id == transfer_id)
                    .ok_or(ShopDomainError::OwnershipTransferNotFound)?;
                if transfer.previous_owner_user_id != actor_user_id {
                    return Err(ShopDomainError::Forbidden);
                }
                if transfer.status != ShopOwnershipTransferStatus::PendingAcceptance {
                    return Err(ShopDomainError::OwnershipTransferNotPending);
                }
                sink.write(
                    ShopEvent::ShopOwnershipTransferWithdrawn {
                        transfer_id,
                        previous_owner_user_id: actor_user_id,
                        withdrawn_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
        }

        Ok(())
    }

    fn apply(&mut self, event: Self::Event) {
        match event {
            ShopEvent::ShopPublished { .. } => {
                self.status = ShopStatus::Published;
                self.status_before_closure = None;
            }
            ShopEvent::ShopPublicVisibilityChanged { enabled, .. } => {
                self.public_visibility_enabled = enabled;
            }
            ShopEvent::ShopClosed {
                previous_status, ..
            } => {
                self.status = ShopStatus::Closed;
                self.status_before_closure = Some(previous_status);
            }
            ShopEvent::ShopReopened {
                restored_status, ..
            } => {
                self.status = match restored_status {
                    ShopStatusBeforeClosure::Draft => ShopStatus::Draft,
                    ShopStatusBeforeClosure::Published => ShopStatus::Published,
                };
                self.status_before_closure = None;
            }
            ShopEvent::ShopCreated {
                shop_id,
                owner_user_id,
                owner_membership_id,
                name,
                description,
                first_branch,
                ..
            } => {
                self.shop_id = Some(shop_id);
                self.owner_user_id = Some(owner_user_id);
                self.name = Some(name);
                self.description = description;
                self.status = ShopStatus::Draft;
                self.public_visibility_enabled = true;
                self.status_before_closure = None;
                self.branches.push(first_branch);
                self.memberships.push(ShopMembershipSnapshot {
                    membership_id: owner_membership_id,
                    user_id: owner_user_id,
                    origin: ShopMembershipOrigin::OwnerCreated,
                    status: ShopMembershipStatus::Active,
                    role: ShopMembershipRole::Owner,
                });
            }
            ShopEvent::ShopBranchAdded { branch, .. } => {
                self.branches.push(branch);
            }
            ShopEvent::ShopBranchDeactivated {
                branch_id,
                cancelled_assignment_ids,
                ..
            } => {
                if let Some(branch) = self
                    .branches
                    .iter_mut()
                    .find(|branch| branch.branch_id == branch_id)
                {
                    branch.is_active = false;
                }
                for assignment in &mut self.branch_assignments {
                    if cancelled_assignment_ids.contains(&assignment.assignment_id) {
                        assignment.status = ShopBranchAssignmentStatus::Cancelled;
                    }
                }
            }
            ShopEvent::ShopBranchReactivated { branch_id, .. } => {
                if let Some(branch) = self
                    .branches
                    .iter_mut()
                    .find(|branch| branch.branch_id == branch_id)
                {
                    branch.is_active = true;
                }
            }
            ShopEvent::ShopBranchAssignmentRequested {
                assignment_id,
                membership_id,
                branch_id,
                ..
            } => {
                self.branch_assignments.push(ShopBranchAssignmentSnapshot {
                    assignment_id,
                    membership_id,
                    branch_id,
                    status: ShopBranchAssignmentStatus::PendingApproval,
                });
            }
            ShopEvent::ShopBranchAssignmentApproved { assignment_id, .. } => {
                if let Some(assignment) = self
                    .branch_assignments
                    .iter_mut()
                    .find(|assignment| assignment.assignment_id == assignment_id)
                {
                    assignment.status = ShopBranchAssignmentStatus::Active;
                }
            }
            ShopEvent::ShopBranchAssignmentRejected { assignment_id, .. } => {
                if let Some(assignment) = self
                    .branch_assignments
                    .iter_mut()
                    .find(|assignment| assignment.assignment_id == assignment_id)
                {
                    assignment.status = ShopBranchAssignmentStatus::Rejected;
                }
            }
            ShopEvent::ShopBranchAssignmentWithdrawn { assignment_id, .. } => {
                if let Some(assignment) = self
                    .branch_assignments
                    .iter_mut()
                    .find(|assignment| assignment.assignment_id == assignment_id)
                {
                    assignment.status = ShopBranchAssignmentStatus::Withdrawn;
                }
            }
            ShopEvent::ShopBranchAssignmentEnded { assignment_id, .. } => {
                if let Some(assignment) = self
                    .branch_assignments
                    .iter_mut()
                    .find(|assignment| assignment.assignment_id == assignment_id)
                {
                    assignment.status = ShopBranchAssignmentStatus::Ended;
                }
            }
            ShopEvent::ShopJoinRequestSubmitted {
                membership_id,
                applicant_user_id,
                ..
            } => {
                self.memberships.push(ShopMembershipSnapshot {
                    membership_id,
                    user_id: applicant_user_id,
                    origin: ShopMembershipOrigin::BarberRequest,
                    status: ShopMembershipStatus::PendingApproval,
                    role: ShopMembershipRole::Barber,
                });
            }
            ShopEvent::ShopJoinRequestApproved { membership_id, .. } => {
                if let Some(membership) = self
                    .memberships
                    .iter_mut()
                    .find(|membership| membership.membership_id == membership_id)
                {
                    membership.status = ShopMembershipStatus::Active;
                }
            }
            ShopEvent::ShopJoinRequestRejected { membership_id, .. } => {
                if let Some(membership) = self
                    .memberships
                    .iter_mut()
                    .find(|membership| membership.membership_id == membership_id)
                {
                    membership.status = ShopMembershipStatus::Rejected;
                }
            }
            ShopEvent::ShopJoinRequestWithdrawn { membership_id, .. } => {
                if let Some(membership) = self
                    .memberships
                    .iter_mut()
                    .find(|m| m.membership_id == membership_id)
                {
                    membership.status = ShopMembershipStatus::Withdrawn;
                }
            }
            ShopEvent::ShopBarberInvited {
                membership_id,
                invited_user_id,
                ..
            } => {
                self.memberships.push(ShopMembershipSnapshot {
                    membership_id,
                    user_id: invited_user_id,
                    origin: ShopMembershipOrigin::ShopInvitation,
                    status: ShopMembershipStatus::PendingAcceptance,
                    role: ShopMembershipRole::Barber,
                });
            }
            ShopEvent::ShopInvitationAccepted { membership_id, .. } => {
                if let Some(m) = self
                    .memberships
                    .iter_mut()
                    .find(|m| m.membership_id == membership_id)
                {
                    m.status = ShopMembershipStatus::Active;
                }
            }
            ShopEvent::ShopInvitationDeclined { membership_id, .. } => {
                if let Some(m) = self
                    .memberships
                    .iter_mut()
                    .find(|m| m.membership_id == membership_id)
                {
                    m.status = ShopMembershipStatus::Rejected;
                }
            }
            ShopEvent::ShopManagerInvited {
                manager_grant_id,
                membership_id,
                ..
            } => {
                self.manager_grants.push(ShopManagerGrantSnapshot {
                    manager_grant_id,
                    membership_id,
                    origin: ShopManagerGrantOrigin::OwnerInvitation,
                    status: ShopManagerGrantStatus::PendingAcceptance,
                });
            }
            ShopEvent::ShopManagerInvitationAccepted {
                manager_grant_id, ..
            } => {
                if let Some(grant) = self
                    .manager_grants
                    .iter_mut()
                    .find(|grant| grant.manager_grant_id == manager_grant_id)
                {
                    grant.status = ShopManagerGrantStatus::Active;
                }
            }
            ShopEvent::ShopManagerInvitationDeclined {
                manager_grant_id, ..
            } => {
                if let Some(grant) = self
                    .manager_grants
                    .iter_mut()
                    .find(|grant| grant.manager_grant_id == manager_grant_id)
                {
                    grant.status = ShopManagerGrantStatus::Declined;
                }
            }
            ShopEvent::ShopManagerInvitationCancelled {
                manager_grant_id, ..
            } => {
                if let Some(grant) = self
                    .manager_grants
                    .iter_mut()
                    .find(|grant| grant.manager_grant_id == manager_grant_id)
                {
                    grant.status = ShopManagerGrantStatus::Cancelled;
                }
            }
            ShopEvent::ShopManagerGrantRevoked {
                manager_grant_id, ..
            } => {
                if let Some(grant) = self
                    .manager_grants
                    .iter_mut()
                    .find(|grant| grant.manager_grant_id == manager_grant_id)
                {
                    grant.status = ShopManagerGrantStatus::Revoked;
                }
            }
            ShopEvent::ShopOwnershipTransferProposed {
                transfer_id,
                from_membership_id,
                proposed_owner_membership_id,
                previous_owner_user_id,
                proposed_owner_user_id,
                previous_owner_role,
                ..
            } => {
                self.ownership_transfers
                    .push(ShopOwnershipTransferSnapshot {
                        transfer_id,
                        from_membership_id,
                        proposed_owner_membership_id,
                        previous_owner_user_id,
                        proposed_owner_user_id,
                        previous_owner_role,
                        status: ShopOwnershipTransferStatus::PendingAcceptance,
                    });
            }
            ShopEvent::ShopOwnershipTransferAccepted {
                transfer_id,
                from_membership_id,
                proposed_owner_membership_id,
                previous_owner_user_id,
                proposed_owner_user_id,
                previous_owner_role,
                previous_owner_manager_grant_id,
                ..
            } => {
                if let Some(previous) = self
                    .memberships
                    .iter_mut()
                    .find(|m| m.membership_id == from_membership_id)
                {
                    previous.role = ShopMembershipRole::Barber;
                }
                if let Some(next) = self
                    .memberships
                    .iter_mut()
                    .find(|m| m.membership_id == proposed_owner_membership_id)
                {
                    next.role = ShopMembershipRole::Owner;
                }
                for grant in self
                    .manager_grants
                    .iter_mut()
                    .filter(|g| g.membership_id == proposed_owner_membership_id)
                {
                    match grant.status {
                        ShopManagerGrantStatus::PendingAcceptance => {
                            grant.status = ShopManagerGrantStatus::Cancelled
                        }
                        ShopManagerGrantStatus::Active => {
                            grant.status = ShopManagerGrantStatus::Revoked
                        }
                        _ => {}
                    }
                }
                self.owner_user_id = Some(proposed_owner_user_id);
                if let Some(grant_id) = previous_owner_manager_grant_id {
                    self.manager_grants.push(ShopManagerGrantSnapshot {
                        manager_grant_id: grant_id,
                        membership_id: from_membership_id,
                        origin: ShopManagerGrantOrigin::OwnershipTransfer,
                        status: ShopManagerGrantStatus::Active,
                    });
                } else {
                    for grant in self.manager_grants.iter_mut().filter(|g| {
                        g.membership_id == from_membership_id
                            && g.status == ShopManagerGrantStatus::Active
                    }) {
                        grant.status = ShopManagerGrantStatus::Revoked;
                    }
                }
                if let Some(transfer) = self
                    .ownership_transfers
                    .iter_mut()
                    .find(|t| t.transfer_id == transfer_id)
                {
                    transfer.status = ShopOwnershipTransferStatus::Accepted;
                }
                let _ = previous_owner_user_id;
                let _ = previous_owner_role;
            }
            ShopEvent::ShopOwnershipTransferRejected { transfer_id, .. } => {
                if let Some(t) = self
                    .ownership_transfers
                    .iter_mut()
                    .find(|t| t.transfer_id == transfer_id)
                {
                    t.status = ShopOwnershipTransferStatus::Rejected;
                }
            }
            ShopEvent::ShopOwnershipTransferWithdrawn { transfer_id, .. } => {
                if let Some(t) = self
                    .ownership_transfers
                    .iter_mut()
                    .find(|t| t.transfer_id == transfer_id)
                {
                    t.status = ShopOwnershipTransferStatus::Withdrawn;
                }
            }
            ShopEvent::ShopMembershipTerminated {
                membership_id,
                cancelled_manager_grant_ids,
                revoked_manager_grant_ids,
                cancelled_ownership_transfer_ids,
                cancelled_branch_assignment_ids,
                ended_branch_assignment_ids,
                ..
            } => {
                if let Some(membership) = self
                    .memberships
                    .iter_mut()
                    .find(|membership| membership.membership_id == membership_id)
                {
                    membership.status = ShopMembershipStatus::Terminated;
                }
                for grant in &mut self.manager_grants {
                    if cancelled_manager_grant_ids.contains(&grant.manager_grant_id) {
                        grant.status = ShopManagerGrantStatus::Cancelled;
                    } else if revoked_manager_grant_ids.contains(&grant.manager_grant_id) {
                        grant.status = ShopManagerGrantStatus::Revoked;
                    }
                }
                for transfer in &mut self.ownership_transfers {
                    if cancelled_ownership_transfer_ids.contains(&transfer.transfer_id) {
                        transfer.status = ShopOwnershipTransferStatus::Cancelled;
                    }
                }
                for assignment in &mut self.branch_assignments {
                    if cancelled_branch_assignment_ids.contains(&assignment.assignment_id) {
                        assignment.status = ShopBranchAssignmentStatus::Cancelled;
                    } else if ended_branch_assignment_ids.contains(&assignment.assignment_id) {
                        assignment.status = ShopBranchAssignmentStatus::Ended;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use cqrs_es::{CqrsFramework, EventStore, mem_store::MemStore};
    use uuid::Uuid;

    use super::{
        NewShopBranch, ShopAggregate, ShopBranchAssignmentStatus, ShopCommand, ShopDomainError,
        ShopStatus, ShopStatusBeforeClosure,
    };
    use crate::domain::shop::events::ShopEvent;

    fn branch(name: &str, confirmed: bool) -> NewShopBranch {
        NewShopBranch {
            branch_id: Uuid::new_v4(),
            location_id: Uuid::new_v4(),
            display_name: name.to_string(),
            address: Some("12 Market Street".to_string()),
            latitude: 51.5072,
            longitude: -0.1276,
            location_confirmed: confirmed,
        }
    }

    async fn create_shop(
        cqrs: &CqrsFramework<ShopAggregate, MemStore<ShopAggregate>>,
        shop_id: Uuid,
        owner_id: Uuid,
    ) {
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::CreateShop {
                shop_id,
                owner_user_id: owner_id,
                owner_membership_id: Uuid::new_v4(),
                name: "  Northside Studio  ".to_string(),
                description: Some("  Independent barber studio  ".to_string()),
                first_branch: branch("Central", true),
            },
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn create_shop_starts_private_as_a_draft_and_keeps_one_confirmed_branch() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());

        create_shop(&cqrs, shop_id, owner_id).await;

        let loaded = store.load_aggregate(&shop_id.to_string()).await.unwrap();
        assert_eq!(loaded.aggregate.shop_id, Some(shop_id));
        assert_eq!(loaded.aggregate.owner_user_id, Some(owner_id));
        assert_eq!(loaded.aggregate.name.as_deref(), Some("Northside Studio"));
        assert_eq!(loaded.aggregate.status, ShopStatus::Draft);
        assert!(loaded.aggregate.public_visibility_enabled);
        assert_eq!(loaded.aggregate.branches.len(), 1);
        assert!(loaded.aggregate.branches[0].is_active);
        assert_eq!(loaded.aggregate.branches[0].display_name, "Central");

        let events = store.load_events(&shop_id.to_string()).await.unwrap();
        assert_eq!(events.len(), 1);
        assert!(matches!(&events[0].payload, ShopEvent::ShopCreated { .. }));
    }

    #[tokio::test]
    async fn shop_creation_requires_explicit_location_confirmation() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());

        let result = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::CreateShop {
                    shop_id,
                    owner_user_id: owner_id,
                    owner_membership_id: Uuid::new_v4(),
                    name: "Northside Studio".to_string(),
                    description: None,
                    first_branch: branch("Central", false),
                },
            )
            .await;

        assert!(result.is_err());
        assert!(
            store
                .load_events(&shop_id.to_string())
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn shop_creation_rejects_non_finite_and_out_of_range_coordinates() {
        for (latitude, longitude) in [(f64::NAN, 0.0), (91.0, 0.0), (0.0, 181.0)] {
            let shop_id = Uuid::new_v4();
            let owner_id = Uuid::new_v4();
            let store = MemStore::<ShopAggregate>::default();
            let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());

            let mut invalid_branch = branch("Central", true);
            invalid_branch.latitude = latitude;
            invalid_branch.longitude = longitude;

            let result = cqrs
                .execute(
                    &shop_id.to_string(),
                    ShopCommand::CreateShop {
                        shop_id,
                        owner_user_id: owner_id,
                        owner_membership_id: Uuid::new_v4(),
                        name: "Northside Studio".to_string(),
                        description: None,
                        first_branch: invalid_branch,
                    },
                )
                .await;

            assert!(result.is_err());
            assert!(
                store
                    .load_events(&shop_id.to_string())
                    .await
                    .unwrap()
                    .is_empty()
            );
        }
    }

    #[tokio::test]
    async fn only_the_owner_can_add_or_deactivate_a_branch() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());

        create_shop(&cqrs, shop_id, owner_id).await;
        let outsider_id = Uuid::new_v4();
        let add_result = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::AddBranch {
                    actor_user_id: outsider_id,
                    branch: branch("West", true),
                },
            )
            .await;
        assert!(add_result.is_err());

        let branch_id = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate
            .branches[0]
            .branch_id;
        let deactivate_result = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DeactivateBranch {
                    actor_user_id: outsider_id,
                    branch_id,
                },
            )
            .await;
        assert!(deactivate_result.is_err());

        assert_eq!(
            store.load_events(&shop_id.to_string()).await.unwrap().len(),
            1
        );
    }

    #[tokio::test]
    async fn branch_display_names_are_unique_without_case_sensitivity() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());

        create_shop(&cqrs, shop_id, owner_id).await;
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::AddBranch {
                actor_user_id: owner_id,
                branch: branch("West", true),
            },
        )
        .await
        .unwrap();

        let result = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::AddBranch {
                    actor_user_id: owner_id,
                    branch: branch("  wEST  ", true),
                },
            )
            .await;

        assert!(result.is_err());
        assert_eq!(
            store.load_events(&shop_id.to_string()).await.unwrap().len(),
            2
        );
    }

    #[tokio::test]
    async fn barber_join_request_is_pending_until_the_owner_approves_it() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let applicant_id = Uuid::new_v4();
        let membership_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestToJoin {
                applicant_user_id: applicant_id,
                membership_id,
            },
        )
        .await
        .unwrap();

        let pending = store.load_aggregate(&shop_id.to_string()).await.unwrap();
        let membership = pending
            .aggregate
            .memberships
            .iter()
            .find(|membership| membership.membership_id == membership_id)
            .unwrap();
        assert_eq!(
            membership.status,
            super::ShopMembershipStatus::PendingApproval
        );
        assert_eq!(membership.role, super::ShopMembershipRole::Barber);

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideJoinRequest {
                actor_user_id: owner_id,
                membership_id,
                approved: true,
            },
        )
        .await
        .unwrap();

        let active = store.load_aggregate(&shop_id.to_string()).await.unwrap();
        let membership = active
            .aggregate
            .memberships
            .iter()
            .find(|membership| membership.membership_id == membership_id)
            .unwrap();
        assert_eq!(membership.status, super::ShopMembershipStatus::Active);

        let duplicate = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::RequestToJoin {
                    applicant_user_id: applicant_id,
                    membership_id: Uuid::new_v4(),
                },
            )
            .await;
        assert!(matches!(
            duplicate,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::MembershipAlreadyActive
            ))
        ));
    }

    #[tokio::test]
    async fn only_the_applicant_can_withdraw_and_only_the_owner_can_review_a_request() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let applicant_id = Uuid::new_v4();
        let outsider_id = Uuid::new_v4();
        let membership_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestToJoin {
                applicant_user_id: applicant_id,
                membership_id,
            },
        )
        .await
        .unwrap();

        let unauthorized_review = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DecideJoinRequest {
                    actor_user_id: outsider_id,
                    membership_id,
                    approved: true,
                },
            )
            .await;
        assert!(unauthorized_review.is_err());

        let unauthorized_withdrawal = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::WithdrawJoinRequest {
                    actor_user_id: outsider_id,
                    membership_id,
                },
            )
            .await;
        assert!(unauthorized_withdrawal.is_err());

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::WithdrawJoinRequest {
                actor_user_id: applicant_id,
                membership_id,
            },
        )
        .await
        .unwrap();

        let loaded = store.load_aggregate(&shop_id.to_string()).await.unwrap();
        let membership = loaded
            .aggregate
            .memberships
            .iter()
            .find(|membership| membership.membership_id == membership_id)
            .unwrap();
        assert_eq!(membership.status, super::ShopMembershipStatus::Withdrawn);

        // A withdrawn request is retained; rejoining creates a new membership row.
        let new_membership_id = Uuid::new_v4();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestToJoin {
                applicant_user_id: applicant_id,
                membership_id: new_membership_id,
            },
        )
        .await
        .unwrap();
        let loaded = store.load_aggregate(&shop_id.to_string()).await.unwrap();
        assert_eq!(
            loaded
                .aggregate
                .memberships
                .iter()
                .filter(|membership| membership.user_id == applicant_id)
                .count(),
            2
        );
    }

    #[tokio::test]
    async fn owner_can_reject_a_join_request_and_the_terminal_request_cannot_be_reused() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let applicant_id = Uuid::new_v4();
        let membership_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestToJoin {
                applicant_user_id: applicant_id,
                membership_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideJoinRequest {
                actor_user_id: owner_id,
                membership_id,
                approved: false,
            },
        )
        .await
        .unwrap();

        let repeated_review = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DecideJoinRequest {
                    actor_user_id: owner_id,
                    membership_id,
                    approved: true,
                },
            )
            .await;
        assert!(matches!(
            repeated_review,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::MembershipRequestNotPending
            ))
        ));

        let loaded = store.load_aggregate(&shop_id.to_string()).await.unwrap();
        let membership = loaded
            .aggregate
            .memberships
            .iter()
            .find(|membership| membership.membership_id == membership_id)
            .unwrap();
        assert_eq!(membership.status, super::ShopMembershipStatus::Rejected);
    }

    #[tokio::test]
    async fn owner_invitation_remains_pending_until_the_invited_barber_accepts() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let invited_user_id = Uuid::new_v4();
        let membership_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::InviteBarber {
                actor_user_id: owner_id,
                invited_user_id,
                membership_id,
            },
        )
        .await
        .unwrap();

        let pending = store.load_aggregate(&shop_id.to_string()).await.unwrap();
        let invitation = pending
            .aggregate
            .memberships
            .iter()
            .find(|m| m.membership_id == membership_id)
            .unwrap();
        assert_eq!(
            invitation.origin,
            super::ShopMembershipOrigin::ShopInvitation
        );
        assert_eq!(
            invitation.status,
            super::ShopMembershipStatus::PendingAcceptance
        );
        assert_eq!(invitation.role, super::ShopMembershipRole::Barber);

        let duplicate_pending = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::InviteBarber {
                    actor_user_id: owner_id,
                    invited_user_id,
                    membership_id: Uuid::new_v4(),
                },
            )
            .await;
        assert!(matches!(
            duplicate_pending,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::MembershipAlreadyPending
            ))
        ));

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideShopInvitation {
                actor_user_id: invited_user_id,
                membership_id,
                accepted: true,
            },
        )
        .await
        .unwrap();

        let active = store.load_aggregate(&shop_id.to_string()).await.unwrap();
        let membership = active
            .aggregate
            .memberships
            .iter()
            .find(|m| m.membership_id == membership_id)
            .unwrap();
        assert_eq!(membership.status, super::ShopMembershipStatus::Active);

        let duplicate_active = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::InviteBarber {
                    actor_user_id: owner_id,
                    invited_user_id,
                    membership_id: Uuid::new_v4(),
                },
            )
            .await;
        assert!(matches!(
            duplicate_active,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::MembershipAlreadyActive
            ))
        ));
    }

    #[tokio::test]
    async fn only_owner_can_invite_and_only_invitee_can_accept_or_decline() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let invited_user_id = Uuid::new_v4();
        let outsider_id = Uuid::new_v4();
        let membership_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        let unauthorized_invite = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::InviteBarber {
                    actor_user_id: outsider_id,
                    invited_user_id,
                    membership_id,
                },
            )
            .await;
        assert!(matches!(
            unauthorized_invite,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::Forbidden
            ))
        ));

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::InviteBarber {
                actor_user_id: owner_id,
                invited_user_id,
                membership_id,
            },
        )
        .await
        .unwrap();

        let unauthorized_accept = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DecideShopInvitation {
                    actor_user_id: outsider_id,
                    membership_id,
                    accepted: true,
                },
            )
            .await;
        assert!(matches!(
            unauthorized_accept,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::Forbidden
            ))
        ));

        let owner_accept = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DecideShopInvitation {
                    actor_user_id: owner_id,
                    membership_id,
                    accepted: true,
                },
            )
            .await;
        assert!(matches!(
            owner_accept,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::Forbidden
            ))
        ));

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideShopInvitation {
                actor_user_id: invited_user_id,
                membership_id,
                accepted: false,
            },
        )
        .await
        .unwrap();

        let declined = store.load_aggregate(&shop_id.to_string()).await.unwrap();
        assert_eq!(
            declined
                .aggregate
                .memberships
                .iter()
                .find(|m| m.membership_id == membership_id)
                .unwrap()
                .status,
            super::ShopMembershipStatus::Rejected
        );

        let repeated = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DecideShopInvitation {
                    actor_user_id: invited_user_id,
                    membership_id,
                    accepted: true,
                },
            )
            .await;
        assert!(matches!(
            repeated,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::MembershipInvitationNotPending
            ))
        ));

        let next_id = Uuid::new_v4();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::InviteBarber {
                actor_user_id: owner_id,
                invited_user_id,
                membership_id: next_id,
            },
        )
        .await
        .unwrap();
        let loaded = store.load_aggregate(&shop_id.to_string()).await.unwrap();
        assert_eq!(
            loaded
                .aggregate
                .memberships
                .iter()
                .filter(|m| m.user_id == invited_user_id)
                .count(),
            2
        );
    }

    #[tokio::test]
    async fn join_requests_and_shop_invitations_share_pending_membership_uniqueness() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let invited_user_id = Uuid::new_v4();
        let applicant_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::InviteBarber {
                actor_user_id: owner_id,
                invited_user_id,
                membership_id: Uuid::new_v4(),
            },
        )
        .await
        .unwrap();
        let request = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::RequestToJoin {
                    applicant_user_id: invited_user_id,
                    membership_id: Uuid::new_v4(),
                },
            )
            .await;
        assert!(matches!(
            request,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::MembershipAlreadyPending
            ))
        ));

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestToJoin {
                applicant_user_id: applicant_id,
                membership_id: Uuid::new_v4(),
            },
        )
        .await
        .unwrap();
        let invite = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::InviteBarber {
                    actor_user_id: owner_id,
                    invited_user_id: applicant_id,
                    membership_id: Uuid::new_v4(),
                },
            )
            .await;
        assert!(matches!(
            invite,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::MembershipAlreadyPending
            ))
        ));
    }

    #[tokio::test]
    async fn branch_deactivation_is_reversible_and_preserves_the_branch() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        let branch_id = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate
            .branches[0]
            .branch_id;

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DeactivateBranch {
                actor_user_id: owner_id,
                branch_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::ReactivateBranch {
                actor_user_id: owner_id,
                branch_id,
            },
        )
        .await
        .unwrap();

        let aggregate = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate;
        assert_eq!(aggregate.branches.len(), 1);
        assert!(aggregate.branches[0].is_active);
        assert_eq!(
            store.load_events(&shop_id.to_string()).await.unwrap().len(),
            3
        );
    }
    #[tokio::test]
    async fn manager_invitation_requires_an_active_member_and_owner_authority() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let member_id = Uuid::new_v4();
        let pending_membership_id = Uuid::new_v4();
        let grant_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestToJoin {
                applicant_user_id: member_id,
                membership_id: pending_membership_id,
            },
        )
        .await
        .unwrap();

        let pending_target = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::InviteManager {
                    actor_user_id: owner_id,
                    manager_user_id: member_id,
                    manager_grant_id: Uuid::new_v4(),
                },
            )
            .await;
        assert!(matches!(
            pending_target,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::ManagerMembershipNotEligible
            ))
        ));

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideJoinRequest {
                actor_user_id: owner_id,
                membership_id: pending_membership_id,
                approved: true,
            },
        )
        .await
        .unwrap();

        let outsider_invite = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::InviteManager {
                    actor_user_id: member_id,
                    manager_user_id: member_id,
                    manager_grant_id: grant_id,
                },
            )
            .await;
        assert!(matches!(
            outsider_invite,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::Forbidden
            ))
        ));

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::InviteManager {
                actor_user_id: owner_id,
                manager_user_id: member_id,
                manager_grant_id: grant_id,
            },
        )
        .await
        .unwrap();

        let duplicate = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::InviteManager {
                    actor_user_id: owner_id,
                    manager_user_id: member_id,
                    manager_grant_id: Uuid::new_v4(),
                },
            )
            .await;
        assert!(matches!(
            duplicate,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::ManagerGrantAlreadyCurrent
            ))
        ));

        let pending = store.load_aggregate(&shop_id.to_string()).await.unwrap();
        assert_eq!(
            pending.aggregate.manager_grants[0].status,
            super::ShopManagerGrantStatus::PendingAcceptance
        );

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideManagerInvitation {
                actor_user_id: member_id,
                manager_grant_id: grant_id,
                accepted: true,
            },
        )
        .await
        .unwrap();

        let active = store.load_aggregate(&shop_id.to_string()).await.unwrap();
        assert_eq!(
            active.aggregate.manager_grants[0].status,
            super::ShopManagerGrantStatus::Active
        );
        assert_eq!(
            active.aggregate.memberships[1].status,
            super::ShopMembershipStatus::Active
        );
    }

    #[tokio::test]
    async fn active_manager_can_review_requests_until_owner_revokes_the_grant() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let manager_id = Uuid::new_v4();
        let applicant_id = Uuid::new_v4();
        let later_applicant_id = Uuid::new_v4();
        let manager_membership_id = Uuid::new_v4();
        let request_id = Uuid::new_v4();
        let later_request_id = Uuid::new_v4();
        let grant_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestToJoin {
                applicant_user_id: manager_id,
                membership_id: manager_membership_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideJoinRequest {
                actor_user_id: owner_id,
                membership_id: manager_membership_id,
                approved: true,
            },
        )
        .await
        .unwrap();

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::InviteManager {
                actor_user_id: owner_id,
                manager_user_id: manager_id,
                manager_grant_id: grant_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideManagerInvitation {
                actor_user_id: manager_id,
                manager_grant_id: grant_id,
                accepted: true,
            },
        )
        .await
        .unwrap();

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestToJoin {
                applicant_user_id: applicant_id,
                membership_id: request_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideJoinRequest {
                actor_user_id: manager_id,
                membership_id: request_id,
                approved: true,
            },
        )
        .await
        .unwrap();

        let unauthorized_manager_action = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::InviteManager {
                    actor_user_id: manager_id,
                    manager_user_id: applicant_id,
                    manager_grant_id: Uuid::new_v4(),
                },
            )
            .await;
        assert!(matches!(
            unauthorized_manager_action,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::Forbidden
            ))
        ));

        let unauthorized_revocation = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::RevokeManagerGrant {
                    actor_user_id: manager_id,
                    manager_grant_id: grant_id,
                },
            )
            .await;
        assert!(matches!(
            unauthorized_revocation,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::Forbidden
            ))
        ));

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RevokeManagerGrant {
                actor_user_id: owner_id,
                manager_grant_id: grant_id,
            },
        )
        .await
        .unwrap();

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestToJoin {
                applicant_user_id: later_applicant_id,
                membership_id: later_request_id,
            },
        )
        .await
        .unwrap();
        let revoked_manager_action = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DecideJoinRequest {
                    actor_user_id: manager_id,
                    membership_id: later_request_id,
                    approved: true,
                },
            )
            .await;
        assert!(matches!(
            revoked_manager_action,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::Forbidden
            ))
        ));

        let aggregate = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate;
        let manager_membership = aggregate
            .memberships
            .iter()
            .find(|membership| membership.membership_id == manager_membership_id)
            .unwrap();
        assert_eq!(
            manager_membership.status,
            super::ShopMembershipStatus::Active
        );
        assert_eq!(
            aggregate
                .manager_grants
                .iter()
                .find(|grant| grant.manager_grant_id == grant_id)
                .unwrap()
                .status,
            super::ShopManagerGrantStatus::Revoked
        );
    }

    #[tokio::test]
    async fn owner_can_cancel_pending_manager_invitation_and_reinvite_with_new_id() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let manager_id = Uuid::new_v4();
        let membership_id = Uuid::new_v4();
        let first_grant_id = Uuid::new_v4();
        let next_grant_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestToJoin {
                applicant_user_id: manager_id,
                membership_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideJoinRequest {
                actor_user_id: owner_id,
                membership_id,
                approved: true,
            },
        )
        .await
        .unwrap();

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::InviteManager {
                actor_user_id: owner_id,
                manager_user_id: manager_id,
                manager_grant_id: first_grant_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::CancelManagerInvitation {
                actor_user_id: owner_id,
                manager_grant_id: first_grant_id,
            },
        )
        .await
        .unwrap();

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::InviteManager {
                actor_user_id: owner_id,
                manager_user_id: manager_id,
                manager_grant_id: next_grant_id,
            },
        )
        .await
        .unwrap();

        let aggregate = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate;
        assert_eq!(aggregate.manager_grants.len(), 2);
        assert_eq!(
            aggregate
                .manager_grants
                .iter()
                .find(|grant| grant.manager_grant_id == first_grant_id)
                .unwrap()
                .status,
            super::ShopManagerGrantStatus::Cancelled
        );
        assert_eq!(
            aggregate
                .manager_grants
                .iter()
                .find(|grant| grant.manager_grant_id == next_grant_id)
                .unwrap()
                .status,
            super::ShopManagerGrantStatus::PendingAcceptance
        );
    }

    async fn approve_active_member(
        cqrs: &CqrsFramework<ShopAggregate, MemStore<ShopAggregate>>,
        shop_id: Uuid,
        owner_id: Uuid,
        member_id: Uuid,
    ) -> Uuid {
        let membership_id = Uuid::new_v4();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestToJoin {
                applicant_user_id: member_id,
                membership_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideJoinRequest {
                actor_user_id: owner_id,
                membership_id,
                approved: true,
            },
        )
        .await
        .unwrap();
        membership_id
    }

    #[tokio::test]
    async fn owner_termination_retains_membership_and_ends_current_manager_grants() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let active_manager_id = Uuid::new_v4();
        let pending_manager_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        let active_membership_id =
            approve_active_member(&cqrs, shop_id, owner_id, active_manager_id).await;
        let pending_membership_id =
            approve_active_member(&cqrs, shop_id, owner_id, pending_manager_id).await;
        let active_grant_id = Uuid::new_v4();
        let pending_grant_id = Uuid::new_v4();

        for (member_id, grant_id) in [
            (active_manager_id, active_grant_id),
            (pending_manager_id, pending_grant_id),
        ] {
            cqrs.execute(
                &shop_id.to_string(),
                ShopCommand::InviteManager {
                    actor_user_id: owner_id,
                    manager_user_id: member_id,
                    manager_grant_id: grant_id,
                },
            )
            .await
            .unwrap();
        }
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideManagerInvitation {
                actor_user_id: active_manager_id,
                manager_grant_id: active_grant_id,
                accepted: true,
            },
        )
        .await
        .unwrap();

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::TerminateMembership {
                actor_user_id: owner_id,
                membership_id: active_membership_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::TerminateMembership {
                actor_user_id: owner_id,
                membership_id: pending_membership_id,
            },
        )
        .await
        .unwrap();

        let aggregate = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate;
        assert_eq!(aggregate.memberships.len(), 3);
        assert_eq!(
            aggregate
                .memberships
                .iter()
                .find(|membership| membership.membership_id == active_membership_id)
                .unwrap()
                .status,
            super::ShopMembershipStatus::Terminated
        );
        assert_eq!(
            aggregate
                .memberships
                .iter()
                .find(|membership| membership.membership_id == pending_membership_id)
                .unwrap()
                .status,
            super::ShopMembershipStatus::Terminated
        );
        assert_eq!(
            aggregate
                .manager_grants
                .iter()
                .find(|grant| grant.manager_grant_id == active_grant_id)
                .unwrap()
                .status,
            super::ShopManagerGrantStatus::Revoked
        );
        assert_eq!(
            aggregate
                .manager_grants
                .iter()
                .find(|grant| grant.manager_grant_id == pending_grant_id)
                .unwrap()
                .status,
            super::ShopManagerGrantStatus::Cancelled
        );
    }

    #[tokio::test]
    async fn active_manager_can_terminate_barbers_but_not_the_owner_or_another_manager() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let manager_one_id = Uuid::new_v4();
        let manager_two_id = Uuid::new_v4();
        let barber_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        let manager_one_membership =
            approve_active_member(&cqrs, shop_id, owner_id, manager_one_id).await;
        let manager_two_membership =
            approve_active_member(&cqrs, shop_id, owner_id, manager_two_id).await;
        let barber_membership = approve_active_member(&cqrs, shop_id, owner_id, barber_id).await;
        let manager_one_grant = Uuid::new_v4();
        let manager_two_grant = Uuid::new_v4();

        for (member_id, grant_id) in [
            (manager_one_id, manager_one_grant),
            (manager_two_id, manager_two_grant),
        ] {
            cqrs.execute(
                &shop_id.to_string(),
                ShopCommand::InviteManager {
                    actor_user_id: owner_id,
                    manager_user_id: member_id,
                    manager_grant_id: grant_id,
                },
            )
            .await
            .unwrap();
            cqrs.execute(
                &shop_id.to_string(),
                ShopCommand::DecideManagerInvitation {
                    actor_user_id: member_id,
                    manager_grant_id: grant_id,
                    accepted: true,
                },
            )
            .await
            .unwrap();
        }

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::TerminateMembership {
                actor_user_id: manager_one_id,
                membership_id: barber_membership,
            },
        )
        .await
        .unwrap();

        let cannot_terminate_manager = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::TerminateMembership {
                    actor_user_id: manager_one_id,
                    membership_id: manager_two_membership,
                },
            )
            .await;
        assert!(matches!(
            cannot_terminate_manager,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::CannotTerminateManager
            ))
        ));

        let aggregate = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate;
        let owner_membership_id = aggregate
            .memberships
            .iter()
            .find(|membership| membership.user_id == owner_id)
            .unwrap()
            .membership_id;
        let cannot_terminate_owner = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::TerminateMembership {
                    actor_user_id: manager_one_id,
                    membership_id: owner_membership_id,
                },
            )
            .await;
        assert!(matches!(
            cannot_terminate_owner,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::CannotTerminateOwner
            ))
        ));

        let aggregate = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate;
        assert_eq!(
            aggregate
                .memberships
                .iter()
                .find(|membership| membership.membership_id == manager_one_membership)
                .unwrap()
                .status,
            super::ShopMembershipStatus::Active
        );
        assert_eq!(
            aggregate
                .memberships
                .iter()
                .find(|membership| membership.membership_id == barber_membership)
                .unwrap()
                .status,
            super::ShopMembershipStatus::Terminated
        );
    }

    #[tokio::test]
    async fn member_can_leave_and_owner_must_transfer_before_leaving() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let manager_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        let membership_id = approve_active_member(&cqrs, shop_id, owner_id, manager_id).await;
        let manager_grant_id = Uuid::new_v4();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::InviteManager {
                actor_user_id: owner_id,
                manager_user_id: manager_id,
                manager_grant_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideManagerInvitation {
                actor_user_id: manager_id,
                manager_grant_id,
                accepted: true,
            },
        )
        .await
        .unwrap();

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::LeaveShop {
                actor_user_id: manager_id,
            },
        )
        .await
        .unwrap();

        let owner_leave = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::LeaveShop {
                    actor_user_id: owner_id,
                },
            )
            .await;
        assert!(matches!(
            owner_leave,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::OwnerMustTransferBeforeLeaving
            ))
        ));

        let repeated_leave = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::LeaveShop {
                    actor_user_id: manager_id,
                },
            )
            .await;
        assert!(matches!(
            repeated_leave,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::MembershipNotActive
            ))
        ));

        let aggregate = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate;
        assert_eq!(
            aggregate
                .memberships
                .iter()
                .find(|membership| membership.membership_id == membership_id)
                .unwrap()
                .status,
            super::ShopMembershipStatus::Terminated
        );
        assert_eq!(
            aggregate
                .manager_grants
                .iter()
                .find(|grant| grant.manager_grant_id == manager_grant_id)
                .unwrap()
                .status,
            super::ShopManagerGrantStatus::Revoked
        );
    }
    #[tokio::test]
    async fn shop_publication_visibility_and_reopen_restore_the_preclosure_status() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::SetPublicVisibility {
                actor_user_id: owner_id,
                enabled: false,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::PublishShop {
                actor_user_id: owner_id,
            },
        )
        .await
        .unwrap();

        let published = store.load_aggregate(&shop_id.to_string()).await.unwrap();
        assert_eq!(published.aggregate.status, ShopStatus::Published);
        assert!(!published.aggregate.public_visibility_enabled);

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::CloseShop {
                actor_user_id: owner_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::SetPublicVisibility {
                actor_user_id: owner_id,
                enabled: true,
            },
        )
        .await
        .unwrap();

        let closed = store.load_aggregate(&shop_id.to_string()).await.unwrap();
        assert_eq!(closed.aggregate.status, ShopStatus::Closed);
        assert_eq!(
            closed.aggregate.status_before_closure,
            Some(ShopStatusBeforeClosure::Published)
        );
        assert!(closed.aggregate.public_visibility_enabled);

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::ReopenShop {
                actor_user_id: owner_id,
            },
        )
        .await
        .unwrap();

        let reopened = store.load_aggregate(&shop_id.to_string()).await.unwrap();
        assert_eq!(reopened.aggregate.status, ShopStatus::Published);
        assert_eq!(reopened.aggregate.status_before_closure, None);
        assert!(reopened.aggregate.public_visibility_enabled);

        // Closing a still-draft shop and reopening it must not publish it.
        let draft_shop_id = Uuid::new_v4();
        create_shop(&cqrs, draft_shop_id, owner_id).await;
        cqrs.execute(
            &draft_shop_id.to_string(),
            ShopCommand::CloseShop {
                actor_user_id: owner_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &draft_shop_id.to_string(),
            ShopCommand::ReopenShop {
                actor_user_id: owner_id,
            },
        )
        .await
        .unwrap();
        let restored_draft = store
            .load_aggregate(&draft_shop_id.to_string())
            .await
            .unwrap();
        assert_eq!(restored_draft.aggregate.status, ShopStatus::Draft);
    }

    #[tokio::test]
    async fn closed_shop_blocks_new_memberships_and_acceptance_but_allows_decline() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let invited_user_id = Uuid::new_v4();
        let applicant_user_id = Uuid::new_v4();
        let membership_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::InviteBarber {
                actor_user_id: owner_id,
                invited_user_id,
                membership_id,
            },
        )
        .await
        .unwrap();
        let pending_join_membership_id = Uuid::new_v4();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestToJoin {
                applicant_user_id,
                membership_id: pending_join_membership_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::CloseShop {
                actor_user_id: owner_id,
            },
        )
        .await
        .unwrap();

        let request = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::RequestToJoin {
                    applicant_user_id,
                    membership_id: Uuid::new_v4(),
                },
            )
            .await;
        assert!(matches!(
            request,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::ShopClosed
            ))
        ));

        let invitation = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::InviteBarber {
                    actor_user_id: owner_id,
                    invited_user_id: Uuid::new_v4(),
                    membership_id: Uuid::new_v4(),
                },
            )
            .await;
        assert!(matches!(
            invitation,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::ShopClosed
            ))
        ));

        let acceptance = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DecideShopInvitation {
                    actor_user_id: invited_user_id,
                    membership_id,
                    accepted: true,
                },
            )
            .await;
        assert!(matches!(
            acceptance,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::ShopClosed
            ))
        ));

        let blocked_join_approval = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DecideJoinRequest {
                    actor_user_id: owner_id,
                    membership_id: pending_join_membership_id,
                    approved: true,
                },
            )
            .await;
        assert!(matches!(
            blocked_join_approval,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::ShopClosed
            ))
        ));

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideJoinRequest {
                actor_user_id: owner_id,
                membership_id: pending_join_membership_id,
                approved: false,
            },
        )
        .await
        .unwrap();

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideShopInvitation {
                actor_user_id: invited_user_id,
                membership_id,
                accepted: false,
            },
        )
        .await
        .unwrap();

        let closed = store.load_aggregate(&shop_id.to_string()).await.unwrap();
        assert_eq!(closed.aggregate.status, ShopStatus::Closed);
        assert_eq!(
            closed
                .aggregate
                .memberships
                .iter()
                .find(|membership| membership.membership_id == membership_id)
                .map(|membership| membership.status),
            Some(super::ShopMembershipStatus::Rejected)
        );
        assert_eq!(
            closed
                .aggregate
                .memberships
                .iter()
                .find(|membership| membership.membership_id == pending_join_membership_id)
                .map(|membership| membership.status),
            Some(super::ShopMembershipStatus::Rejected)
        );
    }

    #[tokio::test]
    async fn only_the_owner_can_publish_change_visibility_close_or_reopen() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let outsider_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        for command in [
            ShopCommand::PublishShop {
                actor_user_id: outsider_id,
            },
            ShopCommand::SetPublicVisibility {
                actor_user_id: outsider_id,
                enabled: false,
            },
            ShopCommand::CloseShop {
                actor_user_id: outsider_id,
            },
            ShopCommand::ReopenShop {
                actor_user_id: outsider_id,
            },
        ] {
            assert!(cqrs.execute(&shop_id.to_string(), command).await.is_err());
        }

        assert_eq!(
            store.load_events(&shop_id.to_string()).await.unwrap().len(),
            1
        );
    }
    #[tokio::test]
    async fn active_member_can_request_assignment_and_manager_can_approve_or_reject() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let manager_id = Uuid::new_v4();
        let member_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;

        let manager_membership_id =
            approve_active_member(&cqrs, shop_id, owner_id, manager_id).await;
        approve_active_member(&cqrs, shop_id, owner_id, member_id).await;
        let grant_id = Uuid::new_v4();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::InviteManager {
                actor_user_id: owner_id,
                manager_user_id: manager_id,
                manager_grant_id: grant_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideManagerInvitation {
                actor_user_id: manager_id,
                manager_grant_id: grant_id,
                accepted: true,
            },
        )
        .await
        .unwrap();

        let branch_id = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate
            .branches[0]
            .branch_id;
        let assignment_id = Uuid::new_v4();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestBranchAssignment {
                actor_user_id: member_id,
                branch_id,
                assignment_id,
            },
        )
        .await
        .unwrap();

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideBranchAssignment {
                actor_user_id: manager_id,
                assignment_id,
                approved: true,
            },
        )
        .await
        .unwrap();

        let approved = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate;
        assert_eq!(
            approved
                .branch_assignments
                .iter()
                .find(|assignment| assignment.assignment_id == assignment_id)
                .unwrap()
                .status,
            ShopBranchAssignmentStatus::Active
        );

        let duplicate = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::RequestBranchAssignment {
                    actor_user_id: member_id,
                    branch_id,
                    assignment_id: Uuid::new_v4(),
                },
            )
            .await;
        assert!(matches!(
            duplicate,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::BranchAssignmentAlreadyCurrent
            ))
        ));

        let rejected_assignment_id = Uuid::new_v4();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::AddBranch {
                actor_user_id: owner_id,
                branch: branch("West", true),
            },
        )
        .await
        .unwrap();
        let second_branch_id = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate
            .branches
            .iter()
            .find(|branch| branch.display_name == "West")
            .unwrap()
            .branch_id;
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestBranchAssignment {
                actor_user_id: member_id,
                branch_id: second_branch_id,
                assignment_id: rejected_assignment_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideBranchAssignment {
                actor_user_id: manager_id,
                assignment_id: rejected_assignment_id,
                approved: false,
            },
        )
        .await
        .unwrap();

        let final_state = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate;
        assert_eq!(
            final_state
                .branch_assignments
                .iter()
                .find(|assignment| assignment.assignment_id == rejected_assignment_id)
                .unwrap()
                .status,
            ShopBranchAssignmentStatus::Rejected
        );
        assert_eq!(
            manager_membership_id,
            final_state
                .memberships
                .iter()
                .find(|membership| membership.user_id == manager_id)
                .unwrap()
                .membership_id
        );
    }

    #[tokio::test]
    async fn branch_deactivation_cancels_pending_requests_but_preserves_active_assignment() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let member_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;
        approve_active_member(&cqrs, shop_id, owner_id, member_id).await;

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::AddBranch {
                actor_user_id: owner_id,
                branch: branch("West", true),
            },
        )
        .await
        .unwrap();
        let before = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate;
        let central_id = before
            .branches
            .iter()
            .find(|branch| branch.display_name == "Central")
            .unwrap()
            .branch_id;
        let west_id = before
            .branches
            .iter()
            .find(|branch| branch.display_name == "West")
            .unwrap()
            .branch_id;

        let active_id = Uuid::new_v4();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestBranchAssignment {
                actor_user_id: member_id,
                branch_id: central_id,
                assignment_id: active_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideBranchAssignment {
                actor_user_id: owner_id,
                assignment_id: active_id,
                approved: true,
            },
        )
        .await
        .unwrap();

        let pending_id = Uuid::new_v4();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestBranchAssignment {
                actor_user_id: member_id,
                branch_id: west_id,
                assignment_id: pending_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DeactivateBranch {
                actor_user_id: owner_id,
                branch_id: west_id,
            },
        )
        .await
        .unwrap();

        let deactivated = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate;
        assert_eq!(
            deactivated
                .branch_assignments
                .iter()
                .find(|assignment| assignment.assignment_id == pending_id)
                .unwrap()
                .status,
            ShopBranchAssignmentStatus::Cancelled
        );
        assert_eq!(
            deactivated
                .branch_assignments
                .iter()
                .find(|assignment| assignment.assignment_id == active_id)
                .unwrap()
                .status,
            ShopBranchAssignmentStatus::Active
        );

        let unavailable = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::RequestBranchAssignment {
                    actor_user_id: member_id,
                    branch_id: west_id,
                    assignment_id: Uuid::new_v4(),
                },
            )
            .await;
        assert!(matches!(
            unavailable,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::BranchNotActive
            ))
        ));

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::ReactivateBranch {
                actor_user_id: owner_id,
                branch_id: west_id,
            },
        )
        .await
        .unwrap();
        let reactivated = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate;
        assert_eq!(
            reactivated
                .branch_assignments
                .iter()
                .find(|assignment| assignment.assignment_id == active_id)
                .unwrap()
                .status,
            ShopBranchAssignmentStatus::Active
        );
    }

    #[tokio::test]
    async fn member_can_withdraw_pending_and_end_active_branch_assignment() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let member_id = Uuid::new_v4();
        let outsider_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;
        approve_active_member(&cqrs, shop_id, owner_id, member_id).await;
        let branch_id = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate
            .branches[0]
            .branch_id;

        let pending_id = Uuid::new_v4();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestBranchAssignment {
                actor_user_id: member_id,
                branch_id,
                assignment_id: pending_id,
            },
        )
        .await
        .unwrap();
        let wrong_withdrawal = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::WithdrawBranchAssignment {
                    actor_user_id: outsider_id,
                    assignment_id: pending_id,
                },
            )
            .await;
        assert!(matches!(
            wrong_withdrawal,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::Forbidden
            ))
        ));
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::WithdrawBranchAssignment {
                actor_user_id: member_id,
                assignment_id: pending_id,
            },
        )
        .await
        .unwrap();

        let active_id = Uuid::new_v4();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestBranchAssignment {
                actor_user_id: member_id,
                branch_id,
                assignment_id: active_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideBranchAssignment {
                actor_user_id: owner_id,
                assignment_id: active_id,
                approved: true,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::EndBranchAssignment {
                actor_user_id: member_id,
                assignment_id: active_id,
            },
        )
        .await
        .unwrap();

        let state = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate;
        assert_eq!(
            state
                .branch_assignments
                .iter()
                .find(|assignment| assignment.assignment_id == pending_id)
                .unwrap()
                .status,
            ShopBranchAssignmentStatus::Withdrawn
        );
        assert_eq!(
            state
                .branch_assignments
                .iter()
                .find(|assignment| assignment.assignment_id == active_id)
                .unwrap()
                .status,
            ShopBranchAssignmentStatus::Ended
        );
    }

    #[tokio::test]
    async fn membership_termination_cancels_pending_and_ends_active_assignments() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let member_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;
        let membership_id = approve_active_member(&cqrs, shop_id, owner_id, member_id).await;

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::AddBranch {
                actor_user_id: owner_id,
                branch: branch("West", true),
            },
        )
        .await
        .unwrap();
        let aggregate = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate;
        let central_id = aggregate
            .branches
            .iter()
            .find(|branch| branch.display_name == "Central")
            .unwrap()
            .branch_id;
        let west_id = aggregate
            .branches
            .iter()
            .find(|branch| branch.display_name == "West")
            .unwrap()
            .branch_id;

        let active_id = Uuid::new_v4();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestBranchAssignment {
                actor_user_id: member_id,
                branch_id: central_id,
                assignment_id: active_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideBranchAssignment {
                actor_user_id: owner_id,
                assignment_id: active_id,
                approved: true,
            },
        )
        .await
        .unwrap();
        let pending_id = Uuid::new_v4();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestBranchAssignment {
                actor_user_id: member_id,
                branch_id: west_id,
                assignment_id: pending_id,
            },
        )
        .await
        .unwrap();

        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::TerminateMembership {
                actor_user_id: owner_id,
                membership_id,
            },
        )
        .await
        .unwrap();

        let state = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate;
        assert_eq!(
            state
                .branch_assignments
                .iter()
                .find(|assignment| assignment.assignment_id == active_id)
                .unwrap()
                .status,
            ShopBranchAssignmentStatus::Ended
        );
        assert_eq!(
            state
                .branch_assignments
                .iter()
                .find(|assignment| assignment.assignment_id == pending_id)
                .unwrap()
                .status,
            ShopBranchAssignmentStatus::Cancelled
        );
    }

    #[tokio::test]
    async fn closed_shop_blocks_new_branch_assignment_and_approval_but_allows_rejection() {
        let shop_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let member_id = Uuid::new_v4();
        let store = MemStore::<ShopAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        create_shop(&cqrs, shop_id, owner_id).await;
        approve_active_member(&cqrs, shop_id, owner_id, member_id).await;
        let branch_id = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate
            .branches[0]
            .branch_id;
        let assignment_id = Uuid::new_v4();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::RequestBranchAssignment {
                actor_user_id: member_id,
                branch_id,
                assignment_id,
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::CloseShop {
                actor_user_id: owner_id,
            },
        )
        .await
        .unwrap();

        let blocked_request = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::RequestBranchAssignment {
                    actor_user_id: member_id,
                    branch_id,
                    assignment_id: Uuid::new_v4(),
                },
            )
            .await;
        assert!(matches!(
            blocked_request,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::ShopClosed
            ))
        ));
        let blocked_approval = cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DecideBranchAssignment {
                    actor_user_id: owner_id,
                    assignment_id,
                    approved: true,
                },
            )
            .await;
        assert!(matches!(
            blocked_approval,
            Err(cqrs_es::AggregateError::UserError(
                ShopDomainError::ShopClosed
            ))
        ));
        cqrs.execute(
            &shop_id.to_string(),
            ShopCommand::DecideBranchAssignment {
                actor_user_id: owner_id,
                assignment_id,
                approved: false,
            },
        )
        .await
        .unwrap();

        let state = store
            .load_aggregate(&shop_id.to_string())
            .await
            .unwrap()
            .aggregate;
        assert_eq!(
            state
                .branch_assignments
                .iter()
                .find(|assignment| assignment.assignment_id == assignment_id)
                .unwrap()
                .status,
            ShopBranchAssignmentStatus::Rejected
        );
    }
}
