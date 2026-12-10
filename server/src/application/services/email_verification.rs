// application/services/email_verification.rs
//
// STYLE RULES FOR THIS FILE
// -------------------------
// 1. The service is where "nothing found" gets a business meaning:
//    - for signup it means "create a code"  (not an error at all),
//    - for verify it means "invalid token"  (-> AppError::Verification).
// 2. The service returns `AppError`. Repository failures are converted
//    automatically by `?` thanks to `impl From<RepoError> for AppError`.
// 3. The service logs important BUSINESS events (`info!`), never errors:
//    errors are logged once in `problem.rs`.
// 4. Never log emails, codes or hashes (personal data / secrets).

use async_trait::async_trait;
use chrono::{Duration, Utc};
use rand::Rng;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use uuid::Uuid;

use crate::application::{
    error::{AppError, AuthError, ConflictKind, VerificationError},
    ports::email_verification_repository::{
        ActivationOutcome, EmailVerification, EmailVerificationRepo,
    },
};

#[derive(Debug, Clone)]
pub struct EmailMessage {
    pub from: String,
    pub to: Vec<String>,
    pub subject: String,
    pub text_body: Option<String>,
    pub html_body: Option<String>,
}

/// Adapters implementing this trait should report a provider outage as
/// `AppError::Unavailable { dependency: "email_provider", source }` (-> HTTP 503)
/// and anything unexpected as `AppError::internal(e)` (-> HTTP 500).
#[async_trait]
pub trait EmailSender: Send + Sync {
    async fn send(&self, message: EmailMessage) -> Result<(), AppError>;
}

#[derive(Clone)]
pub struct EmailVerificationService {
    repo: Arc<dyn EmailVerificationRepo>,
    pub email_sender: Arc<dyn EmailSender>,
    pub email_registration_from: String,
}

impl EmailVerificationService {
    pub fn new(
        repo: Arc<dyn EmailVerificationRepo>,
        email_sender: Arc<dyn EmailSender>,
        from_email: String,
    ) -> Self {
        Self {
            repo,
            email_sender,
            email_registration_from: from_email,
        }
    }

    fn generate_token() -> String {
        let mut rng = rand::thread_rng();
        let code: u32 = rng.gen_range(100_000..999_999);
        code.to_string()
    }

    fn hash_token(token: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(token.as_bytes());
        hex::encode(hasher.finalize())
    }

    /// Primary entry point for Signup flow.
    // `skip_all` + explicit field: we record `user_id` but NOT `user_email` (personal data).
    #[tracing::instrument(skip_all, fields(user_id = %user_id))]
    pub async fn prepare_for_verification(
        &self,
        user_id: Uuid,
        user_email: &str,
    ) -> Result<(), AppError> {
        // `.await?` -> if the repo failed, a RepoError becomes an AppError and we return.
        // Otherwise we get an `Option<EmailVerification>` to match on.
        match self.repo.find_pending_by_user(user_id).await? {
            // `if ...` after a pattern is a "match guard": this arm only matches
            // when the condition is true. Code is still valid -> nothing to do.
            Some(verification) if verification.expires_at > Utc::now() => Ok(()),

            // A pending code exists but it is expired -> replace it and resend.
            Some(verification) => {
                self.regenerate_and_send_code(verification, user_email)
                    .await
            }

            // No pending code. Before, this was an `Err(VerificationTokenNotFound)`
            // that we had to catch; now it is just a normal case.
            None => {
                let raw_token = Self::generate_token();
                let token_hash = Self::hash_token(&raw_token);
                let expires_at = Utc::now() + Duration::hours(24);

                let verification = EmailVerification::new(user_id, token_hash, expires_at);

                let created = self
                    .repo
                    .create_pending_verification_if_absent(verification)
                    .await?;
                if created {
                    self.send_code(user_email, &raw_token).await
                } else {
                    // Another request created the pending code after our lookup.
                    // Signup preparation is idempotent, so do not send a second code.
                    Ok(())
                }
            }
        }
    }

    /// Explicit resend endpoint. Unlike signup preparation, a resend must
    /// rotate and deliver a fresh code even when the current code is still valid.
    #[tracing::instrument(skip_all, fields(user_id = %user_id))]
    pub async fn resend_for_verification(
        &self,
        user_id: Uuid,
        user_email: &str,
    ) -> Result<(), AppError> {
        match self.repo.find_pending_by_user(user_id).await? {
            Some(verification) => {
                self.regenerate_and_send_code(verification, user_email)
                    .await
            }
            None => {
                let raw_token = Self::generate_token();
                let token_hash = Self::hash_token(&raw_token);
                let expires_at = Utc::now() + Duration::hours(24);
                let verification = EmailVerification::new(user_id, token_hash, expires_at);

                let created = self
                    .repo
                    .create_pending_verification_if_absent(verification)
                    .await?;
                if !created {
                    return Err(AppError::Verification(VerificationError::InvalidToken));
                }

                self.send_code(user_email, &raw_token).await
            }
        }
    }

    /// Dedicated entry point for Login guard when `!is_account_active`.
    #[tracing::instrument(skip_all, fields(user_id = %user_id))]
    pub async fn handle_unverified_login_attempt(
        &self,
        user_id: Uuid,
        user_email: &str,
    ) -> Result<(), AppError> {
        match self.repo.find_pending_by_user(user_id).await? {
            // Token is active & valid -> Ok, the handler answers 403 AccountNotVerified.
            Some(verification) if verification.expires_at > Utc::now() => Ok(()),

            // Token is expired -> regenerate, update DB, and resend email.
            Some(verification) => {
                self.regenerate_and_send_code(verification, user_email)
                    .await
            }

            // Token record was purged by the 72h worker or is missing -> delete the orphaned user.
            None => {
                self.repo.delete_unverified_user(user_id).await?;

                // A business event worth a log line (note: no email in it).
                tracing::info!("orphaned unverified user deleted: no pending verification");

                // Fail with InvalidCredentials so the UI prompts re-registration.
                // Here `Err` is intentional control flow, not a technical failure.
                Err(AppError::Auth(AuthError::InvalidCredentials))
            }
        }
    }

    async fn send_code(&self, email: &str, raw_token: &str) -> Result<(), AppError> {
        let message = EmailMessage {
            from: self.email_registration_from.clone(),
            to: vec![email.to_string()],
            subject: "Barberaus Email Verification".to_string(),
            text_body: Some(format!("Your verification code is: {}", raw_token)),
            html_body: None,
        };
        self.email_sender.send(message).await
    }

    #[tracing::instrument(skip_all, fields(user_id = %user_id))]
    pub async fn verify(&self, user_id: Uuid, raw_token: &str) -> Result<(), AppError> {
        let token_hash = Self::hash_token(raw_token);

        // `None` here means "no such code for this user" -> business meaning: invalid token.
        // `.ok_or(x)` turns `Option<T>` into `Result<T, X>`: `Some(v)` -> `Ok(v)`, `None` -> `Err(x)`.
        let verification = self
            .repo
            .find_by_token_hash_and_user_id(&user_id, &token_hash)
            .await?
            .ok_or(AppError::Verification(VerificationError::InvalidToken))?;

        if verification.verified_at.is_some() {
            return Err(AppError::Verification(VerificationError::InvalidToken));
        }

        if verification.expires_at < Utc::now() {
            return Err(AppError::Verification(VerificationError::Expired));
        }

        // The repo reports WHAT happened; the service decides which error it is.
        // `match` forces us to handle every variant: add a new outcome and the
        // compiler tells us where we forgot it.
        match self
            .repo
            .verify_and_activate_user(verification.id, user_id, &verification.token_hash)
            .await?
        {
            ActivationOutcome::Activated => {
                tracing::info!("email verified, account activated");
                Ok(())
            }
            ActivationOutcome::VerificationAlreadyUsed => {
                Err(AppError::Verification(VerificationError::InvalidToken))
            }
            ActivationOutcome::AccountAlreadyActive => {
                Err(AppError::Conflict(ConflictKind::AccountAlreadyVerified))
            }
        }
    }

    async fn regenerate_and_send_code(
        &self,
        verification: EmailVerification,
        user_email: &str,
    ) -> Result<(), AppError> {
        let raw_token = Self::generate_token();
        let token_hash = Self::hash_token(&raw_token);

        let replaced = self
            .repo
            .replace_pending_verification(
                verification.user_id,
                verification.id,
                &verification.token_hash,
                &token_hash,
            )
            .await?;

        if !replaced {
            return Err(AppError::Verification(VerificationError::InvalidToken));
        }

        self.send_code(user_email, &raw_token).await
    }
}

#[cfg(test)]
mod tests {
    use super::{EmailMessage, EmailSender, EmailVerificationService};
    use crate::application::{
        error::AppError,
        ports::{
            email_verification_repository::{
                ActivationOutcome, EmailVerification, EmailVerificationRepo,
            },
            repo_error::RepoError,
        },
    };
    use async_trait::async_trait;
    use chrono::{Duration, Utc};
    use std::sync::{Arc, Mutex};
    use uuid::Uuid;

    #[derive(Default)]
    struct InMemoryVerificationRepo {
        pending: Mutex<Option<EmailVerification>>,
        reject_replacement: bool,
        rotate_before_replacement: bool,
        reject_creation: bool,
    }

    #[async_trait]
    impl EmailVerificationRepo for InMemoryVerificationRepo {
        async fn create_pending_verification_if_absent(
            &self,
            verification: EmailVerification,
        ) -> Result<bool, RepoError> {
            if self.reject_creation {
                let mut pending = self.pending.lock().unwrap();
                *pending = Some(EmailVerification::new(
                    verification.user_id,
                    EmailVerificationService::hash_token("concurrent-code"),
                    Utc::now() + Duration::hours(24),
                ));
                return Ok(false);
            }

            let mut pending = self.pending.lock().unwrap();
            if pending.as_ref().is_some_and(|record| {
                record.user_id == verification.user_id && record.verified_at.is_none()
            }) {
                return Ok(false);
            }

            *pending = Some(verification);
            Ok(true)
        }

        async fn find_by_token_hash(
            &self,
            token_hash: &str,
        ) -> Result<Option<EmailVerification>, RepoError> {
            Ok(self
                .pending
                .lock()
                .unwrap()
                .as_ref()
                .filter(|record| record.token_hash == token_hash)
                .cloned())
        }

        async fn find_pending_by_user(
            &self,
            user_id: Uuid,
        ) -> Result<Option<EmailVerification>, RepoError> {
            Ok(self
                .pending
                .lock()
                .unwrap()
                .as_ref()
                .filter(|record| record.user_id == user_id && record.verified_at.is_none())
                .cloned())
        }

        async fn find_by_token_hash_and_user_id(
            &self,
            user_id: &Uuid,
            token_hash: &str,
        ) -> Result<Option<EmailVerification>, RepoError> {
            Ok(self
                .pending
                .lock()
                .unwrap()
                .as_ref()
                .filter(|record| record.user_id == *user_id && record.token_hash == token_hash)
                .cloned())
        }

        async fn verify_and_activate_user(
            &self,
            _id: Uuid,
            _user_id: Uuid,
            _token_hash: &str,
        ) -> Result<ActivationOutcome, RepoError> {
            Ok(ActivationOutcome::VerificationAlreadyUsed)
        }

        async fn replace_pending_verification(
            &self,
            user_id: Uuid,
            verification_id: Uuid,
            expected_token_hash: &str,
            token_hash: &str,
        ) -> Result<bool, RepoError> {
            let mut pending = self.pending.lock().unwrap();
            let Some(record) = pending.as_mut() else {
                return Ok(false);
            };

            if self.rotate_before_replacement {
                record.token_hash = EmailVerificationService::hash_token("concurrent-code");
            }

            if self.reject_replacement
                || record.user_id != user_id
                || record.id != verification_id
                || record.token_hash != expected_token_hash
                || record.verified_at.is_some()
            {
                return Ok(false);
            }

            record.token_hash = token_hash.to_string();
            record.expires_at = Utc::now() + Duration::hours(24);
            Ok(true)
        }

        async fn delete_unverified_user(&self, _user_id: Uuid) -> Result<(), RepoError> {
            self.pending.lock().unwrap().take();
            Ok(())
        }
    }

    #[derive(Default)]
    struct RecordingEmailSender {
        messages: Mutex<Vec<EmailMessage>>,
    }

    #[async_trait]
    impl EmailSender for RecordingEmailSender {
        async fn send(&self, message: EmailMessage) -> Result<(), AppError> {
            self.messages.lock().unwrap().push(message);
            Ok(())
        }
    }

    fn build_service(
        pending: Option<EmailVerification>,
    ) -> (
        EmailVerificationService,
        Arc<InMemoryVerificationRepo>,
        Arc<RecordingEmailSender>,
    ) {
        let repo = Arc::new(InMemoryVerificationRepo {
            pending: Mutex::new(pending),
            reject_replacement: false,
            rotate_before_replacement: false,
            reject_creation: false,
        });
        let sender = Arc::new(RecordingEmailSender::default());
        let service = EmailVerificationService::new(
            repo.clone(),
            sender.clone(),
            "noreply@example.com".to_string(),
        );

        (service, repo, sender)
    }

    fn assert_email_matches_stored_code(
        sender: &RecordingEmailSender,
        verification: &EmailVerification,
        expected_email: &str,
    ) {
        let messages = sender.messages.lock().unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].to, vec![expected_email.to_string()]);

        let body = messages[0].text_body.as_deref().unwrap();
        let code = body.strip_prefix("Your verification code is: ").unwrap();
        assert_eq!(
            EmailVerificationService::hash_token(code),
            verification.token_hash
        );
    }

    #[tokio::test]
    async fn explicit_resend_rotates_an_unexpired_code_and_sends_the_new_code() {
        let user_id = Uuid::new_v4();
        let previous = EmailVerification::new(
            user_id,
            EmailVerificationService::hash_token("previous-code"),
            Utc::now() + Duration::hours(8),
        );
        let previous_hash = previous.token_hash.clone();
        let previous_id = previous.id;
        let previous_expiry = previous.expires_at;
        let (service, repo, sender) = build_service(Some(previous));

        service
            .resend_for_verification(user_id, "client@example.com")
            .await
            .unwrap();

        let current = repo.pending.lock().unwrap().clone().unwrap();
        assert_eq!(current.id, previous_id);
        assert_ne!(current.token_hash, previous_hash);
        assert!(current.expires_at > previous_expiry);
        assert_email_matches_stored_code(&sender, &current, "client@example.com");
    }

    #[tokio::test]
    async fn explicit_resend_creates_and_sends_a_code_when_no_pending_record_exists() {
        let user_id = Uuid::new_v4();
        let (service, repo, sender) = build_service(None);

        service
            .resend_for_verification(user_id, "client@example.com")
            .await
            .unwrap();

        let created = repo.pending.lock().unwrap().clone().unwrap();
        assert_eq!(created.user_id, user_id);
        assert!(created.expires_at > Utc::now());
        assert_email_matches_stored_code(&sender, &created, "client@example.com");
    }

    #[tokio::test]
    async fn explicit_resend_does_not_send_when_pending_code_changes_after_lookup() {
        let user_id = Uuid::new_v4();
        let existing = EmailVerification::new(
            user_id,
            EmailVerificationService::hash_token("previous-code"),
            Utc::now() + Duration::hours(8),
        );
        let repo = Arc::new(InMemoryVerificationRepo {
            pending: Mutex::new(Some(existing)),
            reject_replacement: false,
            rotate_before_replacement: true,
            reject_creation: false,
        });
        let sender = Arc::new(RecordingEmailSender::default());
        let service = EmailVerificationService::new(
            repo.clone(),
            sender.clone(),
            "noreply@example.com".to_string(),
        );

        let result = service
            .resend_for_verification(user_id, "client@example.com")
            .await;

        assert!(matches!(
            result,
            Err(AppError::Verification(
                crate::application::error::VerificationError::InvalidToken
            ))
        ));
        assert!(sender.messages.lock().unwrap().is_empty());
        assert_eq!(
            repo_pending_hash(&repo),
            EmailVerificationService::hash_token("concurrent-code")
        );
    }

    #[tokio::test]
    async fn explicit_resend_does_not_create_a_second_pending_code() {
        let user_id = Uuid::new_v4();
        let repo = Arc::new(InMemoryVerificationRepo {
            pending: Mutex::new(None),
            reject_replacement: false,
            rotate_before_replacement: false,
            reject_creation: true,
        });
        let sender = Arc::new(RecordingEmailSender::default());
        let service = EmailVerificationService::new(
            repo.clone(),
            sender.clone(),
            "noreply@example.com".to_string(),
        );

        let result = service
            .resend_for_verification(user_id, "client@example.com")
            .await;

        assert!(matches!(
            result,
            Err(AppError::Verification(
                crate::application::error::VerificationError::InvalidToken
            ))
        ));
        assert!(sender.messages.lock().unwrap().is_empty());
        assert_eq!(
            repo_pending_hash(&repo),
            EmailVerificationService::hash_token("concurrent-code")
        );
    }

    fn repo_pending_hash(repo: &InMemoryVerificationRepo) -> String {
        repo.pending.lock().unwrap().as_ref().unwrap().token_hash.clone()
    }

    #[tokio::test]
    async fn signup_preparation_does_not_resend_an_unexpired_code() {
        let user_id = Uuid::new_v4();
        let existing = EmailVerification::new(
            user_id,
            EmailVerificationService::hash_token("existing-code"),
            Utc::now() + Duration::hours(8),
        );
        let (service, _repo, sender) = build_service(Some(existing));

        service
            .prepare_for_verification(user_id, "client@example.com")
            .await
            .unwrap();

        assert!(sender.messages.lock().unwrap().is_empty());
    }
}
