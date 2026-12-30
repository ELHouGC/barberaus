use serde::{Deserialize, Serialize};

/// The workspace selected for one authenticated session.
///
/// This is deliberately separate from account capabilities: a user may own a
/// barber profile while continuing to use the client workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ActiveWorkspace {
    Client,
    Barber,
}

impl Default for ActiveWorkspace {
    fn default() -> Self {
        Self::Client
    }
}

#[cfg(test)]
mod tests {
    use super::ActiveWorkspace;

    #[test]
    fn workspace_values_use_the_api_and_token_contract() {
        assert_eq!(
            serde_json::to_string(&ActiveWorkspace::Client).unwrap(),
            "\"CLIENT\""
        );
        assert_eq!(
            serde_json::to_string(&ActiveWorkspace::Barber).unwrap(),
            "\"BARBER\""
        );
    }
}
