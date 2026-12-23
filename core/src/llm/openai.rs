use serde::{Deserialize, Serialize};

use super::{ChatReply, LlmError, Model};

use super::LlmClient;

#[derive(Debug, Serialize)]
struct RequestMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Debug, Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: Vec<RequestMessage<'a>>,
}

#[derive(Debug, Deserialize)]
pub struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
struct OpenAiModelList {
    data: Vec<OpenAiModel>,
}

#[derive(Debug, Deserialize)]
pub struct OpenAiModel {
    pub owned_by: String,
    pub object: String,
    pub id: String,
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: ResponseMessage,
}

#[derive(Debug, Deserialize)]
struct ResponseMessage {
    content: Option<String>,
    reasoning_content: Option<String>,
}

const CHAT_COMPLETIONS: &str = "chat/completions";
const MODELS: &str = "models";

// 获取当前配置服务商支持的模型列表
pub(super) async fn list_models(llm_client: &LlmClient) -> Result<Vec<Model>, LlmError> {
    let url = endpoint_url(&llm_client.provider.base_url, MODELS);

    let resp = llm_client
        .http
        .get(&url)
        .bearer_auth(llm_client.api_key.expose())
        .send()
        .await?;

    let status = resp.status();

    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();

        return Err(LlmError::HttpStatus {
            status: status.as_u16(),
            url,
            body,
        });
    }

    let data: OpenAiModelList = resp.json().await?;

    let models = data.data.into_iter().map(Model::from).collect();

    Ok(models)
}

// 发送单次非流式对话请求
pub(super) async fn chat_completions(
    llm_client: &LlmClient,
    content: &str,
) -> Result<ChatReply, LlmError> {
    let url = endpoint_url(&llm_client.provider.base_url, CHAT_COMPLETIONS);

    let body = ChatRequest {
        model: &llm_client.provider.model,
        messages: vec![RequestMessage {
            content,
            role: "user",
        }],
    };

    let resp = llm_client
        .http
        .post(&url)
        .bearer_auth(llm_client.api_key.expose())
        .json(&body)
        .send()
        .await?;

    let status = resp.status();

    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();

        return Err(LlmError::HttpStatus {
            status: status.as_u16(),
            url,
            body,
        });
    }

    let data: ChatResponse = resp.json().await?;

    let message = data
        .choices
        .into_iter()
        .next()
        .map(|c| c.message)
        .ok_or(LlmError::EmptyChoices)?;

    let content = message.content.ok_or(LlmError::EmptyContent)?;

    Ok(ChatReply {
        content,
        reasoning: message.reasoning_content,
    })
}

fn endpoint_url(base_url: &str, path: &str) -> String {
    format!("{}/{path}", base_url.trim_end_matches('/'))
}
