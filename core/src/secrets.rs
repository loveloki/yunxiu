use std::{
    collections::BTreeMap,
    fmt::{self, Debug},
    io,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use thiserror::Error;

const REDACTED: &str = "[REDACTED]";

#[derive(Clone, Deserialize)]
#[serde(transparent)]
pub struct SecretString(String);

impl SecretString {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        self.0.trim()
    }

    pub fn is_empty(&self) -> bool {
        self.expose().is_empty()
    }
}

impl Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED)
    }
}

#[derive(Debug, Deserialize)]
pub struct Secrets {
    #[serde(default)]
    pub providers: BTreeMap<String, ProviderSecret>,
}

#[derive(Debug, Deserialize)]
pub struct ProviderSecret {
    pub api_key: SecretString,
}

#[derive(Debug, Error)]
pub enum SecretsError {
    #[error("failed to read credentials file {}", path.display())]
    ReadFile {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("failed to parse credentials file {}", path.display())]
    Parse {
        path: PathBuf,
        source: toml::de::Error,
    },
    #[error("missing api_key for provider: {0}")]
    MissingApiKey(String),
}

const CREDENTIALS_FILE_NAME: &str = "credentials.toml";

impl Secrets {
    // load credentials from path
    pub fn load_from_dir(dir: impl AsRef<Path>) -> Result<Self, SecretsError> {
        let path = dir.as_ref().join(CREDENTIALS_FILE_NAME);
        let raw = std::fs::read_to_string(&path).map_err(|source| SecretsError::ReadFile {
            path: path.clone(),
            source,
        })?;

        toml::from_str(&raw).map_err(|source| SecretsError::Parse { path, source })
    }

    pub fn provider_api_key(&self, provider: &str) -> Result<&SecretString, SecretsError> {
        self.providers
            .get(provider)
            .map(|p| &p.api_key)
            .filter(|p| !p.is_empty())
            .ok_or_else(|| SecretsError::MissingApiKey(provider.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;

    #[test]
    fn debug_redacts_secret_string() {
        let input = SecretString::new("sk-12345");
        let formatted = format!("{input:?}");

        assert_eq!(formatted, "[REDACTED]");
        assert!(!formatted.contains("sk-12345"));
    }

    #[test]
    fn expose_trims_whitespace() {
        let input = SecretString::new("  sk-12345  ");

        assert_eq!(input.expose(), "sk-12345");
        assert!(!input.is_empty());
    }

    #[test]
    fn provider_api_key_resolves_or_fails_fast() {
        let input = r#"
          [providers.ok]
          api_key = "sk-a"

          [providers.empty]
          api_key = ""

          [providers.blank]
          api_key = "  "
        "#;

        let secrets: Secrets = toml::from_str(input).unwrap();

        assert_eq!(secrets.provider_api_key("ok").unwrap().expose(), "sk-a");
        assert!(!format!("{secrets:?}").contains("sk-a"));
        assert!(secrets.provider_api_key("empty").is_err());
        assert!(secrets.provider_api_key("blank").is_err());
        assert_matches!(
            secrets.provider_api_key("missing"),
            Err(SecretsError::MissingApiKey(_))
        );
    }
}
