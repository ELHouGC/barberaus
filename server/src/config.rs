#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppEnvironment {
    Development,
    Production,
}

impl AppEnvironment {
    pub fn from_env() -> Self {
        match std::env::var("ENV").as_deref() {
            Ok("development") => Self::Development,
            Ok("production") => Self::Production,
            _ => panic!("ENV must be set to either 'development' or 'production'"),
        }
    }
}
#[derive(Clone)]
pub struct Config {
    pub jwt_secret: String,
    pub environment: AppEnvironment,
    pub nominatim_base_url: Option<String>,
    /// Trust CF-IPCountry only when requests are guaranteed to pass through Cloudflare.
    pub trust_cloudflare_ip_country: bool,
}

impl Config {
    pub fn from_env() -> Self {
        let jwt_secret = std::env::var("JWT_SECRET").expect("JWT_SECRET must be set");

        assert!(
            !jwt_secret.trim().is_empty(),
            "JWT_SECRET must not be empty"
        );

        assert!(
            jwt_secret.as_bytes().len() >= 32,
            "JWT_SECRET must be at least 32 bytes for HS256"
        );

        let nominatim_base_url = std::env::var("NOMINATIM_BASE_URL")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());

        let trust_cloudflare_ip_country = std::env::var("TRUST_CLOUDFLARE_IP_COUNTRY")
            .map(|value| value.trim().eq_ignore_ascii_case("true"))
            .unwrap_or(false);

        Self {
            jwt_secret,
            environment: AppEnvironment::from_env(),
            nominatim_base_url,
            trust_cloudflare_ip_country,
        }
    }
}
