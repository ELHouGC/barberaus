use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::application::ports::{
    account_deletion_repository::{
        AccountDeletionFinish, AccountDeletionRepository, AccountDeletionStart,
        CurrentShopMembership, CurrentShopMembershipStatus,
    },
    repo_error::RepoError,
};

pub struct PgAccountDeletionRepository {
    pool: PgPool,
}

impl PgAccountDeletionRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    fn unexpected(operation: &'static str, message: &'static str) -> RepoError {
        RepoError::Unexpected {
            operation,
            source: Box::new(std::io::Error::other(message)),
        }
    }

    async fn account_owns_shop(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        user_id: Uuid,
    ) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM shops WHERE owner_user_id = $1)")
            .bind(user_id)
            .fetch_one(&mut **tx)
            .await
    }

    async fn relationships_remain(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        user_id: Uuid,
    ) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar(
            r#"SELECT EXISTS (
                SELECT 1 FROM shop_memberships
                WHERE user_id = $1
                  AND membership_status IN ('pending_approval','pending_acceptance','active')
            )"#,
        )
        .bind(user_id)
        .fetch_one(&mut **tx)
        .await
    }
}

#[derive(FromRow)]
struct MembershipRow {
    shop_id: Uuid,
    membership_id: Uuid,
    membership_status: String,
}

#[async_trait]
impl AccountDeletionRepository for PgAccountDeletionRepository {
    async fn begin_deletion(&self, user_id: Uuid) -> Result<AccountDeletionStart, RepoError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(super::db_err("account_deletion.begin"))?;
        let state = sqlx::query_as::<_, (Option<DateTime<Utc>>, Option<DateTime<Utc>>)>(
            r#"SELECT deletion_requested_at, deleted_at
               FROM user_credentials WHERE user_id = $1 FOR UPDATE"#,
        )
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(super::db_err("account_deletion.lock_account"))?;

        let Some((requested_at, deleted_at)) = state else {
            tx.rollback()
                .await
                .map_err(super::db_err("account_deletion.rollback_missing"))?;
            return Ok(AccountDeletionStart::AccountNotFound);
        };
        if deleted_at.is_some() {
            tx.commit()
                .await
                .map_err(super::db_err("account_deletion.commit_completed"))?;
            return Ok(AccountDeletionStart::AlreadyCompleted);
        }
        if Self::account_owns_shop(&mut tx, user_id)
            .await
            .map_err(super::db_err("account_deletion.check_ownership"))?
        {
            tx.rollback()
                .await
                .map_err(super::db_err("account_deletion.rollback_owner"))?;
            return Ok(AccountDeletionStart::OwnsShop);
        }

        sqlx::query(
            r#"UPDATE user_credentials
               SET deletion_requested_at = COALESCE(deletion_requested_at, NOW()),
                   is_account_active = FALSE,
                   updated_at = NOW()
               WHERE user_id = $1"#,
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(super::db_err("account_deletion.mark_pending"))?;

        tx.commit()
            .await
            .map_err(super::db_err("account_deletion.commit_pending"))?;
        Ok(if requested_at.is_some() {
            AccountDeletionStart::AlreadyPending
        } else {
            AccountDeletionStart::Started
        })
    }

    async fn list_pending_deletions(&self, limit: i64) -> Result<Vec<Uuid>, RepoError> {
        sqlx::query_scalar(
            r#"
            SELECT user_id
            FROM user_credentials
            WHERE deletion_requested_at IS NOT NULL
              AND deleted_at IS NULL
            ORDER BY deletion_requested_at ASC, user_id ASC
            LIMIT $1
            "#,
        )
        .bind(limit.clamp(1, 500))
        .fetch_all(&self.pool)
        .await
        .map_err(super::db_err("account_deletion.list_pending"))
    }

    async fn list_current_shop_memberships(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<CurrentShopMembership>, RepoError> {
        let rows = sqlx::query_as::<_, MembershipRow>(
            r#"SELECT shop_id, membership_id, membership_status
               FROM shop_memberships
               WHERE user_id = $1
                 AND membership_status IN ('pending_approval','pending_acceptance','active')
               ORDER BY shop_id, membership_id"#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(super::db_err("account_deletion.list_memberships"))?;

        rows.into_iter()
            .map(|row| {
                let status = match row.membership_status.as_str() {
                    "pending_approval" => CurrentShopMembershipStatus::PendingApproval,
                    "pending_acceptance" => CurrentShopMembershipStatus::PendingAcceptance,
                    "active" => CurrentShopMembershipStatus::Active,
                    _ => {
                        return Err(Self::unexpected(
                            "account_deletion.decode_membership",
                            "unknown current membership status",
                        ));
                    }
                };
                Ok(CurrentShopMembership {
                    shop_id: row.shop_id,
                    membership_id: row.membership_id,
                    status,
                })
            })
            .collect()
    }

    async fn is_deletion_blocked(&self, user_id: Uuid) -> Result<bool, RepoError> {
        sqlx::query_scalar(
            r#"SELECT NOT COALESCE((
                SELECT deletion_requested_at IS NULL AND deleted_at IS NULL
                FROM user_credentials WHERE user_id = $1
            ), FALSE)"#,
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(super::db_err("account_deletion.is_blocked"))
    }

    async fn finish_deletion(&self, user_id: Uuid) -> Result<AccountDeletionFinish, RepoError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(super::db_err("account_deletion.finish.begin"))?;
        let state = sqlx::query_as::<_, (Option<DateTime<Utc>>, Option<DateTime<Utc>>)>(
            r#"SELECT deletion_requested_at, deleted_at
               FROM user_credentials WHERE user_id = $1 FOR UPDATE"#,
        )
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(super::db_err("account_deletion.finish.lock_account"))?;

        let Some((requested_at, deleted_at)) = state else {
            tx.rollback()
                .await
                .map_err(super::db_err("account_deletion.finish.rollback_missing"))?;
            return Ok(AccountDeletionFinish::AccountNotFound);
        };
        if deleted_at.is_some() {
            tx.commit()
                .await
                .map_err(super::db_err("account_deletion.finish.commit_completed"))?;
            return Ok(AccountDeletionFinish::AlreadyCompleted);
        }
        if requested_at.is_none() {
            tx.rollback().await.map_err(super::db_err(
                "account_deletion.finish.rollback_not_pending",
            ))?;
            return Err(Self::unexpected(
                "account_deletion.finish",
                "account deletion was not marked pending",
            ));
        }
        if Self::account_owns_shop(&mut tx, user_id)
            .await
            .map_err(super::db_err("account_deletion.finish.check_ownership"))?
        {
            tx.rollback()
                .await
                .map_err(super::db_err("account_deletion.finish.rollback_owner"))?;
            return Ok(AccountDeletionFinish::OwnsShop);
        }
        if Self::relationships_remain(&mut tx, user_id)
            .await
            .map_err(super::db_err("account_deletion.finish.check_relationships"))?
        {
            tx.rollback().await.map_err(super::db_err(
                "account_deletion.finish.rollback_relationships",
            ))?;
            return Ok(AccountDeletionFinish::RelationshipsRemain);
        }

        let barber_id: Option<Uuid> = sqlx::query_scalar(
            "SELECT barber_id FROM barber_profiles WHERE user_id = $1 FOR UPDATE",
        )
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(super::db_err("account_deletion.finish.find_barber"))?;

        if let Some(barber_id) = barber_id {
            sqlx::query("DELETE FROM barber_mobile_service_areas WHERE barber_id = $1")
                .bind(barber_id)
                .execute(&mut *tx)
                .await
                .map_err(super::db_err("account_deletion.finish.delete_mobile_areas"))?;
            sqlx::query("DELETE FROM barber_location_assignments WHERE barber_id = $1")
                .bind(barber_id)
                .execute(&mut *tx)
                .await
                .map_err(super::db_err(
                    "account_deletion.finish.delete_legacy_locations",
                ))?;
            sqlx::query(
                r#"UPDATE barber_profile_audit_events
                   SET actor_user_id = NULL,
                       event_payload = jsonb_build_object('redacted', TRUE, 'event_type', event_type)
                   WHERE barber_id = $1"#,
            ).bind(barber_id).execute(&mut *tx).await
                .map_err(super::db_err("account_deletion.finish.redact_barber_audit"))?;
            sqlx::query(
                r#"UPDATE barber_profiles
                   SET user_id = NULL, display_name = 'Deleted account',
                       business_name = NULL, profile_image_url = NULL, profile_image_alt = NULL,
                       specialties = ARRAY[]::TEXT[], rating = NULL, available = NULL,
                       is_listed = FALSE, updated_at = NOW()
                   WHERE barber_id = $1 AND user_id = $2"#,
            )
            .bind(barber_id)
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(super::db_err("account_deletion.finish.anonymize_barber"))?;
        }

        // Redact the event stream by its original owner reference rather than
        // relying exclusively on the relational profile projection. This also
        // covers a profile-created event whose asynchronous projection had not
        // completed when account deletion began.
        let nil_id = Uuid::nil().to_string();
        sqlx::query(
            r#"UPDATE events AS profile_event
               SET payload = CASE
                 WHEN profile_event.payload ? 'BarberProfileCreated' THEN
                   jsonb_set(jsonb_set(jsonb_set(jsonb_set(
                     profile_event.payload,
                     '{BarberProfileCreated,owner_user_id}', to_jsonb($2::TEXT), FALSE),
                     '{BarberProfileCreated,display_name}', to_jsonb('Deleted account'::TEXT), FALSE),
                     '{BarberProfileCreated,specialties}', '[]'::JSONB, FALSE),
                     '{BarberProfileCreated,is_listed}', 'false'::JSONB, FALSE)
                 WHEN profile_event.payload ? 'MobileServiceAreasSet' THEN
                   jsonb_set(jsonb_set(profile_event.payload,
                     '{MobileServiceAreasSet,actor_user_id}', to_jsonb($2::TEXT), FALSE),
                     '{MobileServiceAreasSet,area_ids}', '[]'::JSONB, FALSE)
                 ELSE profile_event.payload
               END
               WHERE profile_event.aggregate_type = 'BarberProfile'
                 AND profile_event.aggregate_id IN (
                    SELECT created_event.aggregate_id
                    FROM events AS created_event
                    WHERE created_event.aggregate_type = 'BarberProfile'
                      AND created_event.event_type = 'BarberProfileCreated'
                      AND created_event.payload->'BarberProfileCreated'->>'owner_user_id' = $1::TEXT
                 )"#,
        )
        .bind(user_id)
        .bind(&nil_id)
        .execute(&mut *tx)
        .await
        .map_err(super::db_err("account_deletion.finish.redact_barber_events"))?;

        // Keep the user's Cloudinary ownership UUID only in the cleanup queue,
        // where the existing worker requires it to validate and delete each asset.
        let assets = sqlx::query_as::<_, (Uuid, String)>(
            r#"SELECT id, asset_url FROM avatar_assets
               WHERE user_id = $1 AND status = 'available'
               ORDER BY created_at, id FOR UPDATE"#,
        )
        .bind(user_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(super::db_err("account_deletion.finish.list_avatars"))?;

        for (index, (asset_id, asset_url)) in assets.into_iter().enumerate() {
            let updated = sqlx::query(
                r#"UPDATE avatar_assets SET status = 'deletion_pending',
                   is_selected = FALSE, updated_at = NOW()
                   WHERE id = $1 AND user_id = $2 AND status = 'available'"#,
            )
            .bind(asset_id)
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(super::db_err("account_deletion.finish.mark_avatar"))?;

            if updated.rows_affected() == 1 {
                sqlx::query(
                    r#"INSERT INTO avatar_asset_cleanup_outbox
                       (asset_id, user_id, source_event_sequence, asset_url)
                       VALUES ($1, $2, $3, $4)
                       ON CONFLICT (asset_id) DO NOTHING"#,
                )
                .bind(asset_id)
                .bind(user_id)
                .bind(i64::MIN + index as i64)
                .bind(asset_url)
                .execute(&mut *tx)
                .await
                .map_err(super::db_err("account_deletion.finish.enqueue_avatar"))?;
            }
        }

        sqlx::query(
            "UPDATE shop_memberships SET user_id = NULL, created_by_user_id = NULL WHERE user_id = $1",
        ).bind(user_id).execute(&mut *tx).await
            .map_err(super::db_err("account_deletion.finish.anonymize_memberships"))?;
        sqlx::query(
            "UPDATE shop_manager_grants SET granted_by_user_id = NULL WHERE granted_by_user_id = $1",
        ).bind(user_id).execute(&mut *tx).await
            .map_err(super::db_err("account_deletion.finish.anonymize_manager_grants"))?;
        sqlx::query(
            r#"UPDATE shop_ownership_transfers
               SET previous_owner_user_id = NULL, proposed_owner_user_id = NULL, decided_by_user_id = NULL
               WHERE previous_owner_user_id = $1 OR proposed_owner_user_id = $1 OR decided_by_user_id = $1"#,
        ).bind(user_id).execute(&mut *tx).await
            .map_err(super::db_err("account_deletion.finish.anonymize_transfers"))?;
        sqlx::query(
            r#"UPDATE shop_branch_assignments
               SET decided_by_user_id = NULL, ended_by_user_id = NULL
               WHERE decided_by_user_id = $1 OR ended_by_user_id = $1"#,
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(super::db_err(
            "account_deletion.finish.anonymize_assignments",
        ))?;

        let nil_id = Uuid::nil().to_string();
        sqlx::query(
            r#"UPDATE shop_audit_events
               SET actor_user_id = NULL,
                   event_payload = replace(event_payload::TEXT,
                     '"' || $1::TEXT || '"', '"' || $2::TEXT || '"')::JSONB
               WHERE actor_user_id = $1 OR event_payload::TEXT LIKE '%' || $1::TEXT || '%'"#,
        )
        .bind(user_id)
        .bind(&nil_id)
        .execute(&mut *tx)
        .await
        .map_err(super::db_err("account_deletion.finish.redact_shop_audit"))?;

        // Redact identity and private client-profile attributes while retaining
        // valid event variants and their chronology for the pseudonymous stream.
        let tombstone_email = format!("deleted+{user_id}@deleted.invalid");
        sqlx::query(
            r#"UPDATE events SET payload = CASE
               WHEN payload ? 'UserRegistered' THEN
                 jsonb_set(
                   jsonb_set(
                     jsonb_set(
                       jsonb_set(
                         jsonb_set(payload,
                           '{UserRegistered,user_id}', to_jsonb($3::TEXT), FALSE),
                         '{UserRegistered,email}', to_jsonb($2::TEXT), FALSE),
                       '{UserRegistered,full_name}', to_jsonb('Deleted account'::TEXT), FALSE),
                     '{UserRegistered,date_of_birth}', 'null'::JSONB, FALSE),
                   '{UserRegistered,gender}', 'null'::JSONB, FALSE)
               WHEN payload ? 'EmailVerified' THEN
                 jsonb_set(payload, '{EmailVerified,user_id}', to_jsonb($3::TEXT), FALSE)
               ELSE payload
               END
               WHERE aggregate_type = 'userAccount'
                 AND aggregate_id = $1::TEXT
                 AND event_type IN ('UserRegistered', 'EmailVerified')"#,
        )
        .bind(user_id)
        .bind(&tombstone_email)
        .bind(&nil_id)
        .execute(&mut *tx)
        .await
        .map_err(super::db_err(
            "account_deletion.finish.redact_identity_events",
        ))?;

        sqlx::query(
            r#"UPDATE events SET payload = CASE
               WHEN payload ? 'ClientProfileInitialized' THEN
                 jsonb_set(payload, '{ClientProfileInitialized,client_id}', to_jsonb($2::TEXT), FALSE)
               WHEN payload ? 'AvatarUpdated' THEN
                 jsonb_set(payload, '{AvatarUpdated,avatar_url}', '""'::JSONB, FALSE)
               WHEN payload ? 'StylePreferencesUpdated' THEN
                 jsonb_set(payload, '{StylePreferencesUpdated,selected_styles}', '[]'::JSONB, FALSE)
               WHEN payload ? 'BarberFollowed' THEN
                 jsonb_set(jsonb_set(payload, '{BarberFollowed,client_id}', to_jsonb($2::TEXT), FALSE),
                   '{BarberFollowed,barber_id}', to_jsonb($2::TEXT), FALSE)
               WHEN payload ? 'BarberUnfollowed' THEN
                 jsonb_set(jsonb_set(payload, '{BarberUnfollowed,client_id}', to_jsonb($2::TEXT), FALSE),
                   '{BarberUnfollowed,barber_id}', to_jsonb($2::TEXT), FALSE)
               ELSE payload END
               WHERE aggregate_type = 'ClientProfile' AND aggregate_id = $1::TEXT"#,
        ).bind(user_id).bind(&nil_id).execute(&mut *tx).await
            .map_err(super::db_err("account_deletion.finish.redact_client_events"))?;

        sqlx::query(
            r#"UPDATE events SET metadata = replace(metadata::TEXT,
                 '"' || $1::TEXT || '"', '"' || $2::TEXT || '"')::JSONB
               WHERE metadata::TEXT LIKE '%' || $1::TEXT || '%'"#,
        )
        .bind(user_id)
        .bind(&nil_id)
        .execute(&mut *tx)
        .await
        .map_err(super::db_err(
            "account_deletion.finish.redact_event_metadata",
        ))?;

        sqlx::query("DELETE FROM account_views WHERE view_id = $1")
            .bind(user_id.to_string())
            .execute(&mut *tx)
            .await
            .map_err(super::db_err("account_deletion.finish.delete_account_view"))?;
        sqlx::query("DELETE FROM notifications WHERE recipient_user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(super::db_err(
                "account_deletion.finish.delete_notifications",
            ))?;
        // Retain shop notices for the remaining members, but do not expose the
        // departed account UUID in their durable notification payloads.
        sqlx::query(
            r#"UPDATE notifications
               SET payload = replace(payload::TEXT,
                 '"' || $1::TEXT || '"', '"' || $2::TEXT || '"')::JSONB
               WHERE recipient_user_id <> $1
                 AND source_aggregate_type = 'Shop'
                 AND payload::TEXT LIKE '%' || $1::TEXT || '%'"#,
        )
        .bind(user_id)
        .bind(&nil_id)
        .execute(&mut *tx)
        .await
        .map_err(super::db_err(
            "account_deletion.finish.redact_shop_notifications",
        ))?;
        sqlx::query("DELETE FROM email_verifications WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(super::db_err(
                "account_deletion.finish.delete_verifications",
            ))?;
        sqlx::query("DELETE FROM verification_recovery_outbox WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(super::db_err(
                "account_deletion.finish.delete_recovery_jobs",
            ))?;
        sqlx::query("DELETE FROM refresh_tokens WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(super::db_err(
                "account_deletion.finish.delete_legacy_refresh_tokens",
            ))?;
        sqlx::query("DELETE FROM user_shop_memberships WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(super::db_err(
                "account_deletion.finish.delete_legacy_memberships",
            ))?;

        sqlx::query(
            r#"UPDATE user_credentials SET email = $2, password_hash = '!account-deleted!',
               full_name = 'Deleted account', is_account_active = FALSE,
               deleted_at = COALESCE(deleted_at, NOW()), updated_at = NOW()
               WHERE user_id = $1"#,
        )
        .bind(user_id)
        .bind(tombstone_email)
        .execute(&mut *tx)
        .await
        .map_err(super::db_err(
            "account_deletion.finish.anonymize_credentials",
        ))?;

        tx.commit()
            .await
            .map_err(super::db_err("account_deletion.finish.commit"))?;
        Ok(AccountDeletionFinish::Completed)
    }
}
