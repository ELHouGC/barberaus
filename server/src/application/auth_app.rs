// application/services/auth_app.rs
//
// Authentication orchestration. Account identity comes from credentials;
// barber capability is resolved separately from the normalized ownership relation.

use std::sync::Arc;
use uuid::Uuid;

use crate::{
    application::{
        error::{AppError, AuthError, ConflictKind, Resource},
        ports::auth_repository::{UserAuthRepository, UserCredentialsRecord},
        services::{
            email_verification::EmailVerificationService,
            password_hasher_service::PasswordHasherService,
            verification_recovery::VerificationRecoveryService,
        },
    },
    cqrs::UserCqrsFramework,
    domain::user::account_aggregate::UserAccountCommand,
    transport::dto::auth::{
        LoginRequest, MessageResponse, ResendVerificationRequest, SignupRequest, SignupResponse,
        VerifyEmailRequest,
    },
};

#[derive(Clone)]
pub struct AuthApp {
    pub auth_repo: Arc<dyn UserAuthRepository>,
    pub password_hasher: Arc<dyn PasswordHasherService>,
    pub user_cqrs_framework: Arc<UserCqrsFramework>,
    pub email_verification_service: Arc<EmailVerificationService>,
    pub verification_recovery: Arc<VerificationRecoveryService>,
}

impl AuthApp {
    pub fn new(
        auth_repo: Arc<dyn UserAuthRepository>,
        password_hasher: Arc<dyn PasswordHasherService>,
        user_cqrs_framework: Arc<UserCqrsFramework>,
        email_verification_service: Arc<EmailVerificationService>,
        verification_recovery: Arc<VerificationRecoveryService>,
    ) -> Self {
        Self {
            auth_repo,
            password_hasher,
            user_cqrs_framework,
            email_verification_service,
            verification_recovery,
        }
    }

    #[tracing::instrument(skip_all, fields(user_id = tracing::field::Empty))]
    pub async fn signup(&self, payload: SignupRequest) -> Result<SignupResponse, AppError> {
        let password_hash = self.password_hasher.hash(payload.password).await?;
        let user_id = Uuid::new_v4();
        tracing::Span::current().record("user_id", tracing::field::display(user_id));

        let record = UserCredentialsRecord {
            user_id,
            email: payload.email.clone(),
            password_hash,
            full_name: payload.full_name.clone(),
            is_account_active: false,
        };

        self.auth_repo.create_user(record).await?;

        let command_result = self
            .user_cqrs_framework
            .execute(
                &user_id.to_string(),
                UserAccountCommand::RegisterUser {
                    user_id,
                    email: payload.email.clone(),
                    full_name: payload.full_name,
                    date_of_birth: payload.date_of_birth,
                    gender: payload.gender,
                },
            )
            .await;

        if let Err(err) = command_result {
            tracing::warn!("RegisterUser command failed, rolling back user credentials");

            if let Err(rollback_err) = self.auth_repo.delete_user(user_id).await {
                tracing::error!(error = ?rollback_err, "CRITICAL: failed to roll back user credentials after CQRS failure");
            }

            return Err(err.into());
        }

        self.email_verification_service
            .prepare_for_verification(user_id, &payload.email)
            .await?;

        Ok(SignupResponse {
            message: "Registration successful. Please check your email for your verification code."
                .to_string(),
            user_id,
        })
    }

    #[tracing::instrument(skip_all, fields(user_id = %payload.user_id))]
    pub async fn verify_email(&self, payload: VerifyEmailRequest) -> Result<Uuid, AppError> {
        let user_id = payload.user_id;

        self.email_verification_service
            .verify(user_id, &payload.code)
            .await?;

        self.verification_recovery.try_process_user(user_id).await;

        // Keep the account existence check at this boundary; capability is queried
        // separately when the session response is assembled.
        let _user = self
            .auth_repo
            .find_by_id(user_id)
            .await?
            .ok_or(AppError::NotFound(Resource::User))?;

        Ok(user_id)
    }

    #[tracing::instrument(skip_all, fields(user_id = %payload.user_id))]
    pub async fn resend_verification(
        &self,
        payload: ResendVerificationRequest,
    ) -> Result<MessageResponse, AppError> {
        let user = self
            .auth_repo
            .find_by_id(payload.user_id)
            .await?
            .ok_or(AppError::NotFound(Resource::User))?;
        if user.is_account_active {
            return Err(AppError::Conflict(ConflictKind::AccountAlreadyVerified));
        }
        self.email_verification_service
            .resend_for_verification(user.user_id, &user.email)
            .await?;

        Ok(MessageResponse {
            message: "Verification code resent successfully.".to_string(),
        })
    }

    #[tracing::instrument(skip_all, fields(user_id = tracing::field::Empty))]
    pub async fn login(&self, payload: LoginRequest) -> Result<Uuid, AppError> {
        let user = self
            .auth_repo
            .find_by_email(&payload.email)
            .await?
            .ok_or(AppError::Auth(AuthError::InvalidCredentials))?;
        tracing::Span::current().record("user_id", tracing::field::display(user.user_id));

        let is_valid = self
            .password_hasher
            .verify(payload.password, user.password_hash)
            .await?;

        if !is_valid {
            tracing::info!("login rejected: wrong password");
            return Err(AppError::Auth(AuthError::InvalidCredentials));
        }

        if !user.is_account_active {
            self.email_verification_service
                .handle_unverified_login_attempt(user.user_id, &user.email)
                .await?;

            return Err(AppError::Auth(AuthError::AccountNotVerified {
                user_id: user.user_id,
            }));
        }

        Ok(user.user_id)
    }

    /// Resolve capability from the canonical optional ownership association.
    #[tracing::instrument(skip_all, fields(user_id = %user_id))]
    pub async fn owns_barber_profile(&self, user_id: Uuid) -> Result<bool, AppError> {
        self.auth_repo.owns_barber_profile(user_id).await
    }
}
