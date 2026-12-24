use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum UserDomainError {
    // -------------------------------------------------------------------------
    // UserAccount Errors
    // -------------------------------------------------------------------------
    #[error("User account already exists")]
    AlreadyExists,

    #[error("User email cannot be empty or invalid")]
    InvalidEmail,

    #[error("User account not found")]
    UserNotFound,

    #[error("User email is already verified")]
    AlreadyVerified,

    #[error("User email must be verified before performing this action")]
    UserNotVerified,

    #[error("Requested profile already exists on this account")]
    ProfileAlreadyExists,

    // -------------------------------------------------------------------------
    // BarberProfile Errors
    // -------------------------------------------------------------------------
    #[error("Target profile is not registered as a barber")]
    NotABarber,

    // -------------------------------------------------------------------------
    // Infrastructure & Generic Domain Invariants
    // -------------------------------------------------------------------------
    #[error("Aggregate reached an invalid internal state")]
    InvalidState,
}

#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum ClientDomainError {
    #[error("Client profile is already initialized")]
    AlreadyInitialized,

    #[error("Client profile must be initialized before onboarding")]
    ProfileNotInitialized,

    #[error("Client onboarding has already been completed")]
    AlreadyOnboarded,

    #[error("Cannot follow your own profile")]
    CannotFollowSelf,

    #[error("Already following this barber")]
    AlreadyFollowing,

    #[error("Aggregate reached an invalid internal state")]
    InvalidState,
    #[error("Invalid avatar URL provided")]
    InvalidAvatarUrl,
}

#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum BarberDomainError {
    #[error("Barber display name is required")]
    InvalidDisplayName,

    #[error("At least one unique active specialty is required")]
    InvalidSpecialties,

    #[error("Barber profile is already initialized")]
    AlreadyInitialized,

    #[error("Mobile service areas must contain unique, non-nil area IDs")]
    InvalidMobileServiceAreas,

    #[error("Barber profile must be initialized before onboarding")]
    ProfileNotInitialized,

    #[error("Barber onboarding has already been completed")]
    AlreadyOnboarded,

    #[error("Cannot follow your own profile")]
    CannotFollowSelf,

    #[error("Already following this barber")]
    AlreadyFollowing,

    #[error("Aggregate reached an invalid internal state")]
    InvalidState,
    #[error("Invalid avatar URL provided")]
    InvalidAvatarUrl,
}

#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum ShopDomainError {
    #[error("Shop already exists")]
    ShopAlreadyExists,
    #[error("Shop was not found")]
    ShopNotFound,
    #[error("Shop name is required")]
    InvalidShopName,
    #[error("Branch display name is required")]
    InvalidBranchName,
    #[error("Branch location must be explicitly confirmed")]
    LocationNotConfirmed,
    #[error("Branch coordinates must be valid WGS84 values")]
    InvalidCoordinates,
    #[error("The actor is not authorized to manage this shop")]
    Forbidden,
    #[error("A branch with this display name already exists in the shop")]
    BranchNameAlreadyExists,
    #[error("Branch was not found")]
    BranchNotFound,
    #[error("Branch is not active")]
    BranchNotActive,
    #[error("A branch assignment is already pending or active for this member")]
    BranchAssignmentAlreadyCurrent,
    #[error("Branch assignment ID already exists")]
    BranchAssignmentAlreadyExists,
    #[error("Branch assignment was not found")]
    BranchAssignmentNotFound,
    #[error("Branch assignment is no longer pending")]
    BranchAssignmentNotPending,
    #[error("Branch assignment is not active")]
    BranchAssignmentNotActive,
    #[error("A closed shop cannot be modified")]
    ShopClosed,
    #[error("A shop can only be reopened after it has been closed")]
    ShopNotClosed,
    #[error("Aggregate reached an invalid internal state")]
    InvalidState,
    #[error("Membership already exists")]
    MembershipAlreadyExists,
    #[error("The user is already an active member of this shop")]
    MembershipAlreadyActive,
    #[error("The user already has a pending membership request or invitation")]
    MembershipAlreadyPending,
    #[error("Membership request was not found")]
    MembershipRequestNotFound,
    #[error("Membership request is no longer pending")]
    MembershipRequestNotPending,
    #[error("Membership invitation was not found")]
    MembershipInvitationNotFound,
    #[error("Membership invitation is no longer pending")]
    MembershipInvitationNotPending,
    #[error("Manager permission requires an active barber membership")]
    ManagerMembershipNotEligible,
    #[error("The membership already has a pending or active manager grant")]
    ManagerGrantAlreadyCurrent,
    #[error("Manager grant ID already exists")]
    ManagerGrantAlreadyExists,
    #[error("Manager invitation was not found")]
    ManagerInvitationNotFound,
    #[error("Manager invitation is no longer pending")]
    ManagerInvitationNotPending,
    #[error("Manager grant was not found")]
    ManagerGrantNotFound,
    #[error("Manager grant is not active")]
    ManagerGrantNotActive,
    #[error("Membership was not found")]
    MembershipNotFound,
    #[error("Membership is not active")]
    MembershipNotActive,
    #[error("The shop owner cannot be removed as a member")]
    CannotTerminateOwner,
    #[error("A manager cannot terminate another manager's membership")]
    CannotTerminateManager,
    #[error("Shop ownership must be transferred before the owner can leave")]
    OwnerMustTransferBeforeLeaving,
    #[error("A shop ownership transfer is already pending")]
    OwnershipTransferAlreadyPending,
    #[error("The proposed owner must be an active barber member")]
    OwnershipTransferTargetNotEligible,
    #[error("Ownership transfer ID already exists")]
    OwnershipTransferAlreadyExists,
    #[error("Ownership transfer was not found")]
    OwnershipTransferNotFound,
    #[error("Ownership transfer is no longer pending")]
    OwnershipTransferNotPending,
}
