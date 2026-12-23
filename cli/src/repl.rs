use std::{
    error,
    io::{self, Write},
};

use tracing::info;
use yunxiu_core::llm::LlmClient;

/// 启动 REPL 交互
pub async fn run(llm_client: &LlmClient) -> Result<(), Box<dyn error::Error>> {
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

        // 查看支持的模型
        if matches!(content, "/model") {
            match llm_client.list_models().await {
                Ok(models) => {
                    for m in models {
                        println!("{}", m.id);
                    }
                }
                Err(err) => eprintln!("{err}"),
            }

            continue;
        }

        if let Err(err) = chat_once(llm_client, content).await {
            eprintln!("{err}");
        }
    }

    Ok(())
}

// 发送单次对话并输出结果
pub(crate) async fn chat_once(
    llm_client: &LlmClient,
    input: &str,
) -> Result<(), Box<dyn error::Error>> {
    let reply = llm_client.chat(input).await?;

    if let Some(reasoning) = reply.reasoning {
        info!(reasoning);
    }

    println!("{}", reply.content);

    Ok(())
}
