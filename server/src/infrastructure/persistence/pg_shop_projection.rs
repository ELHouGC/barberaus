use async_trait::async_trait;
use cqrs_es::{EventEnvelope, Query};
use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::{
    application::ports::notification::NewNotification,
    domain::{
        shop::{
            aggregate::ShopAggregate,
            events::{
                ShopBranchAssignmentEndKind, ShopBranchSnapshot, ShopEvent,
                ShopMembershipTerminationKind, ShopStatusBeforeClosure,
            },
        },
        user::active_workspace::ActiveWorkspace,
    },
};

use super::pg_notification_repository::PgNotificationRepository;

pub struct PgShopProjectionQuery {
    pool: PgPool,
}

impl PgShopProjectionQuery {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Replays events in stream order. Already-projected events are skipped by
    /// their audit sequence, making this operation safe to repeat.
    pub async fn project_events(
        &self,
        aggregate_id: &str,
        events: &[EventEnvelope<ShopAggregate>],
    ) -> Result<(), sqlx::Error> {
        for event in events {
            self.apply_event_with_retry(aggregate_id, event).await?;
        }
        Ok(())
    }

    /// Returns the current event-store head for this Shop aggregate.
    pub async fn event_stream_position(
        &self,
        aggregate_id: &str,
    ) -> Result<(i64, Option<i64>), sqlx::Error> {
        sqlx::query_as(
            r#"
            SELECT COUNT(*)::BIGINT, MAX(sequence)
            FROM events
            WHERE aggregate_type = 'Shop' AND aggregate_id = $1
            "#,
        )
        .bind(aggregate_id)
        .fetch_one(&self.pool)
        .await
    }

    /// Confirms that every event in the event stream has an audit projection.
    pub async fn is_current(
        &self,
        shop_id: Uuid,
        expected_event_count: i64,
        expected_last_sequence: Option<i64>,
    ) -> Result<bool, sqlx::Error> {
        let (event_count, last_sequence): (i64, Option<i64>) = sqlx::query_as(
            r#"
            SELECT COUNT(*)::BIGINT, MAX(event_sequence)
            FROM shop_audit_events
            WHERE shop_id = $1
            "#,
        )
        .bind(shop_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(event_count == expected_event_count && last_sequence == expected_last_sequence)
    }

    async fn apply_event_with_retry(
        &self,
        aggregate_id: &str,
        event: &EventEnvelope<ShopAggregate>,
    ) -> Result<(), sqlx::Error> {
        let mut attempts = 0_u32;

        loop {
            match self.apply_event(aggregate_id, event).await {
                Ok(()) => return Ok(()),
                Err(sqlx::Error::Protocol(message))
                    if message.contains("sequence gap") && attempts < 5 =>
                {
                    // A later command may reach the projection before an
                    // earlier event. Release the advisory lock and retry.
                    let delay_ms = 10_u64.saturating_mul(2_u64.pow(attempts));
                    attempts += 1;
                    tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
                }
                Err(error) => return Err(error),
            }
        }
    }

    async fn apply_event(
        &self,
        aggregate_id: &str,
        envelope: &EventEnvelope<ShopAggregate>,
    ) -> Result<(), sqlx::Error> {
        let aggregate_shop_id = Uuid::parse_str(aggregate_id).map_err(|error| {
            sqlx::Error::Protocol(format!("invalid Shop aggregate ID: {error}"))
        })?;
        let event_sequence = i64::try_from(envelope.sequence).map_err(|error| {
            sqlx::Error::Protocol(format!("Shop event sequence exceeds BIGINT: {error}"))
        })?;

        let mut tx = self.pool.begin().await?;

        // Serialize projection writes per shop. Concurrent commands can commit
        // sequential event-store versions but enter their asynchronous query
        // dispatches in a different order.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
            .bind(aggregate_shop_id.to_string())
            .execute(&mut *tx)
            .await?;

        let last_sequence = sqlx::query_scalar::<_, Option<i64>>(
            "SELECT MAX(event_sequence) FROM shop_audit_events WHERE shop_id = $1",
        )
        .bind(aggregate_shop_id)
        .fetch_one(&mut *tx)
        .await?;

        match last_sequence {
            Some(last_sequence) if event_sequence <= last_sequence => {
                let already_projected: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM shop_audit_events WHERE shop_id = $1 AND event_sequence = $2)",
                )
                .bind(aggregate_shop_id)
                .bind(event_sequence)
                .fetch_one(&mut *tx)
                .await?;

                if already_projected {
                    tx.rollback().await?;
                    return Ok(());
                }

                return Err(sqlx::Error::Protocol(format!(
                    "Shop projection sequence gap: event {event_sequence} is missing before projected sequence {last_sequence} for {aggregate_shop_id}"
                )));
            }
            Some(last_sequence) if event_sequence != last_sequence + 1 => {
                return Err(sqlx::Error::Protocol(format!(
                    "Shop projection sequence gap for {aggregate_shop_id}: expected {}, received {event_sequence}",
                    last_sequence + 1
                )));
            }
            None if event_sequence != 1 => {
                return Err(sqlx::Error::Protocol(format!(
                    "Shop projection sequence gap for {aggregate_shop_id}: expected 1, received {event_sequence}"
                )));
            }
            _ => {}
        }

        let (event_type, actor_user_id, occurred_at, audit_payload) = match &envelope.payload {
            ShopEvent::ShopPublished {
                actor_user_id,
                published_at,
            } => {
                let result = sqlx::query(
                    "UPDATE shops SET status = 'published', updated_at = $2 WHERE shop_id = $1 AND status = 'draft'",
                )
                .bind(aggregate_shop_id)
                .bind(published_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                (
                    "ShopPublished",
                    Some(*actor_user_id),
                    *published_at,
                    json!({ "shop_id": aggregate_shop_id }),
                )
            }
            ShopEvent::ShopPublicVisibilityChanged {
                actor_user_id,
                enabled,
                changed_at,
            } => {
                let result = sqlx::query(
                    "UPDATE shops SET public_visibility_enabled = $2, updated_at = $3 WHERE shop_id = $1",
                )
                .bind(aggregate_shop_id)
                .bind(enabled)
                .bind(changed_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                (
                    "ShopPublicVisibilityChanged",
                    Some(*actor_user_id),
                    *changed_at,
                    json!({ "shop_id": aggregate_shop_id, "enabled": enabled }),
                )
            }
            ShopEvent::ShopClosed {
                actor_user_id,
                previous_status,
                closed_at,
            } => {
                let expected_status = match previous_status {
                    ShopStatusBeforeClosure::Draft => "draft",
                    ShopStatusBeforeClosure::Published => "published",
                };
                let result = sqlx::query(
                    "UPDATE shops SET status = 'closed', closed_at = $3, updated_at = $3 WHERE shop_id = $1 AND status = $2 AND closed_at IS NULL",
                )
                .bind(aggregate_shop_id)
                .bind(expected_status)
                .bind(closed_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                (
                    "ShopClosed",
                    Some(*actor_user_id),
                    *closed_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "previous_status": expected_status
                    }),
                )
            }
            ShopEvent::ShopReopened {
                actor_user_id,
                restored_status,
                reopened_at,
            } => {
                let restored_status = match restored_status {
                    ShopStatusBeforeClosure::Draft => "draft",
                    ShopStatusBeforeClosure::Published => "published",
                };
                let result = sqlx::query(
                    "UPDATE shops SET status = $2, closed_at = NULL, updated_at = $3 WHERE shop_id = $1 AND status = 'closed' AND closed_at IS NOT NULL",
                )
                .bind(aggregate_shop_id)
                .bind(restored_status)
                .bind(reopened_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                (
                    "ShopReopened",
                    Some(*actor_user_id),
                    *reopened_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "restored_status": restored_status
                    }),
                )
            }
            ShopEvent::ShopCreated {
                shop_id,
                owner_user_id,
                owner_membership_id,
                name,
                description,
                first_branch,
                created_at,
            } => {
                if *shop_id != aggregate_shop_id {
                    return Err(sqlx::Error::Protocol(
                        "ShopCreated shop_id does not match aggregate ID".to_string(),
                    ));
                }

                insert_branch_location(&mut tx, first_branch).await?;
                sqlx::query(
                    r#"
                        INSERT INTO shops (
                            shop_id, owner_user_id, owner_membership_id, name, description, status,
                            public_visibility_enabled, created_at, updated_at
                        )
                        VALUES ($1, $2, $3, $4, $5, 'draft', TRUE, $6, $6)
                        "#,
                )
                .bind(shop_id)
                .bind(owner_user_id)
                .bind(owner_membership_id)
                .bind(name)
                .bind(description)
                .bind(created_at)
                .execute(&mut *tx)
                .await?;

                sqlx::query(
                    r#"
                        INSERT INTO shop_memberships (
                            membership_id, shop_id, user_id, membership_origin,
                            membership_status, member_role, created_by_user_id,
                            created_at, decided_at
                        )
                        VALUES ($1, $2, $3, 'owner_created', 'active', 'owner', $3, $4, $4)
                        "#,
                )
                .bind(owner_membership_id)
                .bind(shop_id)
                .bind(owner_user_id)
                .bind(created_at)
                .execute(&mut *tx)
                .await?;

                insert_branch(&mut tx, *shop_id, first_branch, created_at).await?;

                (
                    "ShopCreated",
                    Some(*owner_user_id),
                    *created_at,
                    json!({
                        "shop_id": shop_id,
                        "owner_membership_id": owner_membership_id,
                        "name": name,
                        "description": description,
                        "first_branch": {
                            "branch_id": first_branch.branch_id,
                            "location_id": first_branch.location_id,
                            "display_name": first_branch.display_name,
                            "address": first_branch.address,
                            "latitude": first_branch.latitude,
                            "longitude": first_branch.longitude
                        }
                    }),
                )
            }
            ShopEvent::ShopBranchAdded {
                shop_id,
                branch,
                actor_user_id,
                created_at,
            } => {
                if *shop_id != aggregate_shop_id {
                    return Err(sqlx::Error::Protocol(
                        "ShopBranchAdded shop_id does not match aggregate ID".to_string(),
                    ));
                }
                insert_branch_location(&mut tx, branch).await?;
                insert_branch(&mut tx, *shop_id, branch, created_at).await?;
                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(shop_id)
                    .bind(created_at)
                    .execute(&mut *tx)
                    .await?;

                (
                    "ShopBranchAdded",
                    Some(*actor_user_id),
                    *created_at,
                    json!({
                        "shop_id": shop_id,
                        "branch_id": branch.branch_id,
                        "location_id": branch.location_id,
                        "display_name": branch.display_name,
                        "address": branch.address,
                        "latitude": branch.latitude,
                        "longitude": branch.longitude
                    }),
                )
            }
            ShopEvent::ShopBranchDeactivated {
                branch_id,
                actor_user_id,
                cancelled_assignment_ids,
                changed_at,
            } => {
                let result = sqlx::query(
                    r#"
                        UPDATE shop_branches
                        SET status = 'deactivated', updated_at = $3
                        WHERE branch_id = $1 AND shop_id = $2
                        "#,
                )
                .bind(branch_id)
                .bind(aggregate_shop_id)
                .bind(changed_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }
                for assignment_id in cancelled_assignment_ids {
                    let result = sqlx::query(
                        r#"
                        UPDATE shop_branch_assignments
                        SET assignment_status = 'cancelled',
                            ended_by_user_id = $4,
                            ended_at = $5
                        WHERE shop_id = $1
                          AND assignment_id = $2
                          AND branch_id = $3
                          AND assignment_status = 'pending_approval'
                        "#,
                    )
                    .bind(aggregate_shop_id)
                    .bind(assignment_id)
                    .bind(branch_id)
                    .bind(actor_user_id)
                    .bind(changed_at)
                    .execute(&mut *tx)
                    .await?;
                    if result.rows_affected() != 1 {
                        return Err(sqlx::Error::RowNotFound);
                    }
                }

                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(aggregate_shop_id)
                    .bind(changed_at)
                    .execute(&mut *tx)
                    .await?;

                (
                    "ShopBranchDeactivated",
                    Some(*actor_user_id),
                    *changed_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "branch_id": branch_id,
                        "cancelled_assignment_ids": cancelled_assignment_ids
                    }),
                )
            }
            ShopEvent::ShopBranchReactivated {
                branch_id,
                actor_user_id,
                changed_at,
            } => {
                let result = sqlx::query(
                    r#"
                        UPDATE shop_branches
                        SET status = 'active', updated_at = $3
                        WHERE branch_id = $1 AND shop_id = $2
                        "#,
                )
                .bind(branch_id)
                .bind(aggregate_shop_id)
                .bind(changed_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }
                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(aggregate_shop_id)
                    .bind(changed_at)
                    .execute(&mut *tx)
                    .await?;

                (
                    "ShopBranchReactivated",
                    Some(*actor_user_id),
                    *changed_at,
                    json!({ "shop_id": aggregate_shop_id, "branch_id": branch_id }),
                )
            }
            ShopEvent::ShopBranchAssignmentRequested {
                assignment_id,
                membership_id,
                branch_id,
                requested_by_user_id,
                requested_at,
            } => {
                sqlx::query(
                    r#"
                    INSERT INTO shop_branch_assignments (
                        assignment_id, shop_id, membership_id, branch_id,
                        assignment_status, requested_at
                    )
                    VALUES ($1, $2, $3, $4, 'pending_approval', $5)
                    "#,
                )
                .bind(assignment_id)
                .bind(aggregate_shop_id)
                .bind(membership_id)
                .bind(branch_id)
                .bind(requested_at)
                .execute(&mut *tx)
                .await?;

                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(aggregate_shop_id)
                    .bind(requested_at)
                    .execute(&mut *tx)
                    .await?;

                (
                    "ShopBranchAssignmentRequested",
                    Some(*requested_by_user_id),
                    *requested_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "assignment_id": assignment_id,
                        "membership_id": membership_id,
                        "branch_id": branch_id
                    }),
                )
            }
            ShopEvent::ShopBranchAssignmentApproved {
                assignment_id,
                membership_id,
                branch_id,
                member_user_id,
                actor_user_id,
                decided_at,
            } => {
                let result = sqlx::query(
                    r#"
                    UPDATE shop_branch_assignments
                    SET assignment_status = 'active',
                        decided_by_user_id = $5,
                        decided_at = $6
                    WHERE shop_id = $1
                      AND assignment_id = $2
                      AND membership_id = $3
                      AND branch_id = $4
                      AND assignment_status = 'pending_approval'
                    "#,
                )
                .bind(aggregate_shop_id)
                .bind(assignment_id)
                .bind(membership_id)
                .bind(branch_id)
                .bind(actor_user_id)
                .bind(decided_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                (
                    "ShopBranchAssignmentApproved",
                    Some(*actor_user_id),
                    *decided_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "assignment_id": assignment_id,
                        "membership_id": membership_id,
                        "branch_id": branch_id,
                        "member_user_id": member_user_id
                    }),
                )
            }
            ShopEvent::ShopBranchAssignmentRejected {
                assignment_id,
                membership_id,
                branch_id,
                member_user_id,
                actor_user_id,
                decided_at,
            } => {
                let result = sqlx::query(
                    r#"
                    UPDATE shop_branch_assignments
                    SET assignment_status = 'rejected',
                        decided_by_user_id = $5,
                        decided_at = $6,
                        ended_at = $6
                    WHERE shop_id = $1
                      AND assignment_id = $2
                      AND membership_id = $3
                      AND branch_id = $4
                      AND assignment_status = 'pending_approval'
                    "#,
                )
                .bind(aggregate_shop_id)
                .bind(assignment_id)
                .bind(membership_id)
                .bind(branch_id)
                .bind(actor_user_id)
                .bind(decided_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                (
                    "ShopBranchAssignmentRejected",
                    Some(*actor_user_id),
                    *decided_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "assignment_id": assignment_id,
                        "membership_id": membership_id,
                        "branch_id": branch_id,
                        "member_user_id": member_user_id
                    }),
                )
            }
            ShopEvent::ShopBranchAssignmentWithdrawn {
                assignment_id,
                membership_id,
                branch_id,
                member_user_id,
                withdrawn_at,
            } => {
                let result = sqlx::query(
                    r#"
                    UPDATE shop_branch_assignments
                    SET assignment_status = 'withdrawn',
                        ended_by_user_id = $5,
                        ended_at = $6
                    WHERE shop_id = $1
                      AND assignment_id = $2
                      AND membership_id = $3
                      AND branch_id = $4
                      AND assignment_status = 'pending_approval'
                    "#,
                )
                .bind(aggregate_shop_id)
                .bind(assignment_id)
                .bind(membership_id)
                .bind(branch_id)
                .bind(member_user_id)
                .bind(withdrawn_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                (
                    "ShopBranchAssignmentWithdrawn",
                    Some(*member_user_id),
                    *withdrawn_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "assignment_id": assignment_id,
                        "membership_id": membership_id,
                        "branch_id": branch_id
                    }),
                )
            }
            ShopEvent::ShopBranchAssignmentEnded {
                assignment_id,
                membership_id,
                branch_id,
                member_user_id,
                actor_user_id,
                kind,
                ended_at,
            } => {
                let result = sqlx::query(
                    r#"
                    UPDATE shop_branch_assignments
                    SET assignment_status = 'ended',
                        ended_by_user_id = $5,
                        ended_at = $6
                    WHERE shop_id = $1
                      AND assignment_id = $2
                      AND membership_id = $3
                      AND branch_id = $4
                      AND assignment_status = 'active'
                    "#,
                )
                .bind(aggregate_shop_id)
                .bind(assignment_id)
                .bind(membership_id)
                .bind(branch_id)
                .bind(actor_user_id)
                .bind(ended_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                let end_kind = match kind {
                    ShopBranchAssignmentEndKind::Voluntary => "voluntary",
                    ShopBranchAssignmentEndKind::RemovedByShop => "removed_by_shop",
                };
                (
                    "ShopBranchAssignmentEnded",
                    Some(*actor_user_id),
                    *ended_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "assignment_id": assignment_id,
                        "membership_id": membership_id,
                        "branch_id": branch_id,
                        "member_user_id": member_user_id,
                        "kind": end_kind
                    }),
                )
            }
            ShopEvent::ShopJoinRequestSubmitted {
                membership_id,
                applicant_user_id,
                submitted_at,
            } => {
                sqlx::query(
                    r#"
                    INSERT INTO shop_memberships (
                        membership_id, shop_id, user_id, membership_origin,
                        membership_status, member_role, created_by_user_id, created_at
                    )
                    VALUES ($1, $2, $3, 'barber_request', 'pending_approval', 'barber', $3, $4)
                    "#,
                )
                .bind(membership_id)
                .bind(aggregate_shop_id)
                .bind(applicant_user_id)
                .bind(submitted_at)
                .execute(&mut *tx)
                .await?;

                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(aggregate_shop_id)
                    .bind(submitted_at)
                    .execute(&mut *tx)
                    .await?;

                (
                    "ShopJoinRequestSubmitted",
                    Some(*applicant_user_id),
                    *submitted_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "membership_id": membership_id,
                        "applicant_user_id": applicant_user_id
                    }),
                )
            }
            ShopEvent::ShopJoinRequestApproved {
                membership_id,
                applicant_user_id,
                actor_user_id,
                decided_at,
            } => {
                let result = sqlx::query(
                    r#"
                    UPDATE shop_memberships
                    SET membership_status = 'active', decided_at = $4
                    WHERE shop_id = $1
                      AND membership_id = $2
                      AND user_id = $3
                      AND membership_origin = 'barber_request'
                      AND membership_status = 'pending_approval'
                    "#,
                )
                .bind(aggregate_shop_id)
                .bind(membership_id)
                .bind(applicant_user_id)
                .bind(decided_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(aggregate_shop_id)
                    .bind(decided_at)
                    .execute(&mut *tx)
                    .await?;

                (
                    "ShopJoinRequestApproved",
                    Some(*actor_user_id),
                    *decided_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "membership_id": membership_id,
                        "applicant_user_id": applicant_user_id
                    }),
                )
            }
            ShopEvent::ShopJoinRequestRejected {
                membership_id,
                applicant_user_id,
                actor_user_id,
                decided_at,
            } => {
                let result = sqlx::query(
                    r#"
                    UPDATE shop_memberships
                    SET membership_status = 'rejected',
                        decided_at = $4,
                        ended_at = $4
                    WHERE shop_id = $1
                      AND membership_id = $2
                      AND user_id = $3
                      AND membership_origin = 'barber_request'
                      AND membership_status = 'pending_approval'
                    "#,
                )
                .bind(aggregate_shop_id)
                .bind(membership_id)
                .bind(applicant_user_id)
                .bind(decided_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(aggregate_shop_id)
                    .bind(decided_at)
                    .execute(&mut *tx)
                    .await?;

                (
                    "ShopJoinRequestRejected",
                    Some(*actor_user_id),
                    *decided_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "membership_id": membership_id,
                        "applicant_user_id": applicant_user_id
                    }),
                )
            }
            ShopEvent::ShopJoinRequestWithdrawn {
                membership_id,
                applicant_user_id,
                withdrawn_at,
            } => {
                let result = sqlx::query(
                    r#"
                    UPDATE shop_memberships
                    SET membership_status = 'withdrawn',
                        decided_at = $4,
                        ended_at = $4
                    WHERE shop_id = $1
                      AND membership_id = $2
                      AND user_id = $3
                      AND membership_origin = 'barber_request'
                      AND membership_status = 'pending_approval'
                    "#,
                )
                .bind(aggregate_shop_id)
                .bind(membership_id)
                .bind(applicant_user_id)
                .bind(withdrawn_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(aggregate_shop_id)
                    .bind(withdrawn_at)
                    .execute(&mut *tx)
                    .await?;

                (
                    "ShopJoinRequestWithdrawn",
                    Some(*applicant_user_id),
                    *withdrawn_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "membership_id": membership_id,
                        "applicant_user_id": applicant_user_id
                    }),
                )
            }
            ShopEvent::ShopBarberInvited {
                membership_id,
                invited_user_id,
                invited_by_user_id,
                invited_at,
            } => {
                sqlx::query(
                    r#"
                    INSERT INTO shop_memberships (
                        membership_id, shop_id, user_id, membership_origin,
                        membership_status, member_role, created_by_user_id, created_at
                    )
                    VALUES ($1, $2, $3, 'shop_invitation', 'pending_acceptance', 'barber', $4, $5)
                    "#,
                )
                .bind(membership_id)
                .bind(aggregate_shop_id)
                .bind(invited_user_id)
                .bind(invited_by_user_id)
                .bind(invited_at)
                .execute(&mut *tx)
                .await?;

                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(aggregate_shop_id)
                    .bind(invited_at)
                    .execute(&mut *tx)
                    .await?;

                (
                    "ShopBarberInvited",
                    Some(*invited_by_user_id),
                    *invited_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "membership_id": membership_id,
                        "invited_user_id": invited_user_id,
                        "invited_by_user_id": invited_by_user_id
                    }),
                )
            }
            ShopEvent::ShopInvitationAccepted {
                membership_id,
                invited_user_id,
                accepted_at,
            } => {
                let result = sqlx::query(
                    r#"
                    UPDATE shop_memberships
                    SET membership_status = 'active', decided_at = $4
                    WHERE shop_id = $1
                      AND membership_id = $2
                      AND user_id = $3
                      AND membership_origin = 'shop_invitation'
                      AND membership_status = 'pending_acceptance'
                    "#,
                )
                .bind(aggregate_shop_id)
                .bind(membership_id)
                .bind(invited_user_id)
                .bind(accepted_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(aggregate_shop_id)
                    .bind(accepted_at)
                    .execute(&mut *tx)
                    .await?;

                (
                    "ShopInvitationAccepted",
                    Some(*invited_user_id),
                    *accepted_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "membership_id": membership_id,
                        "invited_user_id": invited_user_id
                    }),
                )
            }
            ShopEvent::ShopInvitationDeclined {
                membership_id,
                invited_user_id,
                declined_at,
            } => {
                let result = sqlx::query(
                    r#"
                    UPDATE shop_memberships
                    SET membership_status = 'rejected',
                        decided_at = $4,
                        ended_at = $4
                    WHERE shop_id = $1
                      AND membership_id = $2
                      AND user_id = $3
                      AND membership_origin = 'shop_invitation'
                      AND membership_status = 'pending_acceptance'
                    "#,
                )
                .bind(aggregate_shop_id)
                .bind(membership_id)
                .bind(invited_user_id)
                .bind(declined_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(aggregate_shop_id)
                    .bind(declined_at)
                    .execute(&mut *tx)
                    .await?;

                (
                    "ShopInvitationDeclined",
                    Some(*invited_user_id),
                    *declined_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "membership_id": membership_id,
                        "invited_user_id": invited_user_id
                    }),
                )
            }
            ShopEvent::ShopManagerInvited {
                manager_grant_id,
                membership_id,
                manager_user_id,
                invited_by_user_id,
                invited_at,
            } => {
                let result = sqlx::query(
                    r#"
                    INSERT INTO shop_manager_grants (
                        manager_grant_id, shop_id, membership_id, grant_origin,
                        grant_status, granted_by_user_id, created_at
                    )
                    SELECT $1, $2, $3, 'owner_invitation', 'pending_acceptance', $4, $5
                    WHERE EXISTS (
                        SELECT 1
                        FROM shop_memberships AS membership
                        WHERE membership.shop_id = $2
                          AND membership.membership_id = $3
                          AND membership.user_id = $6
                          AND membership.membership_status = 'active'
                          AND membership.member_role = 'barber'
                    )
                    "#,
                )
                .bind(manager_grant_id)
                .bind(aggregate_shop_id)
                .bind(membership_id)
                .bind(invited_by_user_id)
                .bind(invited_at)
                .bind(manager_user_id)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(aggregate_shop_id)
                    .bind(invited_at)
                    .execute(&mut *tx)
                    .await?;

                (
                    "ShopManagerInvited",
                    Some(*invited_by_user_id),
                    *invited_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "manager_grant_id": manager_grant_id,
                        "membership_id": membership_id,
                        "manager_user_id": manager_user_id,
                        "invited_by_user_id": invited_by_user_id
                    }),
                )
            }
            ShopEvent::ShopManagerInvitationAccepted {
                manager_grant_id,
                membership_id,
                manager_user_id,
                accepted_at,
            } => {
                let result = sqlx::query(
                    r#"
                    UPDATE shop_manager_grants AS grant_row
                    SET grant_status = 'active', decided_at = $4
                    WHERE grant_row.shop_id = $1
                      AND grant_row.manager_grant_id = $2
                      AND grant_row.grant_status = 'pending_acceptance'
                      AND EXISTS (
                          SELECT 1
                          FROM shop_memberships AS membership
                          WHERE membership.shop_id = grant_row.shop_id
                            AND membership.membership_id = $3
                            AND membership.user_id = $5
                            AND membership.membership_status = 'active'
                            AND membership.member_role = 'barber'
                      )
                    "#,
                )
                .bind(aggregate_shop_id)
                .bind(manager_grant_id)
                .bind(membership_id)
                .bind(accepted_at)
                .bind(manager_user_id)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(aggregate_shop_id)
                    .bind(accepted_at)
                    .execute(&mut *tx)
                    .await?;

                (
                    "ShopManagerInvitationAccepted",
                    Some(*manager_user_id),
                    *accepted_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "manager_grant_id": manager_grant_id,
                        "membership_id": membership_id,
                        "manager_user_id": manager_user_id
                    }),
                )
            }
            ShopEvent::ShopManagerInvitationDeclined {
                manager_grant_id,
                membership_id,
                manager_user_id,
                declined_at,
            } => {
                let result = sqlx::query(
                    r#"
                    UPDATE shop_manager_grants AS grant_row
                    SET grant_status = 'declined', decided_at = $4, ended_at = $4
                    WHERE grant_row.shop_id = $1
                      AND grant_row.manager_grant_id = $2
                      AND grant_row.grant_status = 'pending_acceptance'
                      AND EXISTS (
                          SELECT 1
                          FROM shop_memberships AS membership
                          WHERE membership.shop_id = grant_row.shop_id
                            AND membership.membership_id = $3
                            AND membership.user_id = $5
                            AND membership.membership_status = 'active'
                            AND membership.member_role = 'barber'
                      )
                    "#,
                )
                .bind(aggregate_shop_id)
                .bind(manager_grant_id)
                .bind(membership_id)
                .bind(declined_at)
                .bind(manager_user_id)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(aggregate_shop_id)
                    .bind(declined_at)
                    .execute(&mut *tx)
                    .await?;

                (
                    "ShopManagerInvitationDeclined",
                    Some(*manager_user_id),
                    *declined_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "manager_grant_id": manager_grant_id,
                        "membership_id": membership_id,
                        "manager_user_id": manager_user_id
                    }),
                )
            }
            ShopEvent::ShopManagerInvitationCancelled {
                manager_grant_id,
                membership_id,
                manager_user_id,
                cancelled_by_user_id,
                cancelled_at,
            } => {
                let result = sqlx::query(
                    r#"
                    UPDATE shop_manager_grants
                    SET grant_status = 'cancelled', decided_at = $4, ended_at = $4
                    WHERE shop_id = $1
                      AND manager_grant_id = $2
                      AND membership_id = $3
                      AND grant_status = 'pending_acceptance'
                    "#,
                )
                .bind(aggregate_shop_id)
                .bind(manager_grant_id)
                .bind(membership_id)
                .bind(cancelled_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(aggregate_shop_id)
                    .bind(cancelled_at)
                    .execute(&mut *tx)
                    .await?;

                (
                    "ShopManagerInvitationCancelled",
                    Some(*cancelled_by_user_id),
                    *cancelled_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "manager_grant_id": manager_grant_id,
                        "membership_id": membership_id,
                        "manager_user_id": manager_user_id,
                        "cancelled_by_user_id": cancelled_by_user_id
                    }),
                )
            }
            ShopEvent::ShopManagerGrantRevoked {
                manager_grant_id,
                membership_id,
                manager_user_id,
                revoked_by_user_id,
                revoked_at,
            } => {
                let result = sqlx::query(
                    r#"
                    UPDATE shop_manager_grants
                    SET grant_status = 'revoked', ended_at = $4
                    WHERE shop_id = $1
                      AND manager_grant_id = $2
                      AND membership_id = $3
                      AND grant_status = 'active'
                    "#,
                )
                .bind(aggregate_shop_id)
                .bind(manager_grant_id)
                .bind(membership_id)
                .bind(revoked_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(aggregate_shop_id)
                    .bind(revoked_at)
                    .execute(&mut *tx)
                    .await?;

                (
                    "ShopManagerGrantRevoked",
                    Some(*revoked_by_user_id),
                    *revoked_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "manager_grant_id": manager_grant_id,
                        "membership_id": membership_id,
                        "manager_user_id": manager_user_id,
                        "revoked_by_user_id": revoked_by_user_id
                    }),
                )
            }
            ShopEvent::ShopOwnershipTransferProposed {
                transfer_id,
                from_membership_id,
                proposed_owner_membership_id,
                previous_owner_user_id,
                proposed_owner_user_id,
                previous_owner_role,
                proposed_at,
            } => {
                sqlx::query(
                    r#"INSERT INTO shop_ownership_transfers (
                        transfer_id, shop_id, from_membership_id, proposed_owner_membership_id,
                        previous_owner_user_id, proposed_owner_user_id, previous_owner_role, transfer_status, created_at
                    ) VALUES ($1,$2,$3,$4,$5,$6,$7,'pending_acceptance',$8)"#,
                )
                .bind(transfer_id).bind(aggregate_shop_id).bind(from_membership_id)
                .bind(proposed_owner_membership_id).bind(previous_owner_user_id)
                .bind(proposed_owner_user_id)
                .bind(match previous_owner_role { crate::domain::shop::events::FormerOwnerRole::Barber => "barber", crate::domain::shop::events::FormerOwnerRole::Manager => "manager" })
                .bind(proposed_at).execute(&mut *tx).await?;
                (
                    "ShopOwnershipTransferProposed",
                    Some(*previous_owner_user_id),
                    *proposed_at,
                    json!({"shop_id":aggregate_shop_id,"transfer_id":transfer_id,"from_membership_id":from_membership_id,"proposed_owner_membership_id":proposed_owner_membership_id,"proposed_owner_user_id":proposed_owner_user_id,"previous_owner_role":previous_owner_role}),
                )
            }
            ShopEvent::ShopOwnershipTransferAccepted {
                transfer_id,
                from_membership_id,
                proposed_owner_membership_id,
                previous_owner_user_id,
                proposed_owner_user_id,
                previous_owner_role,
                previous_owner_manager_grant_id,
                accepted_at,
            } => {
                let transfer = sqlx::query(
                    r#"UPDATE shop_ownership_transfers SET transfer_status='accepted', decided_by_user_id=$3, decided_at=$4, ended_at=$4
                       WHERE shop_id=$1 AND transfer_id=$2 AND transfer_status='pending_acceptance'"#)
                    .bind(aggregate_shop_id).bind(transfer_id).bind(proposed_owner_user_id).bind(accepted_at)
                    .execute(&mut *tx).await?;
                if transfer.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }
                let old = sqlx::query("UPDATE shop_memberships SET member_role='barber' WHERE shop_id=$1 AND membership_id=$2 AND user_id=$3 AND member_role='owner' AND membership_status='active'")
                    .bind(aggregate_shop_id).bind(from_membership_id).bind(previous_owner_user_id).execute(&mut *tx).await?;
                let new = sqlx::query("UPDATE shop_memberships SET member_role='owner' WHERE shop_id=$1 AND membership_id=$2 AND user_id=$3 AND member_role='barber' AND membership_status='active'")
                    .bind(aggregate_shop_id).bind(proposed_owner_membership_id).bind(proposed_owner_user_id).execute(&mut *tx).await?;
                if old.rows_affected() != 1 || new.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }
                sqlx::query("UPDATE shop_manager_grants SET grant_status='cancelled', decided_at=$3, ended_at=$3 WHERE shop_id=$1 AND membership_id=$2 AND grant_status='pending_acceptance'")
                    .bind(aggregate_shop_id).bind(proposed_owner_membership_id).bind(accepted_at).execute(&mut *tx).await?;
                sqlx::query("UPDATE shop_manager_grants SET grant_status='revoked', decided_at=$3, ended_at=$3 WHERE shop_id=$1 AND membership_id=$2 AND grant_status='active'")
                    .bind(aggregate_shop_id).bind(proposed_owner_membership_id).bind(accepted_at).execute(&mut *tx).await?;
                sqlx::query("UPDATE shops SET owner_user_id=$2, owner_membership_id=$3, updated_at=$4 WHERE shop_id=$1")
                    .bind(aggregate_shop_id).bind(proposed_owner_user_id).bind(proposed_owner_membership_id).bind(accepted_at).execute(&mut *tx).await?;
                if let Some(grant_id) = previous_owner_manager_grant_id {
                    sqlx::query("INSERT INTO shop_manager_grants (manager_grant_id,shop_id,membership_id,grant_origin,grant_status,granted_by_user_id,created_at,decided_at) VALUES ($1,$2,$3,'ownership_transfer','active',$4,$5,$5)")
                        .bind(grant_id).bind(aggregate_shop_id).bind(from_membership_id).bind(proposed_owner_user_id).bind(accepted_at).execute(&mut *tx).await?;
                } else {
                    sqlx::query("UPDATE shop_manager_grants SET grant_status='revoked', decided_at=$3, ended_at=$3 WHERE shop_id=$1 AND membership_id=$2 AND grant_status='active'")
                        .bind(aggregate_shop_id).bind(from_membership_id).bind(accepted_at).execute(&mut *tx).await?;
                }
                (
                    "ShopOwnershipTransferAccepted",
                    Some(*proposed_owner_user_id),
                    *accepted_at,
                    json!({"shop_id":aggregate_shop_id,"transfer_id":transfer_id,"previous_owner_user_id":previous_owner_user_id,"proposed_owner_user_id":proposed_owner_user_id,"previous_owner_role":previous_owner_role}),
                )
            }
            ShopEvent::ShopOwnershipTransferRejected {
                transfer_id,
                proposed_owner_user_id,
                rejected_at,
            } => {
                let result=sqlx::query("UPDATE shop_ownership_transfers SET transfer_status='rejected', decided_by_user_id=$3, decided_at=$4, ended_at=$4 WHERE shop_id=$1 AND transfer_id=$2 AND transfer_status='pending_acceptance'")
                    .bind(aggregate_shop_id).bind(transfer_id).bind(proposed_owner_user_id).bind(rejected_at).execute(&mut *tx).await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }
                (
                    "ShopOwnershipTransferRejected",
                    Some(*proposed_owner_user_id),
                    *rejected_at,
                    json!({"shop_id":aggregate_shop_id,"transfer_id":transfer_id}),
                )
            }
            ShopEvent::ShopOwnershipTransferWithdrawn {
                transfer_id,
                previous_owner_user_id,
                withdrawn_at,
            } => {
                let result=sqlx::query("UPDATE shop_ownership_transfers SET transfer_status='withdrawn', ended_at=$3 WHERE shop_id=$1 AND transfer_id=$2 AND transfer_status='pending_acceptance'")
                    .bind(aggregate_shop_id).bind(transfer_id).bind(withdrawn_at).execute(&mut *tx).await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }
                (
                    "ShopOwnershipTransferWithdrawn",
                    Some(*previous_owner_user_id),
                    *withdrawn_at,
                    json!({"shop_id":aggregate_shop_id,"transfer_id":transfer_id}),
                )
            }
            ShopEvent::ShopMembershipTerminated {
                membership_id,
                member_user_id,
                actor_user_id,
                kind,
                cancelled_manager_grant_ids,
                revoked_manager_grant_ids,
                cancelled_ownership_transfer_ids,
                cancelled_branch_assignment_ids,
                ended_branch_assignment_ids,
                terminated_at,
            } => {
                let result = sqlx::query(
                    r#"
                    UPDATE shop_memberships
                    SET membership_status = 'terminated', ended_at = $4
                    WHERE shop_id = $1
                      AND membership_id = $2
                      AND user_id = $3
                      AND membership_status = 'active'
                      AND member_role = 'barber'
                    "#,
                )
                .bind(aggregate_shop_id)
                .bind(membership_id)
                .bind(member_user_id)
                .bind(terminated_at)
                .execute(&mut *tx)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(sqlx::Error::RowNotFound);
                }

                for manager_grant_id in cancelled_manager_grant_ids {
                    let result = sqlx::query(
                        r#"
                        UPDATE shop_manager_grants
                        SET grant_status = 'cancelled', decided_at = $4, ended_at = $4
                        WHERE shop_id = $1
                          AND manager_grant_id = $2
                          AND membership_id = $3
                          AND grant_status = 'pending_acceptance'
                        "#,
                    )
                    .bind(aggregate_shop_id)
                    .bind(manager_grant_id)
                    .bind(membership_id)
                    .bind(terminated_at)
                    .execute(&mut *tx)
                    .await?;
                    if result.rows_affected() != 1 {
                        return Err(sqlx::Error::RowNotFound);
                    }
                }

                for manager_grant_id in revoked_manager_grant_ids {
                    let result = sqlx::query(
                        r#"
                        UPDATE shop_manager_grants
                        SET grant_status = 'revoked', ended_at = $4
                        WHERE shop_id = $1
                          AND manager_grant_id = $2
                          AND membership_id = $3
                          AND grant_status = 'active'
                        "#,
                    )
                    .bind(aggregate_shop_id)
                    .bind(manager_grant_id)
                    .bind(membership_id)
                    .bind(terminated_at)
                    .execute(&mut *tx)
                    .await?;
                    if result.rows_affected() != 1 {
                        return Err(sqlx::Error::RowNotFound);
                    }
                }

                for transfer_id in cancelled_ownership_transfer_ids {
                    let result = sqlx::query(
                        r#"
                        UPDATE shop_ownership_transfers
                        SET transfer_status = 'cancelled',
                            decided_by_user_id = $4,
                            ended_at = $5
                        WHERE shop_id = $1
                          AND transfer_id = $2
                          AND proposed_owner_membership_id = $3
                          AND transfer_status = 'pending_acceptance'
                        "#,
                    )
                    .bind(aggregate_shop_id)
                    .bind(transfer_id)
                    .bind(membership_id)
                    .bind(actor_user_id)
                    .bind(terminated_at)
                    .execute(&mut *tx)
                    .await?;
                    if result.rows_affected() != 1 {
                        return Err(sqlx::Error::RowNotFound);
                    }
                }

                for assignment_id in cancelled_branch_assignment_ids {
                    let result = sqlx::query(
                        r#"
                        UPDATE shop_branch_assignments
                        SET assignment_status = 'cancelled',
                            ended_by_user_id = $4,
                            ended_at = $5
                        WHERE shop_id = $1
                          AND assignment_id = $2
                          AND membership_id = $3
                          AND assignment_status = 'pending_approval'
                        "#,
                    )
                    .bind(aggregate_shop_id)
                    .bind(assignment_id)
                    .bind(membership_id)
                    .bind(actor_user_id)
                    .bind(terminated_at)
                    .execute(&mut *tx)
                    .await?;
                    if result.rows_affected() != 1 {
                        return Err(sqlx::Error::RowNotFound);
                    }
                }

                for assignment_id in ended_branch_assignment_ids {
                    let result = sqlx::query(
                        r#"
                        UPDATE shop_branch_assignments
                        SET assignment_status = 'ended',
                            ended_by_user_id = $4,
                            ended_at = $5
                        WHERE shop_id = $1
                          AND assignment_id = $2
                          AND membership_id = $3
                          AND assignment_status = 'active'
                        "#,
                    )
                    .bind(aggregate_shop_id)
                    .bind(assignment_id)
                    .bind(membership_id)
                    .bind(actor_user_id)
                    .bind(terminated_at)
                    .execute(&mut *tx)
                    .await?;
                    if result.rows_affected() != 1 {
                        return Err(sqlx::Error::RowNotFound);
                    }
                }

                sqlx::query("UPDATE shops SET updated_at = $2 WHERE shop_id = $1")
                    .bind(aggregate_shop_id)
                    .bind(terminated_at)
                    .execute(&mut *tx)
                    .await?;

                let termination_kind = match kind {
                    ShopMembershipTerminationKind::RemovedByShop => "removed_by_shop",
                    ShopMembershipTerminationKind::VoluntaryLeave => "voluntary_leave",
                };

                (
                    "ShopMembershipTerminated",
                    Some(*actor_user_id),
                    *terminated_at,
                    json!({
                        "shop_id": aggregate_shop_id,
                        "membership_id": membership_id,
                        "member_user_id": member_user_id,
                        "kind": termination_kind,
                        "cancelled_manager_grant_ids": cancelled_manager_grant_ids,
                        "revoked_manager_grant_ids": revoked_manager_grant_ids,
                        "cancelled_ownership_transfer_ids": cancelled_ownership_transfer_ids,
                        "cancelled_branch_assignment_ids": cancelled_branch_assignment_ids,
                        "ended_branch_assignment_ids": ended_branch_assignment_ids
                    }),
                )
            }
        };

        // Notification creation shares this transaction with the domain
        // projection and audit row. A projection retry therefore cannot
        // expose a notification for an uncommitted shop transition.
        project_shop_notifications(
            &mut tx,
            aggregate_shop_id,
            event_sequence,
            &envelope.payload,
        )
        .await?;

        sqlx::query(
            r#"
            INSERT INTO shop_audit_events (
                shop_id, event_sequence, event_type, actor_user_id, event_payload, occurred_at
            )
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
        .bind(aggregate_shop_id)
        .bind(event_sequence)
        .bind(event_type)
        .bind(actor_user_id)
        .bind(audit_payload)
        .bind(occurred_at)
        .execute(&mut *tx)
        .await?;

        tx.commit().await
    }
}

async fn shop_owner_and_active_manager_ids(
    tx: &mut Transaction<'_, Postgres>,
    shop_id: Uuid,
    excluded_user_id: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT recipient_user_id
        FROM (
            SELECT owner_user_id AS recipient_user_id
            FROM shops
            WHERE shop_id = $1

            UNION

            SELECT membership.user_id AS recipient_user_id
            FROM shop_manager_grants AS grant_row
            INNER JOIN shop_memberships AS membership
                ON membership.shop_id = grant_row.shop_id
               AND membership.membership_id = grant_row.membership_id
            WHERE grant_row.shop_id = $1
              AND grant_row.grant_status = 'active'
              AND membership.membership_status = 'active'
              AND membership.user_id IS NOT NULL
        ) AS recipients
        WHERE recipient_user_id <> $2
        ORDER BY recipient_user_id
        "#,
    )
    .bind(shop_id)
    .bind(excluded_user_id)
    .fetch_all(&mut **tx)
    .await
}

/// Resolve recipients from the relational state produced by this event.
/// All recipient identities are derived from the shop projection or the
/// retained source rows; client-supplied identities never participate.
async fn project_shop_notifications(
    tx: &mut Transaction<'_, Postgres>,
    shop_id: Uuid,
    event_sequence: i64,
    event: &ShopEvent,
) -> Result<(), sqlx::Error> {
    let mut notification_specs: Vec<(Uuid, &'static str, serde_json::Value)> = Vec::new();

    match event {
        ShopEvent::ShopJoinRequestSubmitted {
            membership_id,
            applicant_user_id,
            ..
        } => {
            let recipients =
                shop_owner_and_active_manager_ids(tx, shop_id, *applicant_user_id).await?;
            let payload = json!({
                "shop_id": shop_id,
                "membership_id": membership_id,
                "applicant_user_id": applicant_user_id
            });

            for recipient_user_id in recipients {
                notification_specs.push((
                    recipient_user_id,
                    "shop_join_request_received",
                    payload.clone(),
                ));
            }
        }
        ShopEvent::ShopJoinRequestApproved {
            membership_id,
            applicant_user_id,
            actor_user_id,
            ..
        } => {
            if applicant_user_id != actor_user_id {
                notification_specs.push((
                    *applicant_user_id,
                    "shop_join_request_approved",
                    json!({
                        "shop_id": shop_id,
                        "membership_id": membership_id
                    }),
                ));
            }
        }
        ShopEvent::ShopJoinRequestRejected {
            membership_id,
            applicant_user_id,
            actor_user_id,
            ..
        } => {
            if applicant_user_id != actor_user_id {
                notification_specs.push((
                    *applicant_user_id,
                    "shop_join_request_rejected",
                    json!({
                        "shop_id": shop_id,
                        "membership_id": membership_id
                    }),
                ));
            }
        }
        ShopEvent::ShopJoinRequestWithdrawn {
            membership_id,
            applicant_user_id,
            ..
        } => {
            let recipients =
                shop_owner_and_active_manager_ids(tx, shop_id, *applicant_user_id).await?;
            let payload = json!({
                "shop_id": shop_id,
                "membership_id": membership_id,
                "applicant_user_id": applicant_user_id
            });

            for recipient_user_id in recipients {
                notification_specs.push((
                    recipient_user_id,
                    "shop_join_request_withdrawn",
                    payload.clone(),
                ));
            }
        }
        ShopEvent::ShopBarberInvited {
            membership_id,
            invited_user_id,
            invited_by_user_id,
            ..
        } => {
            if invited_user_id != invited_by_user_id {
                notification_specs.push((
                    *invited_user_id,
                    "shop_invitation_received",
                    json!({
                        "shop_id": shop_id,
                        "membership_id": membership_id
                    }),
                ));
            }
        }
        ShopEvent::ShopInvitationAccepted {
            membership_id,
            invited_user_id,
            ..
        } => {
            let inviter_user_id: Option<Uuid> = sqlx::query_scalar(
                r#"
                SELECT created_by_user_id
                FROM shop_memberships
                WHERE shop_id = $1
                  AND membership_id = $2
                  AND user_id = $3
                "#,
            )
            .bind(shop_id)
            .bind(membership_id)
            .bind(invited_user_id)
            .fetch_one(&mut **tx)
            .await?;

            if let Some(recipient_user_id) =
                inviter_user_id.filter(|user_id| user_id != invited_user_id)
            {
                notification_specs.push((
                    recipient_user_id,
                    "shop_invitation_accepted",
                    json!({
                        "shop_id": shop_id,
                        "membership_id": membership_id,
                        "invited_user_id": invited_user_id
                    }),
                ));
            }
        }
        ShopEvent::ShopInvitationDeclined {
            membership_id,
            invited_user_id,
            ..
        } => {
            let inviter_user_id: Option<Uuid> = sqlx::query_scalar(
                r#"
                SELECT created_by_user_id
                FROM shop_memberships
                WHERE shop_id = $1
                  AND membership_id = $2
                  AND user_id = $3
                "#,
            )
            .bind(shop_id)
            .bind(membership_id)
            .bind(invited_user_id)
            .fetch_one(&mut **tx)
            .await?;

            if let Some(recipient_user_id) =
                inviter_user_id.filter(|user_id| user_id != invited_user_id)
            {
                notification_specs.push((
                    recipient_user_id,
                    "shop_invitation_declined",
                    json!({
                        "shop_id": shop_id,
                        "membership_id": membership_id,
                        "invited_user_id": invited_user_id
                    }),
                ));
            }
        }
        ShopEvent::ShopMembershipTerminated {
            membership_id,
            member_user_id,
            actor_user_id,
            kind,
            ..
        } => match kind {
            ShopMembershipTerminationKind::RemovedByShop => {
                if member_user_id != actor_user_id {
                    notification_specs.push((
                        *member_user_id,
                        "shop_membership_removed",
                        json!({
                            "shop_id": shop_id,
                            "membership_id": membership_id,
                            "member_user_id": member_user_id
                        }),
                    ));
                }
            }
            ShopMembershipTerminationKind::VoluntaryLeave => {
                let recipients =
                    shop_owner_and_active_manager_ids(tx, shop_id, *member_user_id).await?;
                let payload = json!({
                    "shop_id": shop_id,
                    "membership_id": membership_id,
                    "member_user_id": member_user_id
                });

                for recipient_user_id in recipients {
                    if recipient_user_id != *actor_user_id {
                        notification_specs.push((
                            recipient_user_id,
                            "shop_member_left",
                            payload.clone(),
                        ));
                    }
                }
            }
        },
        ShopEvent::ShopBranchAssignmentRequested {
            assignment_id,
            membership_id,
            branch_id,
            requested_by_user_id,
            ..
        } => {
            let recipients =
                shop_owner_and_active_manager_ids(tx, shop_id, *requested_by_user_id).await?;
            let payload = json!({
                "shop_id": shop_id,
                "assignment_id": assignment_id,
                "membership_id": membership_id,
                "branch_id": branch_id
            });
            for recipient_user_id in recipients {
                notification_specs.push((
                    recipient_user_id,
                    "shop_branch_assignment_requested",
                    payload.clone(),
                ));
            }
        }
        ShopEvent::ShopBranchAssignmentApproved {
            assignment_id,
            membership_id,
            branch_id,
            member_user_id,
            actor_user_id,
            ..
        } => {
            if member_user_id != actor_user_id {
                notification_specs.push((
                    *member_user_id,
                    "shop_branch_assignment_approved",
                    json!({
                        "shop_id": shop_id,
                        "assignment_id": assignment_id,
                        "membership_id": membership_id,
                        "branch_id": branch_id
                    }),
                ));
            }
        }
        ShopEvent::ShopBranchAssignmentRejected {
            assignment_id,
            membership_id,
            branch_id,
            member_user_id,
            actor_user_id,
            ..
        } => {
            if member_user_id != actor_user_id {
                notification_specs.push((
                    *member_user_id,
                    "shop_branch_assignment_rejected",
                    json!({
                        "shop_id": shop_id,
                        "assignment_id": assignment_id,
                        "membership_id": membership_id,
                        "branch_id": branch_id
                    }),
                ));
            }
        }
        ShopEvent::ShopBranchAssignmentWithdrawn {
            assignment_id,
            membership_id,
            branch_id,
            member_user_id,
            ..
        } => {
            let recipients =
                shop_owner_and_active_manager_ids(tx, shop_id, *member_user_id).await?;
            let payload = json!({
                "shop_id": shop_id,
                "assignment_id": assignment_id,
                "membership_id": membership_id,
                "branch_id": branch_id
            });
            for recipient_user_id in recipients {
                notification_specs.push((
                    recipient_user_id,
                    "shop_branch_assignment_withdrawn",
                    payload.clone(),
                ));
            }
        }
        ShopEvent::ShopBranchAssignmentEnded {
            assignment_id,
            membership_id,
            branch_id,
            member_user_id,
            actor_user_id,
            kind,
            ..
        } => match kind {
            ShopBranchAssignmentEndKind::Voluntary => {
                let recipients =
                    shop_owner_and_active_manager_ids(tx, shop_id, *actor_user_id).await?;
                let payload = json!({
                    "shop_id": shop_id,
                    "assignment_id": assignment_id,
                    "membership_id": membership_id,
                    "branch_id": branch_id,
                    "member_user_id": member_user_id
                });
                for recipient_user_id in recipients {
                    notification_specs.push((
                        recipient_user_id,
                        "shop_branch_assignment_ended",
                        payload.clone(),
                    ));
                }
            }
            ShopBranchAssignmentEndKind::RemovedByShop => {
                if member_user_id != actor_user_id {
                    notification_specs.push((
                        *member_user_id,
                        "shop_branch_assignment_removed",
                        json!({
                            "shop_id": shop_id,
                            "assignment_id": assignment_id,
                            "membership_id": membership_id,
                            "branch_id": branch_id
                        }),
                    ));
                }
            }
        },
        ShopEvent::ShopBranchDeactivated {
            branch_id,
            actor_user_id,
            cancelled_assignment_ids,
            ..
        } => {
            if !cancelled_assignment_ids.is_empty() {
                let affected_members: Vec<(Uuid, Uuid)> = sqlx::query_as(
                    r#"
                    SELECT assignment.assignment_id, membership.user_id
                    FROM shop_branch_assignments AS assignment
                    INNER JOIN shop_memberships AS membership
                        ON membership.shop_id = assignment.shop_id
                       AND membership.membership_id = assignment.membership_id
                    WHERE assignment.shop_id = $1
                      AND assignment.branch_id = $2
                      AND assignment.assignment_id = ANY($3)
                      AND assignment.assignment_status = 'cancelled'
                      AND membership.user_id IS NOT NULL
                    ORDER BY assignment.assignment_id
                    "#,
                )
                .bind(shop_id)
                .bind(branch_id)
                .bind(cancelled_assignment_ids)
                .fetch_all(&mut **tx)
                .await?;

                for (assignment_id, member_user_id) in affected_members {
                    if member_user_id != *actor_user_id {
                        notification_specs.push((
                            member_user_id,
                            "shop_branch_assignment_cancelled",
                            json!({
                                "shop_id": shop_id,
                                "assignment_id": assignment_id,
                                "branch_id": branch_id
                            }),
                        ));
                    }
                }
            }
        }
        ShopEvent::ShopManagerInvited {
            manager_grant_id,
            membership_id,
            manager_user_id,
            invited_by_user_id,
            ..
        } => {
            if manager_user_id != invited_by_user_id {
                notification_specs.push((
                    *manager_user_id,
                    "shop_manager_invitation_received",
                    json!({
                        "shop_id": shop_id,
                        "manager_grant_id": manager_grant_id,
                        "membership_id": membership_id
                    }),
                ));
            }
        }
        ShopEvent::ShopManagerInvitationAccepted {
            manager_grant_id,
            membership_id,
            manager_user_id,
            ..
        } => {
            let grantor_user_id: Option<Uuid> = sqlx::query_scalar(
                r#"
                SELECT granted_by_user_id
                FROM shop_manager_grants
                WHERE shop_id = $1
                  AND manager_grant_id = $2
                  AND membership_id = $3
                "#,
            )
            .bind(shop_id)
            .bind(manager_grant_id)
            .bind(membership_id)
            .fetch_optional(&mut **tx)
            .await?;

            if let Some(recipient_user_id) =
                grantor_user_id.filter(|user_id| user_id != manager_user_id)
            {
                notification_specs.push((
                    recipient_user_id,
                    "shop_manager_invitation_accepted",
                    json!({
                        "shop_id": shop_id,
                        "manager_grant_id": manager_grant_id,
                        "membership_id": membership_id,
                        "manager_user_id": manager_user_id
                    }),
                ));
            }
        }
        ShopEvent::ShopManagerInvitationDeclined {
            manager_grant_id,
            membership_id,
            manager_user_id,
            ..
        } => {
            let grantor_user_id: Option<Uuid> = sqlx::query_scalar(
                r#"
                SELECT granted_by_user_id
                FROM shop_manager_grants
                WHERE shop_id = $1
                  AND manager_grant_id = $2
                  AND membership_id = $3
                "#,
            )
            .bind(shop_id)
            .bind(manager_grant_id)
            .bind(membership_id)
            .fetch_optional(&mut **tx)
            .await?;

            if let Some(recipient_user_id) =
                grantor_user_id.filter(|user_id| user_id != manager_user_id)
            {
                notification_specs.push((
                    recipient_user_id,
                    "shop_manager_invitation_declined",
                    json!({
                        "shop_id": shop_id,
                        "manager_grant_id": manager_grant_id,
                        "membership_id": membership_id,
                        "manager_user_id": manager_user_id
                    }),
                ));
            }
        }
        ShopEvent::ShopManagerInvitationCancelled {
            manager_grant_id,
            membership_id,
            manager_user_id,
            cancelled_by_user_id,
            ..
        } => {
            if manager_user_id != cancelled_by_user_id {
                notification_specs.push((
                    *manager_user_id,
                    "shop_manager_invitation_cancelled",
                    json!({
                        "shop_id": shop_id,
                        "manager_grant_id": manager_grant_id,
                        "membership_id": membership_id
                    }),
                ));
            }
        }
        ShopEvent::ShopManagerGrantRevoked {
            manager_grant_id,
            membership_id,
            manager_user_id,
            revoked_by_user_id,
            ..
        } => {
            if manager_user_id != revoked_by_user_id {
                notification_specs.push((
                    *manager_user_id,
                    "shop_manager_grant_revoked",
                    json!({
                        "shop_id": shop_id,
                        "manager_grant_id": manager_grant_id,
                        "membership_id": membership_id
                    }),
                ));
            }
        }
        ShopEvent::ShopOwnershipTransferProposed {
            transfer_id,
            proposed_owner_membership_id,
            previous_owner_user_id,
            proposed_owner_user_id,
            ..
        } => {
            if previous_owner_user_id != proposed_owner_user_id {
                notification_specs.push((
                    *proposed_owner_user_id,
                    "shop_ownership_transfer_proposed",
                    json!({
                        "shop_id": shop_id,
                        "transfer_id": transfer_id,
                        "membership_id": proposed_owner_membership_id
                    }),
                ));
            }
        }
        ShopEvent::ShopOwnershipTransferAccepted {
            transfer_id,
            previous_owner_user_id,
            proposed_owner_user_id,
            ..
        } => {
            if previous_owner_user_id != proposed_owner_user_id {
                notification_specs.push((
                    *previous_owner_user_id,
                    "shop_ownership_transfer_accepted",
                    json!({
                        "shop_id": shop_id,
                        "transfer_id": transfer_id,
                        "new_owner_user_id": proposed_owner_user_id
                    }),
                ));
            }
        }
        ShopEvent::ShopOwnershipTransferRejected {
            transfer_id,
            proposed_owner_user_id,
            ..
        } => {
            let previous_owner_user_id: Option<Uuid> = sqlx::query_scalar(
                r#"
                SELECT previous_owner_user_id
                FROM shop_ownership_transfers
                WHERE shop_id = $1 AND transfer_id = $2
                "#,
            )
            .bind(shop_id)
            .bind(transfer_id)
            .fetch_optional(&mut **tx)
            .await?;

            if let Some(recipient_user_id) =
                previous_owner_user_id.filter(|user_id| user_id != proposed_owner_user_id)
            {
                notification_specs.push((
                    recipient_user_id,
                    "shop_ownership_transfer_rejected",
                    json!({
                        "shop_id": shop_id,
                        "transfer_id": transfer_id
                    }),
                ));
            }
        }
        ShopEvent::ShopOwnershipTransferWithdrawn {
            transfer_id,
            previous_owner_user_id,
            ..
        } => {
            let proposed_owner_user_id: Option<Uuid> = sqlx::query_scalar(
                r#"
                SELECT proposed_owner_user_id
                FROM shop_ownership_transfers
                WHERE shop_id = $1 AND transfer_id = $2
                "#,
            )
            .bind(shop_id)
            .bind(transfer_id)
            .fetch_optional(&mut **tx)
            .await?;

            if let Some(recipient_user_id) =
                proposed_owner_user_id.filter(|user_id| user_id != previous_owner_user_id)
            {
                notification_specs.push((
                    recipient_user_id,
                    "shop_ownership_transfer_withdrawn",
                    json!({
                        "shop_id": shop_id,
                        "transfer_id": transfer_id
                    }),
                ));
            }
        }
        _ => {}
    }

    if notification_specs.is_empty() {
        return Ok(());
    }

    let source_aggregate_id = shop_id.to_string();
    let notifications = notification_specs
        .into_iter()
        .map(
            |(recipient_user_id, notification_type, payload)| NewNotification {
                id: Uuid::new_v4(),
                recipient_user_id,
                workspace_scope: ActiveWorkspace::Barber,
                notification_type: notification_type.to_string(),
                payload,
                source_aggregate_type: "Shop".to_string(),
                source_aggregate_id: source_aggregate_id.clone(),
                source_event_sequence: event_sequence,
            },
        )
        .collect::<Vec<_>>();

    PgNotificationRepository::insert_in_transaction(tx, &notifications).await?;
    Ok(())
}

async fn insert_branch_location(
    tx: &mut Transaction<'_, Postgres>,
    branch: &ShopBranchSnapshot,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO locations (location_id, name, address, location)
        VALUES (
            $1,
            $2,
            $3,
            ST_SetSRID(ST_MakePoint($4, $5), 4326)::geography
        )
        "#,
    )
    .bind(branch.location_id)
    .bind(&branch.display_name)
    .bind(&branch.address)
    .bind(branch.longitude)
    .bind(branch.latitude)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

async fn insert_branch(
    tx: &mut Transaction<'_, Postgres>,
    shop_id: Uuid,
    branch: &ShopBranchSnapshot,
    created_at: &chrono::DateTime<chrono::Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO shop_branches (
            branch_id, shop_id, display_name, location_id, status, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'active', $5, $5)
        "#,
    )
    .bind(branch.branch_id)
    .bind(shop_id)
    .bind(&branch.display_name)
    .bind(branch.location_id)
    .bind(created_at)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

#[async_trait]
impl Query<ShopAggregate> for PgShopProjectionQuery {
    async fn dispatch(&self, aggregate_id: &str, events: &[EventEnvelope<ShopAggregate>]) {
        if let Err(error) = self.project_events(aggregate_id, events).await {
            tracing::error!(
                aggregate_id,
                error = ?error,
                "shop projection update failed"
            );
        }
    }
}
