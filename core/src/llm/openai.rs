use std::pin::Pin;

use eventsource_stream::Eventsource;
use futures_util::{Stream, StreamExt, stream};
use reqwest::{RequestBuilder, Response};
use serde::{Deserialize, Serialize};

use crate::llm::ChatEvent;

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
    stream: bool,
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

#[derive(Debug, Deserialize)]
pub struct ChatChunk {
    choices: Vec<ChunkChoice>,
}

#[derive(Debug, Deserialize)]
struct ChunkChoice {
    delta: ChunkDelta,
}

#[derive(Debug, Deserialize)]
struct ChunkDelta {
    content: Option<String>,
    reasoning_content: Option<String>,
}

// 流式事件流
// Stream - 异步版的迭代器，按需产出事件或错误
// dyn Stream - 做类型擦除，隐藏底层具体流类型，方便兼容不同的 Stream
// Box - 将编译器大小未知的 dyn Stream 分配在堆上
// Pin - 保证流在内存中的地址不移动
// Send - 可以跨线程转移所有权，满足 tokio 多线程运行时要求
pub type ChatStream = Pin<Box<dyn Stream<Item = Result<ChatEvent, LlmError>> + Send>>;

const CHAT_COMPLETIONS: &str = "chat/completions";
const MODELS: &str = "models";

// 获取当前配置服务商支持的模型列表
pub(super) async fn list_models(llm_client: &LlmClient) -> Result<Vec<Model>, LlmError> {
    let url = endpoint_url(&llm_client.provider.base_url, MODELS);

    let resp = send_request(llm_client, llm_client.http.get(url)).await?;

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
        stream: false,
    };

    let resp = send_request(llm_client, llm_client.http.post(&url).json(&body)).await?;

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

// 发送单次流式对话请求
pub(super) async fn chat_completions_stream(
    llm_client: &LlmClient,
    content: &str,
) -> Result<ChatStream, LlmError> {
    let url = endpoint_url(&llm_client.provider.base_url, CHAT_COMPLETIONS);

    let body = ChatRequest {
        model: &llm_client.provider.model,
        messages: vec![RequestMessage {
            content,
            role: "user",
        }],
        stream: true,
    };

    let resp = send_request(llm_client, llm_client.http.post(&url).json(&body)).await?;

    let event_stream = Box::pin(resp.bytes_stream().eventsource());

    let chat_stream = stream::try_unfold(event_stream, |mut event_stream| async move {
        loop {
            // 尝试获取下一次的数据
            let Some(next) = event_stream.next().await else {
                return Ok(None);
            };

            // 处理 sse 请求错误
            let sse = next.map_err(|err| LlmError::Sse(err.to_string()))?;

            let data = sse.data.trim();

            // 如果为空，说明是无效的数据，不做处理
            if data.is_empty() {
                continue;
            }

            // 明确的结束信号，结束处理
            if data == "[DONE]" {
                return Ok(None);
            }

            // 解析本次的数据
            let chunk: ChatChunk = serde_json::from_str(data)?;
            let Some(choice) = chunk.choices.into_iter().next() else {
                // 如果是空的 choices，说明是无效数据，跳过处理
                continue;
            };

            let delta = choice.delta;

            // 只返回非空的 reasoning
            if let Some(reasoning) = delta.reasoning_content
                && !reasoning.is_empty()
            {
                return Ok(Some((ChatEvent::Reasoning(reasoning), event_stream)));
            }

            // 只返回非空的 content
            if let Some(content) = delta.content
                && !content.is_empty()
            {
                return Ok(Some((ChatEvent::Content(content), event_stream)));
            }
        }
    });

    Ok(Box::pin(chat_stream))
}

fn endpoint_url(base_url: &str, path: &str) -> String {
    format!("{}/{path}", base_url.trim_end_matches('/'))
}

// 发送请求
async fn send_request(
    llm_client: &LlmClient,
    request_builder: RequestBuilder,
) -> Result<Response, LlmError> {
    let resp = request_builder
        .bearer_auth(llm_client.api_key.expose())
        .send()
        .await?;

    let status = resp.status();

    if !status.is_success() {
        let url = resp.url().to_string();
        let body = resp.text().await.unwrap_or_default();

        return Err(LlmError::HttpStatus {
            status: status.as_u16(),
            url,
            body,
        });
    }

    Ok(resp)
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use crate::config::{API, Provider};
    use crate::secrets::SecretString;

    use super::*;

    use serde_json::json;
    use wiremock::matchers::{body_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn test_llm_client(base_url: String) -> LlmClient {
        LlmClient::new(
            Provider {
                api: API::OpenAiCompletions,
                base_url,
                model: "test-chat".to_string(),
            },
            SecretString::new("  sk-test  "),
        )
    }

    #[tokio::test]
    async fn models() {
        let mock_server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(header("authorization", "Bearer sk-test"))
            .and(path("v1/models"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
              "data": [
                {
                  "owned_by": "test",
                  "object": "model",
                  "id": "test-a"
                },
                {
                  "owned_by": "test",
                  "object": "model",
                  "id": "test-b"
                }
              ]
            })))
            .expect(1)
            .mount(&mock_server)
            .await;

        let llm_client = test_llm_client(format!("{}/v1", mock_server.uri()));

        let models = llm_client.list_models().await.unwrap();

        assert_eq!(models.len(), 2);
        assert_eq!(models[0].id, "test-a");
        assert_eq!(models[1].id, "test-b");
    }

    #[tokio::test]
    // 是否正确解析 chat
    async fn chat() {
        let mock_server = MockServer::start().await;
        let llm_client = test_llm_client(format!("{}/v1/", mock_server.uri()));

        let request_body = json!({
          "model": "test-chat",
          "messages": [
            {
              "content": "hello",
              "role": "user"
            }
          ],
          "stream": false
        });
        let response_body = json!({
          "choices": [
            {
              "message": {
                "content": "hello",
                "reasoning_content": "reasoning"
              }
            }
          ]
        });

        Mock::given(method("POST"))
            .and(header("authorization", "Bearer sk-test"))
            .and(path("v1/chat/completions"))
            .and(body_json(request_body))
            .respond_with(ResponseTemplate::new(200).set_body_json(response_body))
            .expect(1)
            .mount(&mock_server)
            .await;

        let result = llm_client.chat("hello").await.unwrap();

        assert_eq!(result.content, "hello");
        assert_eq!(result.reasoning.as_deref(), Some("reasoning"));
    }

    #[tokio::test]
    // 测试是否正确处理空 content
    async fn chat_returns_empty_content_error() {
        let mock_server = MockServer::start().await;
        let llm_client = test_llm_client(format!("{}/v1", mock_server.uri()));

        let request_body = json!({
          "model": "test-chat",
          "messages": [
            {
              "content": "hello",
              "role": "user"
            }
          ],
          "stream": false
        });

        let response_body = json!({
          "choices": [
            {
              "message": {
                "content": null,
                "reasoning_content": "reasoning"
              }
            }
          ]
        });

        Mock::given(method("POST"))
            .and(header("authorization", "Bearer sk-test"))
            .and(body_json(request_body))
            .respond_with(ResponseTemplate::new(200).set_body_json(response_body))
            .expect(1)
            .mount(&mock_server)
            .await;

        let err = llm_client.chat("hello").await.unwrap_err();
        assert_matches!(err, LlmError::EmptyContent);
    }

    #[tokio::test]
    // 测试是否正确处理空 choices
    async fn chat_returns_empty_choices_error() {
        let mock_server = MockServer::start().await;
        let llm_client = test_llm_client(format!("{}/v1", mock_server.uri()));

        let request_body = json!({
          "model": "test-chat",
          "messages": [
            {
              "content": "hello",
              "role": "user"
            }
          ],
          "stream": false
        });

        let response_body = json!({
          "choices": []
        });

        Mock::given(method("POST"))
            .and(header("authorization", "Bearer sk-test"))
            .and(body_json(request_body))
            .respond_with(ResponseTemplate::new(200).set_body_json(response_body))
            .expect(1)
            .mount(&mock_server)
            .await;

        let err = llm_client.chat("hello").await.unwrap_err();
        assert_matches!(err, LlmError::EmptyChoices);
    }

    #[tokio::test]
    // 测试是否正确处理没有思考过程的结果
    async fn chat_returns_empty_reasoning() {
        let mock_server = MockServer::start().await;
        let llm_client = test_llm_client(format!("{}/v1", mock_server.uri()));

        let request_body = json!({
          "model": "test-chat",
          "messages": [
            {
              "content": "hello",
              "role": "user"
            }
          ],
          "stream": false
        });

        let response_body = json!({
          "choices": [
            {
              "message": {
                "content": "hello",
              }
            }
          ]
        });

        Mock::given(method("POST"))
            .and(header("authorization", "Bearer sk-test"))
            .and(body_json(request_body))
            .respond_with(ResponseTemplate::new(200).set_body_json(response_body))
            .expect(1)
            .mount(&mock_server)
            .await;

        let reply = llm_client.chat("hello").await.unwrap();
        assert_eq!(reply.content, "hello");
        assert_eq!(reply.reasoning, None);
    }

    #[tokio::test]
    // 测试非 200 响应是否透传
    async fn chat_http_status_error() {
        let mock_server = MockServer::start().await;
        let llm_client = test_llm_client(format!("{}/v1", mock_server.uri()));

        Mock::given(method("POST"))
            .and(header("authorization", "Bearer sk-test"))
            .respond_with(ResponseTemplate::new(401).set_body_string("invalid api key"))
            .expect(1)
            .mount(&mock_server)
            .await;

        let err = llm_client.chat("hello").await.unwrap_err();

        let LlmError::HttpStatus { body, status, url } = err else {
            panic!("expected HttpStatus, got {err:?}");
        };

        assert_eq!(body, "invalid api key");
        assert_eq!(status, 401);
        assert!(url.ends_with("/v1/chat/completions"));
    }
}
