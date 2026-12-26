use anyhow::Result;
use std::io::{self, Write};

use tracing::info;
use yunxiu_core::llm::{ChatOption, LlmClient};

/// 启动 REPL 交互
pub async fn run(llm_client: &LlmClient, stream: bool) -> Result<()> {
    let stdin = io::stdin();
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

        let option = ChatOption { content, stream };

        if let Err(err) = handle_input(llm_client, option).await {
            eprintln!("{err:#}");
        }
    }

    Ok(())
}

// 发送单次对话并输出结果
pub(crate) async fn chat_once(llm_client: &LlmClient, option: ChatOption<'_>) -> Result<()> {
    let reply = if option.stream {
        llm_client.chat_stream(option.content).await?
    } else {
        llm_client.chat(option.content).await?
    };

    if let Some(reasoning) = reply.reasoning {
        info!(reasoning);
    }

    println!("{}", reply.content);

    Ok(())
}

// 处理输入
async fn handle_input(llm_client: &LlmClient, option: ChatOption<'_>) -> Result<()> {
    // 查看支持的模型
    if matches!(option.content, "/model") {
        for m in llm_client.list_models().await? {
            println!("{}", m.id);
        }

        return Ok(());
    }

    chat_once(llm_client, option).await
}
