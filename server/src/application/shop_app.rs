use std::sync::Arc;
use uuid::Uuid;

use crate::{
    application::{
        barber_profile_app::BarberProfileApp,
        error::{AccessError, AppError, ConflictKind, Resource},
        ports::shop_repository::{
            PendingShopInvitationRecord, PendingShopJoinRequestRecord,
            PendingShopManagerInvitationRecord, PendingShopOwnershipTransferRecord,
            ShopBranchAssignmentRecord, ShopManagerGrantRecord, ShopMemberRecord,
            ShopRepository, ShopSummaryRecord,
        },
    },
    cqrs::{ShopCqrs, ShopProjectionRecoveryError},
    domain::{
        errors::UserDomainError,
        shop::{
            aggregate::{NewShopBranch, ShopCommand},
            events::{FormerOwnerRole, ShopEvent},
        },
    },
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MembershipRequestRecord {
    pub shop_id: Uuid,
    pub membership_id: Uuid,
    pub status: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MembershipInvitationRecord {
    pub shop_id: Uuid,
    pub membership_id: Uuid,
    pub barber_id: Uuid,
    pub status: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagerInvitationRecord {
    pub shop_id: Uuid,
    pub manager_grant_id: Uuid,
    pub barber_id: Uuid,
    pub status: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchAssignmentCreatedRecord {
    pub assignment_id: Uuid,
    pub branch_id: Uuid,
    pub status: &'static str,
}

fn existing_shop_creation(
    events: &[cqrs_es::EventEnvelope<crate::domain::shop::aggregate::ShopAggregate>],
    expected_shop_id: Uuid,
    expected_owner_id: Uuid,
    expected_name: &str,
    expected_description: Option<&str>,
    expected_branch: &NewShopBranch,
) -> Option<CreatedShopRecord> {
    let first_event = events.first()?;

    match &first_event.payload {
        ShopEvent::ShopCreated {
            shop_id,
            owner_user_id,
            name,
            description,
            first_branch,
            ..
        } if *shop_id == expected_shop_id
            && *owner_user_id == expected_owner_id
            && name == expected_name
            && description.as_deref() == expected_description
            && first_branch.branch_id == expected_branch.branch_id
            && first_branch.location_id == expected_branch.location_id
            && first_branch.display_name == expected_branch.display_name
            && first_branch.address == expected_branch.address
            && first_branch.latitude.to_bits() == expected_branch.latitude.to_bits()
            && first_branch.longitude.to_bits() == expected_branch.longitude.to_bits()
            && first_branch.is_active =>
        {
            Some(CreatedShopRecord {
                shop_id: *shop_id,
                branch_id: first_branch.branch_id,
                location_id: first_branch.location_id,
                name: name.clone(),
            })
        }
        _ => None,
    }
}

pub struct ShopApp {
    cqrs: Arc<ShopCqrs>,
    repository: Arc<dyn ShopRepository>,
    barber_profiles: Arc<BarberProfileApp>,
}

impl ShopApp {
    pub fn new(
        cqrs: Arc<ShopCqrs>,
        repository: Arc<dyn ShopRepository>,
        barber_profiles: Arc<BarberProfileApp>,
    ) -> Self {
        Self {
            cqrs,
            repository,
            barber_profiles,
        }
    }

    /// Creates a private draft shop and its first confirmed physical branch.
    /// The idempotency key is scoped to the authenticated owner and produces
    /// stable shop/branch/location IDs across client retries.
    pub async fn create_shop(
        &self,
        owner_user_id: Uuid,
        idempotency_key: Uuid,
        name: String,
        description: Option<String>,
        mut first_branch: NewShopBranch,
    ) -> Result<CreatedShopRecord, AppError> {
        if self
            .barber_profiles
            .get_owned_profile(owner_user_id)
            .await?
            .is_none()
        {
            return Err(AppError::Access(AccessError::Forbidden));
        }

        let shop_id = Uuid::new_v5(&owner_user_id, idempotency_key.as_bytes());
        let owner_membership_id = Uuid::new_v5(&shop_id, b"owner-membership");
        first_branch.branch_id = Uuid::new_v5(&shop_id, b"first-branch");
        first_branch.location_id = Uuid::new_v5(&shop_id, b"first-location");
        first_branch.display_name = first_branch.display_name.trim().to_string();
        first_branch.address = first_branch
            .address
            .map(|address| address.trim().to_string())
            .filter(|address| !address.is_empty());

        let normalized_name = name.trim().to_string();
        let normalized_description = description
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());

        let aggregate_id = shop_id.to_string();
        let existing_events = self.cqrs.load_events(&aggregate_id).await?;
        if !existing_events.is_empty() {
            let existing = existing_shop_creation(
                &existing_events,
                shop_id,
                owner_user_id,
                &normalized_name,
                normalized_description.as_deref(),
                &first_branch,
            )
            .ok_or(AppError::Conflict(ConflictKind::IdempotencyKeyReused))?;

            self.ensure_projection_current(shop_id).await?;
            self.ensure_shop_visible(owner_user_id, shop_id).await?;
            return Ok(existing);
        }

        // Heal a prior incomplete projection before accepting a new command
        // against this aggregate ID.
        self.ensure_projection_current(shop_id).await?;

        let command = ShopCommand::CreateShop {
            shop_id,
            owner_user_id,
            owner_membership_id,
            name: normalized_name.clone(),
            description: normalized_description.clone(),
            first_branch: first_branch.clone(),
        };

        if let Err(command_error) = self.cqrs.execute(&aggregate_id, command).await {
            // Two identical requests may race after both observed an empty
            // stream. If the other request committed the same intent, treat
            // this request as the successful retry; never mint a new shop ID.
            let events_after_conflict = self.cqrs.load_events(&aggregate_id).await?;
            if let Some(existing) = existing_shop_creation(
                &events_after_conflict,
                shop_id,
                owner_user_id,
                &normalized_name,
                normalized_description.as_deref(),
                &first_branch,
            ) {
                self.ensure_projection_current(shop_id).await?;
                self.ensure_shop_visible(owner_user_id, shop_id).await?;
                return Ok(existing);
            }

            return Err(command_error.into());
        }

        self.ensure_projection_current(shop_id).await?;
        self.ensure_shop_visible(owner_user_id, shop_id).await?;

        Ok(CreatedShopRecord {
            shop_id,
            branch_id: first_branch.branch_id,
            location_id: first_branch.location_id,
            name: normalized_name,
        })
    }

    async fn ensure_projection_current(&self, shop_id: Uuid) -> Result<(), AppError> {
        self.cqrs
            .replay_projection(&shop_id.to_string())
            .await
            .map(|_| ())
            .map_err(|error| match error {
                ShopProjectionRecoveryError::EventStore(error) => error.into(),
                ShopProjectionRecoveryError::Projection(error) => {
                    AppError::unavailable("shop_projection", error)
                }
            })
    }

    async fn ensure_shop_visible(
        &self,
        owner_user_id: Uuid,
        shop_id: Uuid,
    ) -> Result<(), AppError> {
        let projected = self.repository.list_for_user(owner_user_id).await?;
        if projected.iter().any(|shop| shop.shop_id == shop_id) {
            return Ok(());
        }

        Err(AppError::unavailable(
            "shop_projection",
            std::io::Error::other(
                "Shop event stream exists but its owner read projection is not available",
            ),
        ))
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
        self.ensure_projection_current(shop_id).await?;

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

        self.ensure_projection_current(shop_id).await?;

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
        self.ensure_projection_current(shop_id).await?;

        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DeactivateBranch {
                    actor_user_id,
                    branch_id,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    pub async fn reactivate_branch(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
        branch_id: Uuid,
    ) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;

        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::ReactivateBranch {
                    actor_user_id,
                    branch_id,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    /// Publish a draft shop. Visibility remains an independent owner preference;
    /// publication alone does not guarantee public discovery eligibility.
    pub async fn publish_shop(&self, actor_user_id: Uuid, shop_id: Uuid) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::PublishShop { actor_user_id },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    /// Change the public listing preference. It can be prepared while closed;
    /// a closed shop remains unavailable until it is reopened.
    pub async fn set_public_visibility(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
        enabled: bool,
    ) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::SetPublicVisibility {
                    actor_user_id,
                    enabled,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    pub async fn close_shop(&self, actor_user_id: Uuid, shop_id: Uuid) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::CloseShop { actor_user_id },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    pub async fn reopen_shop(&self, actor_user_id: Uuid, shop_id: Uuid) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::ReopenShop { actor_user_id },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    /// An active shop member may request one assignment per active branch.
    /// Owner and active managers review requests; members can withdraw their
    /// pending request or end their own active assignment.
    pub async fn request_branch_assignment(
        &self,
        member_user_id: Uuid,
        shop_id: Uuid,
        branch_id: Uuid,
    ) -> Result<BranchAssignmentCreatedRecord, AppError> {
        if self
            .barber_profiles
            .get_owned_profile(member_user_id)
            .await?
            .is_none()
        {
            return Err(AppError::User(UserDomainError::NotABarber));
        }

        self.ensure_projection_current(shop_id).await?;
        let assignment_id = Uuid::new_v4();
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::RequestBranchAssignment {
                    actor_user_id: member_user_id,
                    branch_id,
                    assignment_id,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;

        Ok(BranchAssignmentCreatedRecord {
            assignment_id,
            branch_id,
            status: "pending_approval",
        })
    }

    pub async fn decide_branch_assignment(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
        assignment_id: Uuid,
        approved: bool,
    ) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DecideBranchAssignment {
                    actor_user_id,
                    assignment_id,
                    approved,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    pub async fn withdraw_branch_assignment(
        &self,
        member_user_id: Uuid,
        shop_id: Uuid,
        assignment_id: Uuid,
    ) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::WithdrawBranchAssignment {
                    actor_user_id: member_user_id,
                    assignment_id,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    pub async fn end_branch_assignment(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
        assignment_id: Uuid,
    ) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::EndBranchAssignment {
                    actor_user_id,
                    assignment_id,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    pub async fn list_branch_assignments_for_manager(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
    ) -> Result<Vec<ShopBranchAssignmentRecord>, AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.repository
            .list_branch_assignments_for_manager(shop_id, actor_user_id)
            .await
            .map_err(Into::into)
    }

    pub async fn list_my_branch_assignments(
        &self,
        member_user_id: Uuid,
        shop_id: Uuid,
    ) -> Result<Vec<ShopBranchAssignmentRecord>, AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.repository
            .list_my_branch_assignments(shop_id, member_user_id)
            .await
            .map_err(Into::into)
    }

    /// A barber may request membership once per shop while no active or
    /// pending membership exists. The target account must own a barber profile.
    pub async fn request_to_join(
        &self,
        applicant_user_id: Uuid,
        shop_id: Uuid,
    ) -> Result<MembershipRequestRecord, AppError> {
        if self
            .barber_profiles
            .get_owned_profile(applicant_user_id)
            .await?
            .is_none()
        {
            return Err(AppError::User(UserDomainError::NotABarber));
        }

        self.ensure_projection_current(shop_id).await?;
        let membership_id = Uuid::new_v4();
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::RequestToJoin {
                    applicant_user_id,
                    membership_id,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;

        Ok(MembershipRequestRecord {
            shop_id,
            membership_id,
            status: "pending_approval",
        })
    }

    /// Invites an account-owned barber profile into the shop. Until manager
    /// authorization exists, only the shop owner may issue invitations.
    pub async fn invite_barber(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
        barber_id: Uuid,
    ) -> Result<MembershipInvitationRecord, AppError> {
        let invited_user_id = self
            .barber_profiles
            .get_owner_user_id_for_barber(barber_id)
            .await?
            .ok_or(AppError::NotFound(Resource::BarberProfile))?;

        self.ensure_projection_current(shop_id).await?;
        let membership_id = Uuid::new_v4();
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::InviteBarber {
                    actor_user_id,
                    invited_user_id,
                    membership_id,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;

        Ok(MembershipInvitationRecord {
            shop_id,
            membership_id,
            barber_id,
            status: "pending_acceptance",
        })
    }

    /// Only the invited account may accept or decline its pending invitation.
    pub async fn decide_shop_invitation(
        &self,
        invited_user_id: Uuid,
        shop_id: Uuid,
        membership_id: Uuid,
        accepted: bool,
    ) -> Result<(), AppError> {
        if accepted
            && self
                .barber_profiles
                .get_owned_profile(invited_user_id)
                .await?
                .is_none()
        {
            return Err(AppError::User(UserDomainError::NotABarber));
        }

        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DecideShopInvitation {
                    actor_user_id: invited_user_id,
                    membership_id,
                    accepted,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    /// Until manager-grant lifecycle commands are available, only the shop
    /// owner can review a barber's pending request.
    pub async fn decide_join_request(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
        membership_id: Uuid,
        approved: bool,
    ) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DecideJoinRequest {
                    actor_user_id,
                    membership_id,
                    approved,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    /// The current owner may invite an existing active barber member to become a manager.
    pub async fn invite_manager(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
        barber_id: Uuid,
    ) -> Result<ManagerInvitationRecord, AppError> {
        let manager_user_id = self
            .barber_profiles
            .get_owner_user_id_for_barber(barber_id)
            .await?
            .ok_or(AppError::NotFound(Resource::BarberProfile))?;

        self.ensure_projection_current(shop_id).await?;
        let manager_grant_id = Uuid::new_v4();
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::InviteManager {
                    actor_user_id,
                    manager_user_id,
                    manager_grant_id,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;

        Ok(ManagerInvitationRecord {
            shop_id,
            manager_grant_id,
            barber_id,
            status: "pending_acceptance",
        })
    }

    /// Only the active member linked to the grant may accept or decline it.
    pub async fn decide_manager_invitation(
        &self,
        manager_user_id: Uuid,
        shop_id: Uuid,
        manager_grant_id: Uuid,
        accepted: bool,
    ) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DecideManagerInvitation {
                    actor_user_id: manager_user_id,
                    manager_grant_id,
                    accepted,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    /// Only the current owner can cancel a pending manager invitation.
    pub async fn cancel_manager_invitation(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
        manager_grant_id: Uuid,
    ) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::CancelManagerInvitation {
                    actor_user_id,
                    manager_grant_id,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    /// Only the current owner can revoke an accepted manager grant.
    pub async fn revoke_manager_grant(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
        manager_grant_id: Uuid,
    ) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::RevokeManagerGrant {
                    actor_user_id,
                    manager_grant_id,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    pub async fn list_pending_manager_invitations(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<PendingShopManagerInvitationRecord>, AppError> {
        self.repository
            .list_pending_manager_invitations_for_user(user_id)
            .await
            .map_err(Into::into)
    }

    pub async fn list_pending_ownership_transfers(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<PendingShopOwnershipTransferRecord>, AppError> {
        self.repository
            .list_pending_ownership_transfers_for_user(user_id)
            .await
            .map_err(Into::into)
    }

    pub async fn list_manager_grants(
        &self,
        owner_user_id: Uuid,
        shop_id: Uuid,
    ) -> Result<Vec<ShopManagerGrantRecord>, AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.repository
            .list_manager_grants_for_owner(shop_id, owner_user_id)
            .await
            .map_err(Into::into)
    }

    /// Lists active shop members for the owner or a currently active manager.
    pub async fn list_active_members(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
    ) -> Result<Vec<ShopMemberRecord>, AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.repository
            .list_active_members_for_manager(shop_id, actor_user_id)
            .await
            .map_err(Into::into)
    }

    /// The owner or an active manager may terminate an ordinary barber membership.
    /// The membership and any current manager grants are ended by one shop event.
    pub async fn terminate_membership(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
        membership_id: Uuid,
    ) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::TerminateMembership {
                    actor_user_id,
                    membership_id,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    pub async fn propose_ownership_transfer(
        &self,
        owner_user_id: Uuid,
        shop_id: Uuid,
        proposed_owner_membership_id: Uuid,
        previous_owner_role: FormerOwnerRole,
    ) -> Result<Uuid, AppError> {
        self.ensure_projection_current(shop_id).await?;
        let transfer_id = Uuid::new_v4();
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::ProposeOwnershipTransfer {
                    actor_user_id: owner_user_id,
                    transfer_id,
                    proposed_owner_membership_id,
                    previous_owner_role,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(transfer_id)
    }

    pub async fn decide_ownership_transfer(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
        transfer_id: Uuid,
        accepted: bool,
    ) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::DecideOwnershipTransfer {
                    actor_user_id,
                    transfer_id,
                    accepted,
                    previous_owner_manager_grant_id: Uuid::new_v4(),
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    pub async fn withdraw_ownership_transfer(
        &self,
        owner_user_id: Uuid,
        shop_id: Uuid,
        transfer_id: Uuid,
    ) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::WithdrawOwnershipTransfer {
                    actor_user_id: owner_user_id,
                    transfer_id,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    /// An active barber member may leave. Shop owners must transfer ownership first.
    pub async fn leave_shop(&self, member_user_id: Uuid, shop_id: Uuid) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::LeaveShop {
                    actor_user_id: member_user_id,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    pub async fn withdraw_join_request(
        &self,
        applicant_user_id: Uuid,
        shop_id: Uuid,
        membership_id: Uuid,
    ) -> Result<(), AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.cqrs
            .execute(
                &shop_id.to_string(),
                ShopCommand::WithdrawJoinRequest {
                    actor_user_id: applicant_user_id,
                    membership_id,
                },
            )
            .await?;
        self.ensure_projection_current(shop_id).await?;
        Ok(())
    }

    pub async fn list_pending_invitations(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<PendingShopInvitationRecord>, AppError> {
        self.repository
            .list_pending_invitations_for_user(user_id)
            .await
            .map_err(Into::into)
    }

    pub async fn list_pending_join_requests(
        &self,
        actor_user_id: Uuid,
        shop_id: Uuid,
    ) -> Result<Vec<PendingShopJoinRequestRecord>, AppError> {
        self.ensure_projection_current(shop_id).await?;
        self.repository
            .list_pending_join_requests(shop_id, actor_user_id)
            .await
            .map_err(Into::into)
    }

    pub async fn list_for_user(&self, user_id: Uuid) -> Result<Vec<ShopSummaryRecord>, AppError> {
        self.repository
            .list_for_user(user_id)
            .await
            .map_err(Into::into)
    }
}
