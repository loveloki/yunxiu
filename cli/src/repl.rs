use anyhow::Result;
use futures_util::StreamExt;
use std::{
    io::{self, Write, stdout},
    mem::discriminant,
};

use tracing::info;
use yunxiu_core::{
    llm::{ChatEvent, LlmClient, Message, Role},
    session::Session,
};

pub struct ChatOption<'a> {
    pub session: &'a Session,
    pub stream: bool,
}

/// 启动 REPL 交互
pub async fn run(llm_client: &LlmClient, stream: bool) -> Result<()> {
    let stdin = io::stdin();
    let mut session = Session::new();
    let mut input = String::new();

    loop {
        print!("> ");
        // stdout 默认行缓冲，手动刷新以立即显示提示符
        io::stdout().flush()?;

        // read_line 是追加写入，每轮读取前需先清空
        input.clear();
        let bytes = stdin.read_line(&mut input)?;

        if bytes == 0 {
            // EOF（Ctrl-D）正常退出
            println!();
            break;
        }

        let content = input.trim();

        // 空内容不发送，跳过
        if content.is_empty() {
            continue;
        }

        // 退出
        if matches!(content, "/quit" | "/exit") {
            break;
        }

        // 查看支持的模型
        if matches!(content, "/model") {
            for m in llm_client.list_models().await? {
                println!("{}", m.id);
            }

            continue;
        }

        let message = Message {
            role: Role::User,
            content: content.to_string(),
        };

        session.add_message(message);

        let option = ChatOption {
            session: &session,
            stream,
        };

        if let Err(err) = handle_input(llm_client, option).await {
            eprintln!("{err:#}");
        }
    }

    Ok(())
}

// 发送单次对话并输出结果
pub(crate) async fn chat_once(
    llm_client: &LlmClient,
    messages: &[Message],
    stream: bool,
) -> Result<()> {
    if stream {
        chat_stream(llm_client, messages).await
    } else {
        chat(llm_client, messages).await
    }
}

//  发送单次流式对话并输出结果
async fn chat_stream(llm_client: &LlmClient, messages: &[Message]) -> Result<()> {
    let mut stream = llm_client.chat_stream(messages).await?;
    let mut stdout = stdout();
    let mut last_kind = None;

    while let Some(event) = stream.next().await {
        let event = event?;
        let kind = discriminant(&event); // 提取枚举类型，忽略值
        let (content, header) = match event {
            ChatEvent::Content(text) => (text, "reply..."),
            ChatEvent::Reasoning(text) => (text, "thinking..."),
        };

        // 输出当前类型的开始提示
        if last_kind != Some(kind) {
            if last_kind.is_some() {
                println!();
            }

            println!("{header}");
            last_kind = Some(kind);
        }

        // 因为是流式传输，所以要拼在一起输出
        print!("{content}");
        stdout.flush()?;
    }

    println!();

    Ok(())
}

// 发送单次非流式对话并输出结果
async fn chat(llm_client: &LlmClient, message: &[Message]) -> Result<()> {
    let reply = llm_client.chat(message).await?;

    if let Some(reasoning) = reply.reasoning {
        info!(reasoning);
    }

    println!("{}", reply.content);

    Ok(())
}

// 处理输入
async fn handle_input(llm_client: &LlmClient, option: ChatOption<'_>) -> Result<()> {
    chat_once(llm_client, option.session.messages(), option.stream).await
}
