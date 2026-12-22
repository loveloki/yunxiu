use std::{
    collections::BTreeMap,
    fmt::{self, Debug},
    path::Path,
};

use serde::Deserialize;

const REDACTED: &str = "[REDACTED]";

#[derive(Clone, Deserialize)]
#[serde(transparent)]
pub struct SecretString(String);

impl SecretString {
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

const CREDENTIALS_FILE_NAME: &str = "credentials.toml";

impl Secrets {
    // load credentials from path
    pub fn load_from_dir(dir: impl AsRef<Path>) -> Result<Self, Box<dyn std::error::Error>> {
        let path = dir.as_ref().join(CREDENTIALS_FILE_NAME);
        let raw = std::fs::read_to_string(&path)?;

        Ok(toml::from_str(&raw)?)
    }

    pub fn provider_api_key(&self, provider: &str) -> Result<&SecretString, String> {
        self.providers
            .get(provider)
            .map(|p| &p.api_key)
            .filter(|p| !p.is_empty())
            .ok_or_else(|| format!("missing api_key for provider: {provider}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_redacts_secret_string() {
        let input = SecretString("sk-12345".to_string());
        let formatted = format!("{input:?}");

        assert_eq!(formatted, "[REDACTED]");
        assert!(!formatted.contains("sk-12345"));
    }

    #[test]
    fn expose_trims_whitespace() {
        let input = SecretString("  sk-12345  ".to_string());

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
        assert!(secrets.provider_api_key("empty").is_err());
        assert!(secrets.provider_api_key("blank").is_err());
        assert!(secrets.provider_api_key("missing").is_err());
        assert!(!format!("{secrets:?}").contains("sk-a"));
    }
}
