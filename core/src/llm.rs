use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{
    config::{API, Provider},
    secrets::SecretString,
};

#[derive(Debug)]
pub struct LlmClient {
    http: reqwest::Client,
    api_key: SecretString,
    provider: Provider,
}

#[derive(Debug, Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: Vec<RequestMessage<'a>>,
}

#[derive(Debug, Serialize)]
struct RequestMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Debug)]
pub struct ChatReply {
    pub content: String,
    pub reasoning: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ResponseMessage {
    content: Option<String>,
    reasoning_content: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: ResponseMessage,
}

#[derive(Debug, Deserialize)]
pub struct OpenAiModelList {
    pub data: Vec<OpenAiModel>,
    pub object: String,
}

#[derive(Debug, Deserialize)]
pub struct OpenAiModel {
    pub owned_by: String,
    pub object: String,
    pub id: String,
}

#[derive(Debug, Deserialize)]
pub struct Model {
    pub owned_by: String,
    pub id: String,
}

impl From<OpenAiModel> for Model {
    fn from(model: OpenAiModel) -> Self {
        Self {
            owned_by: model.owned_by,
            id: model.id,
        }
    }
}

impl LlmClient {
    pub fn new(provider: Provider, api_key: SecretString) -> Self {
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(60))
            .build()
            .expect("failed to build reqwest client");

        Self {
            api_key,
            provider,
            http,
        }
    }

    pub async fn chat(&self, content: &str) -> Result<ChatReply, Box<dyn std::error::Error>> {
        match self.provider.api {
            API::OpenAiCompletions => self.chat_openai_completions(content).await,
        }
    }

    pub async fn list_models(&self) -> Result<Vec<Model>, Box<dyn std::error::Error>> {
        match self.provider.api {
            API::OpenAiCompletions => self.list_models_openai().await,
        }
    }

    /// get model list
    async fn list_models_openai(&self) -> Result<Vec<Model>, Box<dyn std::error::Error>> {
        let url = format!("{}/models", self.provider.base_url.trim_end_matches("/"));

        let resp = self
            .http
            .get(&url)
            .bearer_auth(self.api_key.expose())
            .send()
            .await?;

        let status = resp.status();

        if !status.is_success() {
            let err_body = resp.text().await.unwrap_or_default();

            return Err(format!("HTTP {status} from {url}: {err_body}").into());
        }

        let data: OpenAiModelList = resp.json().await?;

        let models = data.data.into_iter().map(Model::from).collect();

        Ok(models)
    }

    pub async fn chat_openai_completions(
        &self,
        content: &str,
    ) -> Result<ChatReply, Box<dyn std::error::Error>> {
        let url = format!(
            "{}/chat/completions",
            self.provider.base_url.trim_end_matches("/")
        );

        let body = ChatRequest {
            model: &self.provider.model,
            messages: vec![RequestMessage {
                content,
                role: "user",
            }],
        };

        let resp = self
            .http
            .post(&url)
            .bearer_auth(self.api_key.expose())
            .json(&body)
            .send()
            .await?;

        let status = resp.status();

        if !status.is_success() {
            let err_body = resp.text().await.unwrap_or_default();

            return Err(format!("HTTP {status} from {url}: {err_body}").into());
        }

        let data: ChatResponse = resp.json().await?;

        let message = data
            .choices
            .into_iter()
            .next()
            .map(|c| c.message)
            .ok_or("empty choices from model")?;

        let content = message.content.ok_or("empty content from model")?;

        Ok(ChatReply {
            content,
            reasoning: message.reasoning_content,
        })
    }
}
