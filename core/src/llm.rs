use crate::{config::Provider, secrets::SecretString};

#[derive(Debug)]
pub struct LlmClient {
    api_key: SecretString,
    provider: Provider,
}

impl LlmClient {
    pub fn new(provider: Provider, api_key: SecretString) -> Self {
        Self { api_key, provider }
    }
}
