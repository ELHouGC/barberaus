use axum::{
    Json,
    extract::{Path, State, rejection::JsonRejection},
    http::HeaderMap,
};

use crate::{
    application::error::{AppError, Violation},
    state::AppState,
    transport::{
        dto::shop::{
            BranchAssignmentCreatedResponse, BranchCreatedResponse, CreateShopBranchRequest,
            CreateShopRequest, InviteShopBarberRequest, InviteShopManagerRequest,
            MembershipRequestResponse, OwnershipTransferResponse, PendingShopInvitationResponse,
            PendingShopJoinRequestResponse, PendingShopManagerInvitationResponse,
            PendingShopOwnershipTransferResponse, ProposeOwnershipTransferRequest,
            SetShopVisibilityRequest, ShopBranchAssignmentResponse, ShopCreatedResponse,
            ShopInvitationResponse, ShopManagerGrantResponse, ShopManagerInvitationResponse,
            ShopMemberResponse, ShopSummaryResponse,
        },
        http::extractors::auth_context::BarberAuthContext,
        response::ApiResponse,
    },
};

pub async fn request_shop_branch_assignment(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, branch_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<BranchAssignmentCreatedResponse>>, AppError> {
    let assignment = state
        .shop_app
        .request_branch_assignment(auth.user_id(), shop_id, branch_id)
        .await?;

    Ok(Json(ApiResponse::success(assignment.into())))
}

pub async fn list_shop_branch_assignments(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path(shop_id): Path<uuid::Uuid>,
) -> Result<Json<ApiResponse<Vec<ShopBranchAssignmentResponse>>>, AppError> {
    let assignments = state
        .shop_app
        .list_branch_assignments_for_manager(auth.user_id(), shop_id)
        .await?
        .into_iter()
        .map(Into::into)
        .collect();

    Ok(Json(ApiResponse::success(assignments)))
}

pub async fn list_my_shop_branch_assignments(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path(shop_id): Path<uuid::Uuid>,
) -> Result<Json<ApiResponse<Vec<ShopBranchAssignmentResponse>>>, AppError> {
    let assignments = state
        .shop_app
        .list_my_branch_assignments(auth.user_id(), shop_id)
        .await?
        .into_iter()
        .map(Into::into)
        .collect();

    Ok(Json(ApiResponse::success(assignments)))
}

pub async fn approve_shop_branch_assignment(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, assignment_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .decide_branch_assignment(auth.user_id(), shop_id, assignment_id, true)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

pub async fn reject_shop_branch_assignment(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, assignment_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .decide_branch_assignment(auth.user_id(), shop_id, assignment_id, false)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

pub async fn withdraw_shop_branch_assignment(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, assignment_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .withdraw_branch_assignment(auth.user_id(), shop_id, assignment_id)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

pub async fn end_shop_branch_assignment(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, assignment_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .end_branch_assignment(auth.user_id(), shop_id, assignment_id)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

pub async fn list_my_shops(
    State(state): State<AppState>,
    auth: BarberAuthContext,
) -> Result<Json<ApiResponse<Vec<ShopSummaryResponse>>>, AppError> {
    let shops = state
        .shop_app
        .list_for_user(auth.user_id())
        .await?
        .into_iter()
        .map(Into::into)
        .collect();

    Ok(Json(ApiResponse::success(shops)))
}

pub async fn submit_shop_join_request(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path(shop_id): Path<uuid::Uuid>,
) -> Result<Json<ApiResponse<MembershipRequestResponse>>, AppError> {
    let request = state
        .shop_app
        .request_to_join(auth.user_id(), shop_id)
        .await?;

    Ok(Json(ApiResponse::success(request.into())))
}

pub async fn list_my_shop_invitations(
    State(state): State<AppState>,
    auth: BarberAuthContext,
) -> Result<Json<ApiResponse<Vec<PendingShopInvitationResponse>>>, AppError> {
    let invitations = state
        .shop_app
        .list_pending_invitations(auth.user_id())
        .await?
        .into_iter()
        .map(Into::into)
        .collect();

    Ok(Json(ApiResponse::success(invitations)))
}

pub async fn invite_shop_barber(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path(shop_id): Path<uuid::Uuid>,
    payload: Result<Json<InviteShopBarberRequest>, JsonRejection>,
) -> Result<Json<ApiResponse<ShopInvitationResponse>>, AppError> {
    let Json(payload) = payload.map_err(|_| {
        AppError::Validation(vec![Violation {
            pointer: "/".to_string(),
            key: "validation.invalid_json",
        }])
    })?;

    let invitation = state
        .shop_app
        .invite_barber(auth.user_id(), shop_id, payload.barber_id)
        .await?;
    Ok(Json(ApiResponse::success(invitation.into())))
}

pub async fn accept_shop_invitation(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, membership_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .decide_shop_invitation(auth.user_id(), shop_id, membership_id, true)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

pub async fn decline_shop_invitation(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, membership_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .decide_shop_invitation(auth.user_id(), shop_id, membership_id, false)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

pub async fn list_my_shop_manager_invitations(
    State(state): State<AppState>,
    auth: BarberAuthContext,
) -> Result<Json<ApiResponse<Vec<PendingShopManagerInvitationResponse>>>, AppError> {
    let invitations = state
        .shop_app
        .list_pending_manager_invitations(auth.user_id())
        .await?
        .into_iter()
        .map(Into::into)
        .collect();

    Ok(Json(ApiResponse::success(invitations)))
}

pub async fn invite_shop_manager(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path(shop_id): Path<uuid::Uuid>,
    payload: Result<Json<InviteShopManagerRequest>, JsonRejection>,
) -> Result<Json<ApiResponse<ShopManagerInvitationResponse>>, AppError> {
    let Json(payload) = payload.map_err(|_| {
        AppError::Validation(vec![Violation {
            pointer: "/".to_string(),
            key: "validation.invalid_json",
        }])
    })?;

    let invitation = state
        .shop_app
        .invite_manager(auth.user_id(), shop_id, payload.barber_id)
        .await?;

    Ok(Json(ApiResponse::success(invitation.into())))
}

pub async fn accept_shop_manager_invitation(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, manager_grant_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .decide_manager_invitation(auth.user_id(), shop_id, manager_grant_id, true)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

pub async fn decline_shop_manager_invitation(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, manager_grant_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .decide_manager_invitation(auth.user_id(), shop_id, manager_grant_id, false)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

pub async fn cancel_shop_manager_invitation(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, manager_grant_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .cancel_manager_invitation(auth.user_id(), shop_id, manager_grant_id)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

pub async fn revoke_shop_manager_grant(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, manager_grant_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .revoke_manager_grant(auth.user_id(), shop_id, manager_grant_id)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

pub async fn list_shop_manager_grants(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path(shop_id): Path<uuid::Uuid>,
) -> Result<Json<ApiResponse<Vec<ShopManagerGrantResponse>>>, AppError> {
    let grants = state
        .shop_app
        .list_manager_grants(auth.user_id(), shop_id)
        .await?
        .into_iter()
        .map(Into::into)
        .collect();

    Ok(Json(ApiResponse::success(grants)))
}

pub async fn list_shop_members(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path(shop_id): Path<uuid::Uuid>,
) -> Result<Json<ApiResponse<Vec<ShopMemberResponse>>>, AppError> {
    let members = state
        .shop_app
        .list_active_members(auth.user_id(), shop_id)
        .await?
        .into_iter()
        .map(Into::into)
        .collect();

    Ok(Json(ApiResponse::success(members)))
}

pub async fn list_pending_shop_join_requests(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path(shop_id): Path<uuid::Uuid>,
) -> Result<Json<ApiResponse<Vec<PendingShopJoinRequestResponse>>>, AppError> {
    let requests = state
        .shop_app
        .list_pending_join_requests(auth.user_id(), shop_id)
        .await?
        .into_iter()
        .map(Into::into)
        .collect();

    Ok(Json(ApiResponse::success(requests)))
}

pub async fn approve_shop_join_request(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, membership_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .decide_join_request(auth.user_id(), shop_id, membership_id, true)
        .await?;

    Ok(Json(ApiResponse::success(())))
}

pub async fn reject_shop_join_request(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, membership_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .decide_join_request(auth.user_id(), shop_id, membership_id, false)
        .await?;

    Ok(Json(ApiResponse::success(())))
}

pub async fn withdraw_shop_join_request(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, membership_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .withdraw_join_request(auth.user_id(), shop_id, membership_id)
        .await?;

    Ok(Json(ApiResponse::success(())))
}

pub async fn terminate_shop_membership(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, membership_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .terminate_membership(auth.user_id(), shop_id, membership_id)
        .await?;

    Ok(Json(ApiResponse::success(())))
}

pub async fn leave_shop(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path(shop_id): Path<uuid::Uuid>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state.shop_app.leave_shop(auth.user_id(), shop_id).await?;

    Ok(Json(ApiResponse::success(())))
}

pub async fn list_my_pending_ownership_transfers(
    State(state): State<AppState>,
    auth: BarberAuthContext,
) -> Result<Json<ApiResponse<Vec<PendingShopOwnershipTransferResponse>>>, AppError> {
    let transfers = state
        .shop_app
        .list_pending_ownership_transfers(auth.user_id())
        .await?
        .into_iter()
        .map(Into::into)
        .collect();
    Ok(Json(ApiResponse::success(transfers)))
}

pub async fn propose_shop_ownership_transfer(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path(shop_id): Path<uuid::Uuid>,
    payload: Result<Json<ProposeOwnershipTransferRequest>, JsonRejection>,
) -> Result<Json<ApiResponse<OwnershipTransferResponse>>, AppError> {
    let Json(payload) = payload.map_err(|_| {
        AppError::Validation(vec![Violation {
            pointer: "/".to_string(),
            key: "validation.invalid_json",
        }])
    })?;
    let transfer_id = state
        .shop_app
        .propose_ownership_transfer(
            auth.user_id(),
            shop_id,
            payload.proposed_owner_membership_id,
            payload.previous_owner_role,
        )
        .await?;
    Ok(Json(ApiResponse::success(OwnershipTransferResponse {
        transfer_id,
        status: "pending_acceptance",
    })))
}

pub async fn accept_shop_ownership_transfer(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, transfer_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .decide_ownership_transfer(auth.user_id(), shop_id, transfer_id, true)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

pub async fn reject_shop_ownership_transfer(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, transfer_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .decide_ownership_transfer(auth.user_id(), shop_id, transfer_id, false)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

pub async fn withdraw_shop_ownership_transfer(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, transfer_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .withdraw_ownership_transfer(auth.user_id(), shop_id, transfer_id)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

pub async fn create_my_shop(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    headers: HeaderMap,
    payload: Result<Json<CreateShopRequest>, JsonRejection>,
) -> Result<Json<ApiResponse<ShopCreatedResponse>>, AppError> {
    let idempotency_key = headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| uuid::Uuid::parse_str(value).ok())
        .ok_or_else(|| {
            AppError::Validation(vec![Violation {
                pointer: "/headers/idempotency-key".to_string(),
                key: "validation.required",
            }])
        })?;

    let Json(payload) = payload.map_err(|_| {
        AppError::Validation(vec![Violation {
            pointer: "/".to_string(),
            key: "validation.invalid_json",
        }])
    })?;
    payload.validate()?;

    let (name, description, first_branch) = payload.into_first_branch();
    let shop = state
        .shop_app
        .create_shop(
            auth.user_id(),
            idempotency_key,
            name,
            description,
            first_branch,
        )
        .await?;

    tracing::info!(
        user_id = %auth.user_id(),
        shop_id = %shop.shop_id,
        branch_id = %shop.branch_id,
        "shop draft created"
    );

    Ok(Json(ApiResponse::success(shop.into())))
}

pub async fn create_shop_branch(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path(shop_id): Path<uuid::Uuid>,
    payload: Result<Json<CreateShopBranchRequest>, JsonRejection>,
) -> Result<Json<ApiResponse<BranchCreatedResponse>>, AppError> {
    let Json(payload) = payload.map_err(|_| {
        AppError::Validation(vec![Violation {
            pointer: "/".to_string(),
            key: "validation.invalid_json",
        }])
    })?;
    payload.validate()?;

    let branch = state
        .shop_app
        .add_branch(
            auth.user_id(),
            shop_id,
            payload.display_name,
            payload.address,
            payload.latitude,
            payload.longitude,
            payload.location_confirmed,
        )
        .await?;

    Ok(Json(ApiResponse::success((shop_id, branch).into())))
}

pub async fn deactivate_shop_branch(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, branch_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .deactivate_branch(auth.user_id(), shop_id, branch_id)
        .await?;

    Ok(Json(ApiResponse::success(())))
}

pub async fn reactivate_shop_branch(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path((shop_id, branch_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .reactivate_branch(auth.user_id(), shop_id, branch_id)
        .await?;

    Ok(Json(ApiResponse::success(())))
}

pub async fn publish_shop(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path(shop_id): Path<uuid::Uuid>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state.shop_app.publish_shop(auth.user_id(), shop_id).await?;
    Ok(Json(ApiResponse::success(())))
}

pub async fn set_shop_visibility(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path(shop_id): Path<uuid::Uuid>,
    payload: Result<Json<SetShopVisibilityRequest>, JsonRejection>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    let Json(payload) = payload.map_err(|_| {
        AppError::Validation(vec![Violation {
            pointer: "/".to_string(),
            key: "validation.invalid_json",
        }])
    })?;

    state
        .shop_app
        .set_public_visibility(auth.user_id(), shop_id, payload.enabled)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

pub async fn close_shop(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path(shop_id): Path<uuid::Uuid>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state.shop_app.close_shop(auth.user_id(), shop_id).await?;
    Ok(Json(ApiResponse::success(())))
}

pub async fn reopen_shop(
    State(state): State<AppState>,
    auth: BarberAuthContext,
    Path(shop_id): Path<uuid::Uuid>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state.shop_app.reopen_shop(auth.user_id(), shop_id).await?;
    Ok(Json(ApiResponse::success(())))
}
