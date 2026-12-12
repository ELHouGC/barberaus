use crate::{
    application::error::AppError,
    transport::dto::{
        avatar_url::{AvatarPolicy, AvatarUrl},
        client_profile::SignatureResponse,
    },
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    env,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

pub struct CloudinaryService {
    pub cloud_name: String,
    pub api_key: String,
    pub api_secret: String,
    http: reqwest::Client,
}

#[derive(Debug, Deserialize)]
struct DestroyResponse {
    result: Option<String>,
    error: Option<DestroyError>,
}

#[derive(Debug, Deserialize)]
struct DestroyError {
    message: Option<String>,
}

impl CloudinaryService {
    pub fn new() -> Result<Self, AppError> {
        let cloud_name = env::var("CLOUDINARY_CLOUD_NAME").map_err(|e| {
            AppError::internal(format!("Missing CLOUDINARY_CLOUD_NAME env var: {e}"))
        })?;

        let api_key = env::var("CLOUDINARY_API_KEY")
            .map_err(|e| AppError::internal(format!("Missing CLOUDINARY_API_KEY env var: {e}")))?;

        let api_secret = env::var("CLOUDINARY_API_SECRET").map_err(|e| {
            AppError::internal(format!("Missing CLOUDINARY_API_SECRET env var: {e}"))
        })?;

        Ok(Self::from_credentials(cloud_name, api_key, api_secret))
    }

    pub fn from_credentials(cloud_name: String, api_key: String, api_secret: String) -> Self {
        Self {
            cloud_name,
            api_key,
            api_secret,
            http: reqwest::Client::new(),
        }
    }

    pub fn generate_upload_signature(&self, folder: &str) -> Result<SignatureResponse, AppError> {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| AppError::internal(e))?
            .as_secs();

        // Sorted parameters: folder, then timestamp.
        let string_to_sign = format!(
            "folder={}&timestamp={}{}",
            folder, timestamp, self.api_secret
        );

        let signature = sha256_hex(string_to_sign.as_bytes());

        Ok(SignatureResponse {
            signature,
            timestamp,
            api_key: self.api_key.clone(),
            cloud_name: self.cloud_name.clone(),
            folder: folder.to_string(),
        })
    }

    /// Permanently removes the exact owner-scoped avatar asset from Cloudinary.
    ///
    /// The caller passes the original validated delivery URL, never a URL
    /// supplied independently by the client. invalidate=true asks Cloudinary
    /// to invalidate cached original and transformed CDN copies.
    pub async fn destroy_avatar(
        &self,
        asset_url: &str,
        owner: Uuid,
    ) -> Result<(), String> {
        let policy = AvatarPolicy {
            cloud_name: &self.cloud_name,
            owner,
        };
        let validated = AvatarUrl::parse(asset_url, &policy)
            .map_err(|error| format!("refusing to delete invalid avatar URL: {error}"))?;
        let public_id = validated
            .public_id()
            .map_err(|error| format!("could not derive Cloudinary public ID: {error}"))?;

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| format!("system clock error: {error}"))?
            .as_secs();

        let invalidate = "true";
        let timestamp_text = timestamp.to_string();
        let signature = sign_destroy_request(
            &public_id,
            invalidate,
            &timestamp_text,
            &self.api_secret,
        );

        let endpoint = format!(
            "https://api.cloudinary.com/v1_1/{}/image/destroy",
            self.cloud_name
        );

        let response = self
            .http
            .post(endpoint)
            .timeout(Duration::from_secs(20))
            .form(&[
                ("public_id", public_id.as_str()),
                ("timestamp", timestamp_text.as_str()),
                ("api_key", self.api_key.as_str()),
                ("signature", signature.as_str()),
                ("invalidate", invalidate),
            ])
            .send()
            .await
            .map_err(|error| format!("Cloudinary destroy request failed: {error}"))?;

        let status = response.status();
        let payload = response
            .json::<DestroyResponse>()
            .await
            .map_err(|error| format!("Cloudinary destroy response was invalid: {error}"))?;

        if !status.is_success() {
            let message = payload
                .error
                .and_then(|error| error.message)
                .unwrap_or_else(|| "provider returned a non-success response".to_string());
            return Err(format!("Cloudinary destroy HTTP {status}: {message}"));
        }

        match payload.result.as_deref() {
            // "not found" is successful for a retry: the desired remote state
            // (asset absent) already holds.
            Some("ok" | "not found") => Ok(()),
            other => Err(format!(
                "Cloudinary destroy returned unexpected result: {}",
                other.unwrap_or("missing result")
            )),
        }
    }
}

fn sha256_hex(input: &[u8]) -> String {
    format!("{:x}", Sha256::digest(input))
}

/// Upload API signatures sort all signed parameters by name and append the
/// API secret before hashing. api_key is not part of the signature.
fn sign_destroy_request(
    public_id: &str,
    invalidate: &str,
    timestamp: &str,
    api_secret: &str,
) -> String {
    let string_to_sign = format!(
        "invalidate={invalidate}&public_id={public_id}&timestamp={timestamp}{api_secret}"
    );
    sha256_hex(string_to_sign.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::{CloudinaryService, sign_destroy_request};
    use sha2::{Digest, Sha256};
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn generate_upload_signature_returns_expected_signature_and_metadata() {
        let api_secret = "test-api-secret";
        let service = CloudinaryService::from_credentials(
            "test-cloud".to_string(),
            "test-api-key".to_string(),
            api_secret.to_string(),
        );

        let response = service
            .generate_upload_signature("test-folder")
            .expect("signature generation should succeed");

        let string_to_sign = format!(
            "folder=test-folder&timestamp={}{}",
            response.timestamp, api_secret
        );
        let expected_signature = format!("{:x}", Sha256::digest(string_to_sign.as_bytes()));
        let current_timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after Unix epoch")
            .as_secs();

        assert_eq!(response.signature, expected_signature);
        assert_eq!(response.signature.len(), 64);
        assert_eq!(response.api_key, "test-api-key");
        assert_eq!(response.cloud_name, "test-cloud");
        assert_eq!(response.folder, "test-folder");
        assert!(response.timestamp <= current_timestamp);
        assert!(current_timestamp - response.timestamp <= 1);
    }

    #[test]
    fn destroy_signature_covers_sorted_public_id_invalidation_and_timestamp() {
        let signature =
            sign_destroy_request("avatars/user/avatar-id", "true", "1730000000", "secret");
        let expected = format!(
            "{:x}",
            Sha256::digest(
                b"invalidate=true&public_id=avatars/user/avatar-id&timestamp=1730000000secret"
            )
        );

        assert_eq!(signature, expected);
    }
}
