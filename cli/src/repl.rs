use anyhow::{Ok, Result};
use std::io::{self, Write};

use tracing::info;
use yunxiu_core::llm::LlmClient;

/// 启动 REPL 交互
pub async fn run(llm_client: &LlmClient) -> Result<()> {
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

        if let Err(err) = handle_input(llm_client, content).await {
            eprintln!("{err:#}");
        }
    }

    Ok(())
}

// 发送单次对话并输出结果
pub(crate) async fn chat_once(llm_client: &LlmClient, input: &str) -> Result<()> {
    let reply = llm_client.chat(input).await?;

    if let Some(reasoning) = reply.reasoning {
        info!(reasoning);
    }

    println!("{}", reply.content);

    Ok(())
}

// 处理输入
async fn handle_input(llm_client: &LlmClient, input: &str) -> Result<()> {
    // 查看支持的模型
    if matches!(input, "/model") {
        for m in llm_client.list_models().await? {
            println!("{}", m.id);
        }

        return Ok(());
    }

    chat_once(llm_client, input).await
}
