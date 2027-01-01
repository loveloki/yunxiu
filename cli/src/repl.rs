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

        if let Err(err) = handle_input(llm_client, &mut session, content, stream).await {
            eprintln!("{err:#}");
        }
    }

    Ok(())
}

// 处理输入
async fn handle_input(
    llm_client: &LlmClient,
    session: &mut Session,
    content: &str,
    stream: bool,
) -> Result<()> {
    if handle_command(llm_client, content).await? {
        return Ok(());
    }

    let message = Message {
        role: Role::User,
        content: content.to_string(),
        reasoning: None,
    };

    session.add_message(message);

    // 发送消息并处理结果
    match chat_once(llm_client, session.messages(), stream).await {
        Ok(reply_message) => {
            session.add_message(reply_message);
            session.set_last_failed_message(None);

            Ok(())
        }
        Err(err) => {
            let last_message = session.pop_message();

            session.set_last_failed_message(last_message);

            Err(err)
        }
    }
}

// 处理输入的命令
async fn handle_command(llm_client: &LlmClient, content: &str) -> Result<bool> {
    // 查看支持的模型
    if matches!(content, "/model") {
        for m in llm_client.list_models().await? {
            println!("{}", m.id);
        }

        return Ok(true);
    }

    Ok(false)
}

// 发送单次对话并输出结果
pub(crate) async fn chat_once(
    llm_client: &LlmClient,
    messages: &[Message],
    stream: bool,
) -> Result<Message> {
    if stream {
        chat_stream(llm_client, messages).await
    } else {
        chat(llm_client, messages).await
    }
}

//  发送单次流式对话并输出结果
async fn chat_stream(llm_client: &LlmClient, messages: &[Message]) -> Result<Message> {
    let mut stream = llm_client.chat_stream(messages).await?;
    let mut stdout = stdout();
    let mut last_kind = None;
    let mut reply_content = String::new();

    while let Some(event) = stream.next().await {
        let event = event?;
        let kind = discriminant(&event); // 提取枚举类型，忽略值
        let (content, header) = match event {
            ChatEvent::Content(text) => {
                reply_content.push_str(&text);

                (text, "reply...")
            }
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

    let reply_message = Message {
        role: Role::Assistant,
        content: reply_content,
        reasoning: None,
    };

    Ok(reply_message)
}

// 发送单次非流式对话并输出结果
async fn chat(llm_client: &LlmClient, message: &[Message]) -> Result<Message> {
    let reply = llm_client.chat(message).await?;

    if let Some(reasoning) = reply.reasoning {
        info!(reasoning);
    }

    println!("{}", reply.content);

    let reply_message = Message {
        role: Role::Assistant,
        content: reply.content,
        reasoning: None,
    };

    Ok(reply_message)
}
