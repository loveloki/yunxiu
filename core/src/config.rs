use std::{
    collections::BTreeMap,
    env, io,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use thiserror::Error;

// 供应商类型
#[derive(Debug, Default, Deserialize, Clone)]
#[serde(rename_all = "lowercase")]
pub enum API {
    #[default]
    #[serde(rename = "openai-completions")]
    OpenAiCompletions,
}

// 具体的供应商需要提供的配置
#[derive(Debug, Deserialize, Clone)]
pub struct Provider {
    #[serde(default)]
    pub api: API,
    pub base_url: String,
    pub model: String,
}

#[derive(Debug, Deserialize)]
pub struct Config {
    pub default_provider: String,
    pub providers: BTreeMap<String, Provider>,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("failed to read config file {}", path.display())]
    ReadFile {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("failed to parse config file {}", path.display())]
    Parse {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
    #[error("home dir not found")]
    HomeDirNotFound,
    #[error("unknown provider: {0}")]
    UnknownProvider(String),
}

pub const DEFAULT_HOME_DIR: &str = ".yunxiu";
const CONFIG_FILE_NAME: &str = "config.toml";

impl Config {
    pub fn load_from_dir(dir: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let path = dir.as_ref().join(CONFIG_FILE_NAME);
        let raw = std::fs::read_to_string(&path).map_err(|source| ConfigError::ReadFile {
            path: path.clone(),
            source,
        })?;

        toml::from_str(&raw).map_err(|source| ConfigError::Parse { path, source })
    }

    pub fn resolve_home(override_dir: Option<&Path>) -> Result<PathBuf, ConfigError> {
        let home = env::home_dir();
        Self::resolve_home_with(override_dir, home)
    }

    fn resolve_home_with(
        override_dir: Option<&Path>,
        home_dir: Option<PathBuf>,
    ) -> Result<PathBuf, ConfigError> {
        let home = || home_dir.ok_or(ConfigError::HomeDirNotFound);
        match override_dir.filter(|p| !p.as_os_str().is_empty()) {
            Some(dir) => match dir.strip_prefix("~") {
                Ok(rest) if rest.as_os_str().is_empty() => home(),
                Ok(rest) => Ok(home()?.join(rest)),
                Err(_) => Ok(dir.to_path_buf()),
            },
            None => Ok(home()?.join(DEFAULT_HOME_DIR)),
        }
    }

    pub fn resolve_provider(&self, provider: &str) -> Result<&Provider, ConfigError> {
        self.providers
            .get(provider)
            .ok_or_else(|| ConfigError::UnknownProvider(provider.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;

    #[test]
    fn resolve_home_when_missing() {
        let result = Config::resolve_home_with(Some(Path::new("./.yunxiu")), None);
        assert_eq!(result.unwrap(), Path::new("./.yunxiu"));

        let err = Config::resolve_home_with(Some(Path::new("~")), None).unwrap_err();
        assert_matches!(err, ConfigError::HomeDirNotFound);

        let err = Config::resolve_home_with(Some(Path::new("~/.yunxiu")), None).unwrap_err();
        assert_matches!(err, ConfigError::HomeDirNotFound);

        let err = Config::resolve_home_with(None, None).unwrap_err();
        assert_matches!(err, ConfigError::HomeDirNotFound);
    }

    #[test]
    fn resolve_home_with_env() {
        let home_dir = || Some(PathBuf::from("/fake/home/"));

        let result = Config::resolve_home_with(None, home_dir());
        assert_eq!(result.unwrap(), Path::new("/fake/home/.yunxiu"));

        let result = Config::resolve_home_with(Some(Path::new("")), home_dir());
        assert_eq!(result.unwrap(), Path::new("/fake/home/.yunxiu"));

        let result = Config::resolve_home_with(Some(Path::new("~/.yunxiu")), home_dir());
        assert_eq!(result.unwrap(), Path::new("/fake/home/.yunxiu"));

        let result = Config::resolve_home_with(Some(Path::new("~")), home_dir());
        assert_eq!(result.unwrap(), Path::new("/fake/home"));

        let result = Config::resolve_home_with(Some(Path::new("/aa/bb")), home_dir());
        assert_eq!(result.unwrap(), Path::new("/aa/bb"));

        let result = Config::resolve_home_with(Some(Path::new("~a")), home_dir());
        assert_eq!(result.unwrap(), Path::new("~a"));
    }
}
