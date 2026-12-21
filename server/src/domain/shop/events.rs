use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShopBranchSnapshot {
    pub branch_id: Uuid,
    pub location_id: Uuid,
    pub display_name: String,
    pub address: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
    pub is_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShopBranchAssignmentEndKind {
    Voluntary,
    RemovedByShop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormerOwnerRole {
    Barber,
    Manager,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShopOwnershipTransferStatus {
    PendingAcceptance,
    Accepted,
    Rejected,
    Withdrawn,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopOwnershipTransferSnapshot {
    pub transfer_id: Uuid,
    pub from_membership_id: Uuid,
    pub proposed_owner_membership_id: Uuid,
    pub previous_owner_user_id: Uuid,
    pub proposed_owner_user_id: Uuid,
    pub previous_owner_role: FormerOwnerRole,
    pub status: ShopOwnershipTransferStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShopStatusBeforeClosure {
    Draft,
    Published,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShopMembershipTerminationKind {
    RemovedByShop,
    VoluntaryLeave,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ShopEvent {
    ShopPublished {
        actor_user_id: Uuid,
        published_at: DateTime<Utc>,
    },
    ShopPublicVisibilityChanged {
        actor_user_id: Uuid,
        enabled: bool,
        changed_at: DateTime<Utc>,
    },
    ShopClosed {
        actor_user_id: Uuid,
        previous_status: ShopStatusBeforeClosure,
        closed_at: DateTime<Utc>,
    },
    ShopReopened {
        actor_user_id: Uuid,
        restored_status: ShopStatusBeforeClosure,
        reopened_at: DateTime<Utc>,
    },
    ShopCreated {
        shop_id: Uuid,
        owner_user_id: Uuid,
        owner_membership_id: Uuid,
        name: String,
        description: Option<String>,
        first_branch: ShopBranchSnapshot,
        created_at: DateTime<Utc>,
    },
    ShopBranchAdded {
        shop_id: Uuid,
        branch: ShopBranchSnapshot,
        actor_user_id: Uuid,
        created_at: DateTime<Utc>,
    },
    ShopBranchDeactivated {
        branch_id: Uuid,
        actor_user_id: Uuid,
        #[serde(default)]
        cancelled_assignment_ids: Vec<Uuid>,
        changed_at: DateTime<Utc>,
    },
    ShopBranchReactivated {
        branch_id: Uuid,
        actor_user_id: Uuid,
        changed_at: DateTime<Utc>,
    },
    ShopBranchAssignmentRequested {
        assignment_id: Uuid,
        membership_id: Uuid,
        branch_id: Uuid,
        requested_by_user_id: Uuid,
        requested_at: DateTime<Utc>,
    },
    ShopBranchAssignmentApproved {
        assignment_id: Uuid,
        membership_id: Uuid,
        branch_id: Uuid,
        member_user_id: Uuid,
        actor_user_id: Uuid,
        decided_at: DateTime<Utc>,
    },
    ShopBranchAssignmentRejected {
        assignment_id: Uuid,
        membership_id: Uuid,
        branch_id: Uuid,
        member_user_id: Uuid,
        actor_user_id: Uuid,
        decided_at: DateTime<Utc>,
    },
    ShopBranchAssignmentWithdrawn {
        assignment_id: Uuid,
        membership_id: Uuid,
        branch_id: Uuid,
        member_user_id: Uuid,
        withdrawn_at: DateTime<Utc>,
    },
    ShopBranchAssignmentEnded {
        assignment_id: Uuid,
        membership_id: Uuid,
        branch_id: Uuid,
        member_user_id: Uuid,
        actor_user_id: Uuid,
        kind: ShopBranchAssignmentEndKind,
        ended_at: DateTime<Utc>,
    },
    ShopJoinRequestSubmitted {
        membership_id: Uuid,
        applicant_user_id: Uuid,
        submitted_at: DateTime<Utc>,
    },
    ShopJoinRequestApproved {
        membership_id: Uuid,
        applicant_user_id: Uuid,
        actor_user_id: Uuid,
        decided_at: DateTime<Utc>,
    },
    ShopJoinRequestRejected {
        membership_id: Uuid,
        applicant_user_id: Uuid,
        actor_user_id: Uuid,
        decided_at: DateTime<Utc>,
    },
    ShopJoinRequestWithdrawn {
        membership_id: Uuid,
        applicant_user_id: Uuid,
        withdrawn_at: DateTime<Utc>,
    },
    ShopBarberInvited {
        membership_id: Uuid,
        invited_user_id: Uuid,
        invited_by_user_id: Uuid,
        invited_at: DateTime<Utc>,
    },
    ShopInvitationAccepted {
        membership_id: Uuid,
        invited_user_id: Uuid,
        accepted_at: DateTime<Utc>,
    },
    ShopInvitationDeclined {
        membership_id: Uuid,
        invited_user_id: Uuid,
        declined_at: DateTime<Utc>,
    },
    ShopManagerInvited {
        manager_grant_id: Uuid,
        membership_id: Uuid,
        manager_user_id: Uuid,
        invited_by_user_id: Uuid,
        invited_at: DateTime<Utc>,
    },
    ShopManagerInvitationAccepted {
        manager_grant_id: Uuid,
        membership_id: Uuid,
        manager_user_id: Uuid,
        accepted_at: DateTime<Utc>,
    },
    ShopManagerInvitationDeclined {
        manager_grant_id: Uuid,
        membership_id: Uuid,
        manager_user_id: Uuid,
        declined_at: DateTime<Utc>,
    },
    ShopManagerInvitationCancelled {
        manager_grant_id: Uuid,
        membership_id: Uuid,
        manager_user_id: Uuid,
        cancelled_by_user_id: Uuid,
        cancelled_at: DateTime<Utc>,
    },
    ShopManagerGrantRevoked {
        manager_grant_id: Uuid,
        membership_id: Uuid,
        manager_user_id: Uuid,
        revoked_by_user_id: Uuid,
        revoked_at: DateTime<Utc>,
    },
    ShopOwnershipTransferProposed {
        transfer_id: Uuid,
        from_membership_id: Uuid,
        proposed_owner_membership_id: Uuid,
        previous_owner_user_id: Uuid,
        proposed_owner_user_id: Uuid,
        previous_owner_role: FormerOwnerRole,
        proposed_at: DateTime<Utc>,
    },
    ShopOwnershipTransferAccepted {
        transfer_id: Uuid,
        from_membership_id: Uuid,
        proposed_owner_membership_id: Uuid,
        previous_owner_user_id: Uuid,
        proposed_owner_user_id: Uuid,
        previous_owner_role: FormerOwnerRole,
        previous_owner_manager_grant_id: Option<Uuid>,
        accepted_at: DateTime<Utc>,
    },
    ShopOwnershipTransferRejected {
        transfer_id: Uuid,
        proposed_owner_user_id: Uuid,
        rejected_at: DateTime<Utc>,
    },
    ShopOwnershipTransferWithdrawn {
        transfer_id: Uuid,
        previous_owner_user_id: Uuid,
        withdrawn_at: DateTime<Utc>,
    },
    ShopMembershipTerminated {
        membership_id: Uuid,
        member_user_id: Uuid,
        actor_user_id: Uuid,
        kind: ShopMembershipTerminationKind,
        cancelled_manager_grant_ids: Vec<Uuid>,
        revoked_manager_grant_ids: Vec<Uuid>,
        #[serde(default)]
        cancelled_ownership_transfer_ids: Vec<Uuid>,
        #[serde(default)]
        cancelled_branch_assignment_ids: Vec<Uuid>,
        #[serde(default)]
        ended_branch_assignment_ids: Vec<Uuid>,
        terminated_at: DateTime<Utc>,
    },
}

impl cqrs_es::DomainEvent for ShopEvent {
    fn event_type(&self) -> String {
        match self {
            Self::ShopPublished { .. } => "ShopPublished",
            Self::ShopPublicVisibilityChanged { .. } => "ShopPublicVisibilityChanged",
            Self::ShopClosed { .. } => "ShopClosed",
            Self::ShopReopened { .. } => "ShopReopened",
            Self::ShopCreated { .. } => "ShopCreated",
            Self::ShopBranchAdded { .. } => "ShopBranchAdded",
            Self::ShopBranchDeactivated { .. } => "ShopBranchDeactivated",
            Self::ShopBranchReactivated { .. } => "ShopBranchReactivated",
            Self::ShopBranchAssignmentRequested { .. } => "ShopBranchAssignmentRequested",
            Self::ShopBranchAssignmentApproved { .. } => "ShopBranchAssignmentApproved",
            Self::ShopBranchAssignmentRejected { .. } => "ShopBranchAssignmentRejected",
            Self::ShopBranchAssignmentWithdrawn { .. } => "ShopBranchAssignmentWithdrawn",
            Self::ShopBranchAssignmentEnded { .. } => "ShopBranchAssignmentEnded",
            Self::ShopJoinRequestSubmitted { .. } => "ShopJoinRequestSubmitted",
            Self::ShopJoinRequestApproved { .. } => "ShopJoinRequestApproved",
            Self::ShopJoinRequestRejected { .. } => "ShopJoinRequestRejected",
            Self::ShopJoinRequestWithdrawn { .. } => "ShopJoinRequestWithdrawn",
            Self::ShopBarberInvited { .. } => "ShopBarberInvited",
            Self::ShopInvitationAccepted { .. } => "ShopInvitationAccepted",
            Self::ShopInvitationDeclined { .. } => "ShopInvitationDeclined",
            Self::ShopManagerInvited { .. } => "ShopManagerInvited",
            Self::ShopManagerInvitationAccepted { .. } => "ShopManagerInvitationAccepted",
            Self::ShopManagerInvitationDeclined { .. } => "ShopManagerInvitationDeclined",
            Self::ShopManagerInvitationCancelled { .. } => "ShopManagerInvitationCancelled",
            Self::ShopManagerGrantRevoked { .. } => "ShopManagerGrantRevoked",
            Self::ShopMembershipTerminated { .. } => "ShopMembershipTerminated",
            Self::ShopOwnershipTransferProposed { .. } => "ShopOwnershipTransferProposed",
            Self::ShopOwnershipTransferAccepted { .. } => "ShopOwnershipTransferAccepted",
            Self::ShopOwnershipTransferRejected { .. } => "ShopOwnershipTransferRejected",
            Self::ShopOwnershipTransferWithdrawn { .. } => "ShopOwnershipTransferWithdrawn",
        }
        .to_string()
    }

    fn event_version(&self) -> String {
        "1.0".to_string()
    }
}
