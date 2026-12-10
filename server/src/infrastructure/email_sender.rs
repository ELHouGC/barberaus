use crate::application::{
    error::AppError,
    services::email_verification::{EmailMessage, EmailSender},
};
use async_trait::async_trait;
use resend_rs::{Resend, types::CreateEmailBaseOptions};

#[derive(Clone, Default)]
pub struct ConsoleEmailSender;

#[async_trait]
impl EmailSender for ConsoleEmailSender {
    async fn send(&self, message: EmailMessage) -> Result<(), AppError> {
        println!(
            "\n================= EMAIL =================\n\\
            From: {}\\nTo: {}\\nSubject: {}\\n------------------------------------------\n\\
            {}\\n==========================================\\n",
            message.from,
            message.to.join(", "),
            message.subject,
            message.text_body.as_deref().unwrap_or(""),
        );
        Ok(())
    }
}

#[derive(Clone)]
pub struct ResendEmailSender {
    client: Resend,
}

impl ResendEmailSender {
    pub fn new(api_key: &str) -> Self {
        Self {
            client: Resend::new(api_key),
        }
    }
}

/// Preserve the distinction between a temporary provider outage and a
/// permanent/configuration or unexpected response.
///
/// Resend's SDK exposes transport failures separately from API responses.
/// Connectivity/timeouts, HTTP 408/429 and provider 5xx are temporary and map
/// to the email-provider 503 contract. Authentication/validation/other 4xx,
/// response parsing failures and unexpected SDK errors remain internal errors.
fn map_resend_error(error: resend_rs::Error) -> AppError {
    let is_temporary = match &error {
        resend_rs::Error::Http(source) => source.is_connect() || source.is_timeout(),
        resend_rs::Error::Resend(response) => {
            matches!(response.status_code, 408 | 429) || response.status_code >= 500
        }
        resend_rs::Error::RateLimit { .. } => true,
        resend_rs::Error::Parse { .. } | resend_rs::Error::Other(_) => false,
    };

    if is_temporary {
        AppError::unavailable("email_provider", error)
    } else {
        AppError::internal(error)
    }
}

#[async_trait]
impl EmailSender for ResendEmailSender {
    async fn send(&self, message: EmailMessage) -> Result<(), AppError> {
        let to = message.to.iter().map(String::as_str).collect::<Vec<_>>();
        let mut options = CreateEmailBaseOptions::new(&message.from, to, &message.subject);

        if let Some(text) = message.text_body.clone() {
            options = options.with_text(&text);
        }
        if let Some(html) = message.html_body.clone() {
            options = options.with_html(&html);
        }

        self.client
            .emails
            .send(options)
            .await
            .map_err(map_resend_error)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::map_resend_error;
    use crate::application::error::AppError;

    fn provider_error(status_code: u16) -> resend_rs::Error {
        resend_rs::Error::Resend(resend_rs::types::ErrorResponse {
            status_code,
            message: "provider response".to_string(),
            name: "provider_error".to_string(),
        })
    }

    #[test]
    fn temporary_provider_responses_map_to_service_unavailable() {
        for status_code in [408, 429, 500, 502, 503, 504] {
            assert!(matches!(
                map_resend_error(provider_error(status_code)),
                AppError::Unavailable {
                    dependency: "email_provider",
                    ..
                }
            ));
        }
    }

    #[test]
    fn permanent_provider_responses_remain_internal_errors() {
        for status_code in [400, 401, 403, 404, 409, 422] {
            assert!(matches!(
                map_resend_error(provider_error(status_code)),
                AppError::Internal(_)
            ));
        }
    }

    #[test]
    fn sdk_rate_limit_maps_to_service_unavailable() {
        let error = resend_rs::Error::RateLimit {
            ratelimit_limit: Some(10),
            ratelimit_remaining: Some(0),
            ratelimit_reset: Some(1),
        };

        assert!(matches!(
            map_resend_error(error),
            AppError::Unavailable {
                dependency: "email_provider",
                ..
            }
        ));
    }
}
