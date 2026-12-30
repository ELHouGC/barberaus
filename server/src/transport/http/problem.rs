// transport/http/problem.rs
use crate::domain::errors::ClientDomainError;
use crate::{
    application::error::*,
    domain::errors::{BarberDomainError, ShopDomainError, UserDomainError},
};
use axum::{
    Json,
    http::{HeaderValue, StatusCode as S, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use uuid::Uuid;

struct Spec {
    status: S,
    code: &'static str,
    title: &'static str,
}
const fn spec(status: S, code: &'static str, title: &'static str) -> Spec {
    Spec {
        status,
        code,
        title,
    }
}

fn classify(err: &AppError) -> Spec {
    match err {
        AppError::Auth(a) => match a {
            AuthError::MissingToken => {
                spec(S::UNAUTHORIZED, "MISSING_TOKEN", "Authentication required")
            }
            AuthError::InvalidToken => spec(
                S::UNAUTHORIZED,
                "INVALID_TOKEN",
                "Invalid authentication token",
            ),
            AuthError::TokenExpired => spec(S::UNAUTHORIZED, "TOKEN_EXPIRED", "Session expired"),
            AuthError::InvalidCredentials => spec(
                S::UNAUTHORIZED,
                "INVALID_CREDENTIALS",
                "Invalid email or password",
            ),
            AuthError::AccountNotVerified { .. } => {
                spec(S::FORBIDDEN, "ACCOUNT_NOT_VERIFIED", "Account not verified")
            }
        },
        AppError::Access(a) => match a {
            AccessError::Forbidden => spec(S::FORBIDDEN, "FORBIDDEN", "Action not allowed"),
            AccessError::TenantContextRequired => spec(
                S::BAD_REQUEST,
                "TENANT_CONTEXT_REQUIRED",
                "Tenant context required",
            ),
            AccessError::MembershipNotFound => {
                spec(S::FORBIDDEN, "MEMBERSHIP_NOT_FOUND", "No active membership")
            }
        },
        AppError::Verification(v) => match v {
            VerificationError::InvalidToken => spec(
                S::BAD_REQUEST,
                "INVALID_VERIFICATION_TOKEN",
                "Invalid verification token",
            ),
            VerificationError::Expired => spec(
                S::BAD_REQUEST,
                "VERIFICATION_TOKEN_EXPIRED",
                "Verification token expired",
            ),
        },
        AppError::Validation(_) => spec(S::UNPROCESSABLE_ENTITY, "INVALID_INPUT", "Invalid input"),
        AppError::ClientProfile(d) => client_profile(d),
        AppError::BarberProfile(d) => barber_profile(d),
        AppError::Shop(d) => shop(d),
        AppError::User(d) => user(d),
        AppError::NotFound(Resource::Location) => {
            spec(S::NOT_FOUND, "LOCATION_NOT_FOUND", "Location not found")
        }
        AppError::NotFound(Resource::BarberProfile) => spec(
            S::NOT_FOUND,
            "BARBER_PROFILE_NOT_FOUND",
            "Barber profile not found",
        ),
        AppError::NotFound(Resource::Notification) => spec(
            S::NOT_FOUND,
            "NOTIFICATION_NOT_FOUND",
            "Notification not found",
        ),
        AppError::NotFound(_) => spec(S::NOT_FOUND, "USER_NOT_FOUND", "User not found"),
        AppError::Conflict(k) => match k {
            ConflictKind::EmailExists => {
                spec(S::CONFLICT, "EMAIL_EXISTS", "Email already registered")
            }
            ConflictKind::AccountAlreadyVerified => spec(
                S::CONFLICT,
                "ACCOUNT_ALREADY_VERIFIED",
                "Account already verified",
            ),
            ConflictKind::AvatarAssetPendingDeletion => spec(
                S::CONFLICT,
                "AVATAR_ASSET_PENDING_DELETION",
                "Avatar asset is no longer available",
            ),
            ConflictKind::IdempotencyKeyReused => spec(
                S::CONFLICT,
                "IDEMPOTENCY_KEY_REUSED",
                "Idempotency key was already used for a different request",
            ),
            ConflictKind::AccountOwnsShop => spec(
                S::CONFLICT,
                "ACCOUNT_OWNS_SHOP",
                "Transfer shop ownership before deleting this account",
            ),
            ConflictKind::AccountDeletionCleanupPending => spec(
                S::CONFLICT,
                "ACCOUNT_DELETION_CLEANUP_PENDING",
                "Account deletion cleanup is still in progress; retry the request",
            ),
        },
        AppError::ConcurrentModification => spec(
            S::CONFLICT,
            "CONCURRENT_MODIFICATION",
            "Concurrent modification",
        ),
        AppError::Unavailable {
            dependency: "email_provider",
            ..
        } => spec(
            S::SERVICE_UNAVAILABLE,
            "EMAIL_DELIVERY_UNAVAILABLE",
            "Email delivery temporarily unavailable",
        ),
        AppError::Unavailable { .. } => spec(
            S::SERVICE_UNAVAILABLE,
            "SERVICE_UNAVAILABLE",
            "Service temporarily unavailable",
        ),
        AppError::Internal(_) => spec(S::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", "Internal error"),
    }
}

fn client_profile(e: &ClientDomainError) -> Spec {
    use ClientDomainError::*;
    match e {
        AlreadyInitialized => spec(
            S::CONFLICT,
            "CLIENT_PROFILE_ALREADY_INITIALIZED",
            "Client profile already initialized",
        ),
        ProfileNotInitialized => spec(
            S::CONFLICT,
            "CLIENT_PROFILE_NOT_INITIALIZED",
            "Client profile not initialized",
        ),
        AlreadyOnboarded => spec(
            S::CONFLICT,
            "ONBOARDING_ALREADY_COMPLETED",
            "Onboarding already completed",
        ),
        CannotFollowSelf => spec(
            S::UNPROCESSABLE_ENTITY,
            "CANNOT_FOLLOW_SELF",
            "Cannot follow yourself",
        ),
        AlreadyFollowing => spec(S::CONFLICT, "ALREADY_FOLLOWING", "Already following"),
        InvalidAvatarUrl => spec(
            S::UNPROCESSABLE_ENTITY,
            "INVALID_AVATAR_URL",
            "Invalid avatar URL",
        ),
        InvalidState => spec(S::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", "Internal error"),
    }
}
fn barber_profile(e: &BarberDomainError) -> Spec {
    use BarberDomainError::*;
    match e {
        InvalidDisplayName | InvalidSpecialties => spec(
            S::UNPROCESSABLE_ENTITY,
            "INVALID_BARBER_PROFILE",
            "Invalid barber profile details",
        ),
        InvalidMobileServiceAreas => spec(
            S::UNPROCESSABLE_ENTITY,
            "INVALID_MOBILE_SERVICE_AREAS",
            "Invalid mobile service area selection",
        ),
        AlreadyInitialized => spec(
            S::CONFLICT,
            "BARBER_PROFILE_ALREADY_INITIALIZED",
            "Barber profile already initialized",
        ),
        ProfileNotInitialized => spec(
            S::CONFLICT,
            "BARBER_PROFILE_NOT_INITIALIZED",
            "Barber profile not initialized",
        ),
        AlreadyOnboarded => spec(
            S::CONFLICT,
            "ONBOARDING_ALREADY_COMPLETED",
            "Onboarding already completed",
        ),
        CannotFollowSelf => spec(
            S::UNPROCESSABLE_ENTITY,
            "CANNOT_FOLLOW_SELF",
            "Cannot follow yourself",
        ),
        AlreadyFollowing => spec(S::CONFLICT, "ALREADY_FOLLOWING", "Already following"),
        InvalidAvatarUrl => spec(
            S::UNPROCESSABLE_ENTITY,
            "INVALID_AVATAR_URL",
            "Invalid avatar URL",
        ),
        InvalidState => spec(S::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", "Internal error"),
    }
}

fn shop(e: &ShopDomainError) -> Spec {
    use ShopDomainError::*;
    match e {
        ShopAlreadyExists => spec(S::CONFLICT, "SHOP_ALREADY_EXISTS", "Shop already exists"),
        ShopNotFound => spec(S::NOT_FOUND, "SHOP_NOT_FOUND", "Shop not found"),
        InvalidShopName => spec(
            S::UNPROCESSABLE_ENTITY,
            "INVALID_SHOP_NAME",
            "Shop name is required",
        ),
        InvalidBranchName => spec(
            S::UNPROCESSABLE_ENTITY,
            "INVALID_BRANCH_NAME",
            "Branch name is required",
        ),
        LocationNotConfirmed => spec(
            S::UNPROCESSABLE_ENTITY,
            "LOCATION_NOT_CONFIRMED",
            "Branch location must be confirmed",
        ),
        InvalidCoordinates => spec(
            S::UNPROCESSABLE_ENTITY,
            "INVALID_COORDINATES",
            "Branch coordinates are invalid",
        ),
        Forbidden => spec(S::FORBIDDEN, "FORBIDDEN", "Action not allowed"),
        BranchNameAlreadyExists => spec(
            S::CONFLICT,
            "BRANCH_NAME_ALREADY_EXISTS",
            "A branch with this name already exists",
        ),
        BranchNotFound => spec(S::NOT_FOUND, "BRANCH_NOT_FOUND", "Branch not found"),
        BranchNotActive => spec(S::CONFLICT, "BRANCH_NOT_ACTIVE", "Branch is not active"),
        BranchAssignmentAlreadyCurrent => spec(
            S::CONFLICT,
            "BRANCH_ASSIGNMENT_ALREADY_CURRENT",
            "A pending or active assignment already exists for this member and branch",
        ),
        BranchAssignmentAlreadyExists => spec(
            S::CONFLICT,
            "BRANCH_ASSIGNMENT_ALREADY_EXISTS",
            "Branch assignment ID already exists",
        ),
        BranchAssignmentNotFound => spec(
            S::NOT_FOUND,
            "BRANCH_ASSIGNMENT_NOT_FOUND",
            "Branch assignment not found",
        ),
        BranchAssignmentNotPending => spec(
            S::CONFLICT,
            "BRANCH_ASSIGNMENT_NOT_PENDING",
            "Branch assignment is no longer pending",
        ),
        BranchAssignmentNotActive => spec(
            S::CONFLICT,
            "BRANCH_ASSIGNMENT_NOT_ACTIVE",
            "Branch assignment is not active",
        ),
        ShopClosed => spec(
            S::CONFLICT,
            "SHOP_CLOSED",
            "Shop is closed and this operation is unavailable",
        ),
        ShopNotClosed => spec(S::CONFLICT, "SHOP_NOT_CLOSED", "Shop is not closed"),
        InvalidState => spec(S::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", "Internal error"),
        MembershipAlreadyExists => spec(
            S::CONFLICT,
            "MEMBERSHIP_ALREADY_EXISTS",
            "Membership record already exists",
        ),
        MembershipAlreadyActive => spec(
            S::CONFLICT,
            "MEMBERSHIP_ALREADY_ACTIVE",
            "You are already a member of this shop",
        ),
        MembershipAlreadyPending => spec(
            S::CONFLICT,
            "MEMBERSHIP_ALREADY_PENDING",
            "A membership request or invitation is already pending",
        ),
        MembershipRequestNotFound => spec(
            S::NOT_FOUND,
            "MEMBERSHIP_REQUEST_NOT_FOUND",
            "Membership request not found",
        ),
        MembershipRequestNotPending => spec(
            S::CONFLICT,
            "MEMBERSHIP_REQUEST_NOT_PENDING",
            "Membership request is no longer pending",
        ),
        MembershipInvitationNotFound => spec(
            S::NOT_FOUND,
            "MEMBERSHIP_INVITATION_NOT_FOUND",
            "Membership invitation not found",
        ),
        MembershipInvitationNotPending => spec(
            S::CONFLICT,
            "MEMBERSHIP_INVITATION_NOT_PENDING",
            "Membership invitation is no longer pending",
        ),
        ManagerMembershipNotEligible => spec(
            S::CONFLICT,
            "MANAGER_MEMBERSHIP_NOT_ELIGIBLE",
            "Manager permission requires an active barber membership",
        ),
        ManagerGrantAlreadyCurrent => spec(
            S::CONFLICT,
            "MANAGER_GRANT_ALREADY_CURRENT",
            "The member already has pending or active manager permission",
        ),
        ManagerGrantAlreadyExists => spec(
            S::CONFLICT,
            "MANAGER_GRANT_ALREADY_EXISTS",
            "Manager grant ID already exists",
        ),
        ManagerInvitationNotFound => spec(
            S::NOT_FOUND,
            "MANAGER_INVITATION_NOT_FOUND",
            "Manager invitation not found",
        ),
        ManagerInvitationNotPending => spec(
            S::CONFLICT,
            "MANAGER_INVITATION_NOT_PENDING",
            "Manager invitation is no longer pending",
        ),
        ManagerGrantNotFound => spec(
            S::NOT_FOUND,
            "MANAGER_GRANT_NOT_FOUND",
            "Manager grant not found",
        ),
        ManagerGrantNotActive => spec(
            S::CONFLICT,
            "MANAGER_GRANT_NOT_ACTIVE",
            "Manager grant is not active",
        ),
        MembershipNotFound => spec(
            S::NOT_FOUND,
            "SHOP_MEMBERSHIP_NOT_FOUND",
            "Shop membership not found",
        ),
        MembershipNotActive => spec(
            S::CONFLICT,
            "SHOP_MEMBERSHIP_NOT_ACTIVE",
            "Shop membership is not active",
        ),
        CannotTerminateOwner => spec(
            S::CONFLICT,
            "CANNOT_TERMINATE_SHOP_OWNER",
            "The shop owner cannot be removed as a member",
        ),
        CannotTerminateManager => spec(
            S::FORBIDDEN,
            "CANNOT_TERMINATE_MANAGER",
            "A manager cannot terminate another manager's membership",
        ),
        OwnerMustTransferBeforeLeaving => spec(
            S::CONFLICT,
            "OWNER_MUST_TRANSFER_BEFORE_LEAVING",
            "Transfer shop ownership before leaving the shop",
        ),
        OwnershipTransferAlreadyPending => spec(
            S::CONFLICT,
            "OWNERSHIP_TRANSFER_ALREADY_PENDING",
            "An ownership transfer is already pending",
        ),
        OwnershipTransferTargetNotEligible => spec(
            S::CONFLICT,
            "OWNERSHIP_TRANSFER_TARGET_NOT_ELIGIBLE",
            "The proposed owner must be an active barber member",
        ),
        OwnershipTransferAlreadyExists => spec(
            S::CONFLICT,
            "OWNERSHIP_TRANSFER_ALREADY_EXISTS",
            "Ownership transfer ID already exists",
        ),
        OwnershipTransferNotFound => spec(
            S::NOT_FOUND,
            "OWNERSHIP_TRANSFER_NOT_FOUND",
            "Ownership transfer was not found",
        ),
        OwnershipTransferNotPending => spec(
            S::CONFLICT,
            "OWNERSHIP_TRANSFER_NOT_PENDING",
            "Ownership transfer is no longer pending",
        ),
    }
}

fn user(e: &UserDomainError) -> Spec {
    use UserDomainError::*;
    match e {
        UserNotFound => spec(S::NOT_FOUND, "USER_NOT_FOUND", "User not found"),
        InvalidEmail => spec(S::UNPROCESSABLE_ENTITY, "INVALID_EMAIL", "Invalid email"),
        InvalidState => spec(S::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", "Internal error"),
        AlreadyExists => spec(S::CONFLICT, "USER_ALREADY_EXISTS", "User already exists"),
        AlreadyVerified => spec(
            S::CONFLICT,
            "USER_ALREADY_VERIFIED",
            "User already verified",
        ),
        UserNotVerified => spec(S::FORBIDDEN, "USER_NOT_VERIFIED", "User not verified"),
        ProfileAlreadyExists => spec(
            S::CONFLICT,
            "PROFILE_ALREADY_EXISTS",
            "Profile already exists",
        ),
        NotABarber => spec(
            S::UNPROCESSABLE_ENTITY,
            "NOT_A_BARBER",
            "Target profile is not a barber",
        ),
    }
}

#[derive(Serialize)]
struct Problem {
    #[serde(rename = "type")]
    type_: String,
    title: &'static str,
    status: u16,
    code: &'static str,
    i18n_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    user_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    errors: Vec<Violation>,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let Spec {
            status,
            code,
            title,
        } = classify(&self);

        // Log once, here. Level follows the status class, so the policy lives in one rule.
        if status.is_server_error() {
            tracing::error!(code, error = ?self, "request failed");
        } else {
            tracing::debug!(code, "request rejected");
        }

        let (user_id, errors) = match self {
            AppError::Auth(AuthError::AccountNotVerified { user_id }) => (Some(user_id), vec![]),
            AppError::Validation(v) => (None, v),
            _ => (None, vec![]),
        };

        let slug = code.to_ascii_lowercase();
        let body = Problem {
            type_: format!("urn:barberapp:problem:{}", slug.replace('_', "-")),
            title,
            status: status.as_u16(),
            code,
            i18n_key: format!("errors.server.{slug}"),
            user_id,
            errors,
        };

        let mut res = (
            status,
            [(header::CONTENT_TYPE, "application/problem+json")],
            Json(body),
        )
            .into_response();
        if status == S::UNAUTHORIZED {
            res.headers_mut()
                .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        }
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_mobile_service_area_selection_has_a_specific_public_problem_code() {
        let error = AppError::BarberProfile(BarberDomainError::InvalidMobileServiceAreas);
        let spec = classify(&error);

        assert_eq!(spec.status, S::UNPROCESSABLE_ENTITY);
        assert_eq!(spec.code, "INVALID_MOBILE_SERVICE_AREAS");
    }

    #[test]
    fn shop_domain_errors_have_specific_public_problem_codes() {
        let invalid_location = AppError::Shop(ShopDomainError::LocationNotConfirmed);
        let conflict = AppError::Shop(ShopDomainError::BranchNameAlreadyExists);
        let forbidden = AppError::Shop(ShopDomainError::Forbidden);

        assert_eq!(classify(&invalid_location).status, S::UNPROCESSABLE_ENTITY);
        assert_eq!(classify(&invalid_location).code, "LOCATION_NOT_CONFIRMED");
        assert_eq!(classify(&conflict).status, S::CONFLICT);
        assert_eq!(classify(&conflict).code, "BRANCH_NAME_ALREADY_EXISTS");
        assert_eq!(classify(&forbidden).status, S::FORBIDDEN);
        assert_eq!(classify(&forbidden).code, "FORBIDDEN");
    }

    #[test]
    fn shop_membership_errors_have_specific_public_problem_codes() {
        let already_active = AppError::Shop(ShopDomainError::MembershipAlreadyActive);
        let not_pending = AppError::Shop(ShopDomainError::MembershipRequestNotPending);
        let missing = AppError::Shop(ShopDomainError::MembershipRequestNotFound);
        let membership_missing = AppError::Shop(ShopDomainError::MembershipNotFound);
        let membership_inactive = AppError::Shop(ShopDomainError::MembershipNotActive);
        let cannot_terminate_owner = AppError::Shop(ShopDomainError::CannotTerminateOwner);
        let cannot_terminate_manager = AppError::Shop(ShopDomainError::CannotTerminateManager);
        let owner_must_transfer = AppError::Shop(ShopDomainError::OwnerMustTransferBeforeLeaving);

        assert_eq!(classify(&already_active).status, S::CONFLICT);
        assert_eq!(classify(&already_active).code, "MEMBERSHIP_ALREADY_ACTIVE");
        assert_eq!(classify(&not_pending).status, S::CONFLICT);
        assert_eq!(
            classify(&not_pending).code,
            "MEMBERSHIP_REQUEST_NOT_PENDING"
        );
        assert_eq!(classify(&missing).status, S::NOT_FOUND);
        assert_eq!(classify(&missing).code, "MEMBERSHIP_REQUEST_NOT_FOUND");
        assert_eq!(classify(&membership_missing).status, S::NOT_FOUND);
        assert_eq!(
            classify(&membership_missing).code,
            "SHOP_MEMBERSHIP_NOT_FOUND"
        );
        assert_eq!(classify(&membership_inactive).status, S::CONFLICT);
        assert_eq!(
            classify(&membership_inactive).code,
            "SHOP_MEMBERSHIP_NOT_ACTIVE"
        );
        assert_eq!(classify(&cannot_terminate_owner).status, S::CONFLICT);
        assert_eq!(
            classify(&cannot_terminate_owner).code,
            "CANNOT_TERMINATE_SHOP_OWNER"
        );
        assert_eq!(classify(&cannot_terminate_manager).status, S::FORBIDDEN);
        assert_eq!(
            classify(&cannot_terminate_manager).code,
            "CANNOT_TERMINATE_MANAGER"
        );
        assert_eq!(classify(&owner_must_transfer).status, S::CONFLICT);
        assert_eq!(
            classify(&owner_must_transfer).code,
            "OWNER_MUST_TRANSFER_BEFORE_LEAVING"
        );
    }

    #[test]
    fn shop_invitation_errors_have_specific_public_problem_codes() {
        let missing = AppError::Shop(ShopDomainError::MembershipInvitationNotFound);
        let not_pending = AppError::Shop(ShopDomainError::MembershipInvitationNotPending);
        let missing_barber = AppError::NotFound(Resource::BarberProfile);

        assert_eq!(classify(&missing).status, S::NOT_FOUND);
        assert_eq!(classify(&missing).code, "MEMBERSHIP_INVITATION_NOT_FOUND");
        assert_eq!(classify(&not_pending).status, S::CONFLICT);
        assert_eq!(
            classify(&not_pending).code,
            "MEMBERSHIP_INVITATION_NOT_PENDING"
        );
        assert_eq!(classify(&missing_barber).status, S::NOT_FOUND);
        assert_eq!(classify(&missing_barber).code, "BARBER_PROFILE_NOT_FOUND");
    }

    #[test]
    fn manager_grant_errors_have_specific_public_problem_codes() {
        let not_eligible = AppError::Shop(ShopDomainError::ManagerMembershipNotEligible);
        let already_current = AppError::Shop(ShopDomainError::ManagerGrantAlreadyCurrent);
        let invitation_missing = AppError::Shop(ShopDomainError::ManagerInvitationNotFound);
        let grant_missing = AppError::Shop(ShopDomainError::ManagerGrantNotFound);
        let not_pending = AppError::Shop(ShopDomainError::ManagerInvitationNotPending);
        let not_active = AppError::Shop(ShopDomainError::ManagerGrantNotActive);

        assert_eq!(classify(&not_eligible).status, S::CONFLICT);
        assert_eq!(
            classify(&not_eligible).code,
            "MANAGER_MEMBERSHIP_NOT_ELIGIBLE"
        );
        assert_eq!(classify(&already_current).status, S::CONFLICT);
        assert_eq!(
            classify(&already_current).code,
            "MANAGER_GRANT_ALREADY_CURRENT"
        );
        assert_eq!(classify(&invitation_missing).status, S::NOT_FOUND);
        assert_eq!(
            classify(&invitation_missing).code,
            "MANAGER_INVITATION_NOT_FOUND"
        );
        assert_eq!(classify(&grant_missing).status, S::NOT_FOUND);
        assert_eq!(classify(&grant_missing).code, "MANAGER_GRANT_NOT_FOUND");
        assert_eq!(classify(&not_pending).status, S::CONFLICT);
        assert_eq!(
            classify(&not_pending).code,
            "MANAGER_INVITATION_NOT_PENDING"
        );
        assert_eq!(classify(&not_active).status, S::CONFLICT);
        assert_eq!(classify(&not_active).code, "MANAGER_GRANT_NOT_ACTIVE");
    }

    #[test]
    fn missing_notification_has_a_non_disclosing_not_found_problem() {
        let error = AppError::NotFound(Resource::Notification);
        let spec = classify(&error);

        assert_eq!(spec.status, S::NOT_FOUND);
        assert_eq!(spec.code, "NOTIFICATION_NOT_FOUND");
    }

    #[test]
    fn email_provider_outage_has_a_specific_public_error_code() {
        let error = AppError::unavailable(
            "email_provider",
            std::io::Error::new(std::io::ErrorKind::Other, "provider unavailable"),
        );

        let spec = classify(&error);
        assert_eq!(spec.status, S::SERVICE_UNAVAILABLE);
        assert_eq!(spec.code, "EMAIL_DELIVERY_UNAVAILABLE");
    }

    #[test]
    fn avatar_asset_pending_deletion_is_a_conflict() {
        let error = AppError::Conflict(ConflictKind::AvatarAssetPendingDeletion);
        let spec = classify(&error);

        assert_eq!(spec.status, S::CONFLICT);
        assert_eq!(spec.code, "AVATAR_ASSET_PENDING_DELETION");
    }

    #[test]
    fn reused_shop_idempotency_key_is_a_conflict() {
        let error = AppError::Conflict(ConflictKind::IdempotencyKeyReused);
        let spec = classify(&error);

        assert_eq!(spec.status, S::CONFLICT);
        assert_eq!(spec.code, "IDEMPOTENCY_KEY_REUSED");
    }

    #[test]
    fn other_unavailable_dependencies_keep_the_generic_public_error_code() {
        let error = AppError::unavailable(
            "database",
            std::io::Error::new(std::io::ErrorKind::Other, "database unavailable"),
        );

        let spec = classify(&error);
        assert_eq!(spec.status, S::SERVICE_UNAVAILABLE);
        assert_eq!(spec.code, "SERVICE_UNAVAILABLE");
    }
}
