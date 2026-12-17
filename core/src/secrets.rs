use std::{
    collections::BTreeMap,
    fmt::{self, Debug},
    path::Path,
};

use serde::Deserialize;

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
        f.write_str("[REDACTED]")
    }
}

#[derive(Debug, Deserialize)]
pub struct Secrets {
    #[serde(default)]
    pub providers: BTreeMap<String, ProviderSecret>,
}

#[derive(Deserialize)]
pub struct ProviderSecret {
    pub api_key: SecretString,
}

impl Secrets {
    // load credentials from path
    pub fn load_from_dir(dir: impl AsRef<Path>) -> Result<Self, Box<dyn std::error::Error>> {
        let path = dir.as_ref().join("credentials.toml");
        let raw = std::fs::read_to_string(&path)?;

        Ok(toml::from_str(&raw)?)
    }

    pub fn provider_api_key(&self, provider: &str) -> Option<&SecretString> {
        self.providers
            .get(provider)
            .map(|p| &p.api_key)
            .filter(|p| !p.is_empty())
    }
}

// Rewrite `debug` to prevent it from being printed.
impl Debug for ProviderSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProviderSecret")
            .field("api_key", &"[REDACTED]")
            .finish()
    }
}
