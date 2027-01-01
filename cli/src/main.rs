use anyhow::Result;
use std::path::PathBuf;

use clap::Parser;
use tracing::info;
use tracing_subscriber::EnvFilter;

use yunxiu_core::{
    config::Config,
    llm::{LlmClient, Message, Role},
    secrets::Secrets,
};

mod repl;
mod tui;

#[derive(Parser, Debug)]
struct Args {
    #[arg(long)]
    content: Option<String>,
    #[arg(long, env = "YUNXIU_HOME")]
    home: Option<PathBuf>,
    #[arg(long)]
    list: bool,
    #[arg(long)]
    stream: bool,
    #[arg(long)]
    tui: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("warn,yunxiu_cli=info,yunxiu_core=info"));
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(filter)
        .init();

    info!(?args);

    let home = Config::resolve_home(args.home.as_deref())?;
    let config = Config::load_from_dir(&home)?;
    let secrets = Secrets::load_from_dir(&home)?;

    let provider = config.resolve_provider(&config.default_provider)?.clone();
    let api_key = secrets.provider_api_key(&config.default_provider)?.clone();

    let llm_client = LlmClient::new(provider, api_key);
    info!(?llm_client);

    if args.list {
        let list_models = llm_client.list_models().await?;

        for model in list_models {
            println!("{}", model.id);
        }

        return Ok(());
    }

    let stream = args.stream;

    if let Some(content) = args.content {
        repl::chat_once(
            &llm_client,
            &[Message {
                role: Role::User,
                content,
                reasoning: None,
            }],
            stream,
        )
        .await?;

        return Ok(());
    }

    if args.tui {
        tui::run(llm_client, stream).await?;
    } else {
        repl::run(&llm_client, stream).await?;
    }

    Ok(())
}
