use crate::{
    config::{API, Provider},
    llm::openai::OpenAiModel,
    secrets::SecretString,
};

use futures_util::Stream;
use serde::Serialize;
use std::pin::Pin;

use std::time::Duration;
use thiserror::Error;

mod openai;

#[derive(Debug)]
pub struct LlmClient {
    http: reqwest::Client,
    api_key: SecretString,
    provider: Provider,
}

#[derive(Debug)]
pub struct Model {
    pub owned_by: String,
    pub id: String,
}

#[derive(Debug)]
pub struct ChatReply {
    pub content: String,
    pub reasoning: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct OpenAiMessage<'a> {
    pub content: &'a str,
    pub role: &'a str,
}

/// 发消息的角色
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Role {
    User,
    System,
    Assistant,
}

/// 消息内容
#[derive(Debug, Clone)]
pub struct Message {
    pub role: Role,
    pub content: String,
    pub reasoning: Option<String>,
}

#[derive(Debug, Error)]
pub enum LlmError {
    #[error("HTTP request failed")]
    Http(#[from] reqwest::Error),
    #[error("HTTP {status} from {url}: {body}")]
    HttpStatus {
        status: u16,
        url: String,
        body: String,
    },
    #[error("empty choices from model")]
    EmptyChoices,
    #[error("empty content from model")]
    EmptyContent,
    #[error("SSE stream error: {0}")]
    Sse(String),
    #[error("failed to parse JSON response")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, PartialEq)]
// 流式事件
// 因为同时只会解析为其中一种，所以用枚举
pub enum ChatEvent {
    Content(String),
    Reasoning(String),
}

// 流式事件流
// Stream - 异步版的迭代器，按需产出事件或错误
// dyn Stream - 做类型擦除，隐藏底层具体流类型，方便兼容不同的 Stream
// Box - 将编译期大小未知的 dyn Stream 分配在堆上
// Pin - 保证流在内存中的地址不移动
// Send - 可以跨线程转移所有权，满足 tokio 多线程运行时要求
pub type ChatStream = Pin<Box<dyn Stream<Item = Result<ChatEvent, LlmError>> + Send>>;

impl From<OpenAiModel> for Model {
    fn from(model: OpenAiModel) -> Self {
        Self {
            owned_by: model.owned_by,
            id: model.id,
        }
    }
}

impl<'a> From<&'a Message> for OpenAiMessage<'a> {
    fn from(msg: &'a Message) -> Self {
        Self {
            content: &msg.content,
            role: match msg.role {
                Role::Assistant => "assistant",
                Role::System => "system",
                Role::User => "user",
            },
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

    // 发送单次非流式对话请求
    pub async fn chat(&self, messages: &[Message]) -> Result<ChatReply, LlmError> {
        match self.provider.api {
            API::OpenAiCompletions => openai::chat_completions(self, messages).await,
        }
    }

    // 发送单次流式对话请求
    pub async fn chat_stream(&self, messages: &[Message]) -> Result<ChatStream, LlmError> {
        match self.provider.api {
            API::OpenAiCompletions => openai::chat_completions_stream(self, messages).await,
        }
    }

    // 获取当前配置服务商支持的模型列表
    pub async fn list_models(&self) -> Result<Vec<Model>, LlmError> {
        match self.provider.api {
            API::OpenAiCompletions => openai::list_models(self).await,
        }
    }
}
