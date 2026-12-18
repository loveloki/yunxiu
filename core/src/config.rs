use std::{
    collections::BTreeMap,
    env, io,
    path::{Path, PathBuf},
};

use serde::Deserialize;

// 供应商类型
#[derive(Debug, Default, Deserialize, Clone)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    #[default]
    #[serde(rename = "openai-completions")]
    OpenAiCompletions,
}

// 具体的供应商需要提供的配置
#[derive(Debug, Deserialize, Clone)]
pub struct Provider {
    #[serde(default)]
    pub api: ProviderKind,
    pub base_url: String,
    pub model: String,
}

#[derive(Debug, Deserialize)]
pub struct Config {
    pub default_provider: String,
    pub providers: BTreeMap<String, Provider>,
}

pub const DEFAULT_HOME_DIR: &str = ".yunxiu";

impl Config {
    // load config form path
    pub fn load_from_dir(dir: impl AsRef<Path>) -> Result<Self, Box<dyn std::error::Error>> {
        let path = dir.as_ref().join("config.toml");
        let raw = std::fs::read_to_string(&path)?;

        Ok(toml::from_str(&raw)?)
    }

    pub fn resolve_home(override_dir: Option<&Path>) -> io::Result<PathBuf> {
        let home = || {
            env::home_dir()
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "home dir not found"))
        };

        match override_dir.filter(|p| !p.as_os_str().is_empty()) {
            Some(dir) => match dir.strip_prefix("~") {
                Ok(rest) if rest.as_os_str().is_empty() => home(),
                Ok(rest) => Ok(home()?.join(rest)),
                Err(_) => Ok(dir.to_path_buf()),
            },
            None => Ok(home()?.join(DEFAULT_HOME_DIR)),
        }
    }

    pub fn resolve_provider(&self, provider: &str) -> Result<&Provider, String> {
        self.providers
            .get(provider)
            .ok_or_else(|| format!("unknown provider: {provider}"))
    }
}
