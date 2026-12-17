use std::{collections::BTreeMap, path::Path};

use serde::Deserialize;

// 供应商类型
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    #[default]
    #[serde(rename = "openai-completions")]
    OpenAiCompletions,
}

// 具体的供应商需要提供的配置
#[derive(Debug, Deserialize)]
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

impl Config {
    // 从指定路径加载配置文件
    pub fn load_from_dir(dir: impl AsRef<Path>) -> Result<Self, Box<dyn std::error::Error>> {
        let path = dir.as_ref().join("config.toml");
        let raw = std::fs::read_to_string(&path)?;

        Ok(toml::from_str(&raw)?)
    }
}
