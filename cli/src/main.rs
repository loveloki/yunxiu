use std::{error, path::PathBuf};

use clap::Parser;
use tracing::info;
use tracing_subscriber::EnvFilter;

use yunxiu_core::{config::Config, llm::LlmClient, secrets::Secrets};

#[derive(Parser, Debug)]
struct Args {
    #[arg(long)]
    model: Option<String>,
    #[arg(long)]
    content: Option<String>,
    #[arg(long, env = "YUNXIU_HOME")]
    home: Option<PathBuf>,
    #[arg(long)]
    list: bool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn error::Error>> {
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

    let Some(content) = args.content.as_deref() else {
        info!("no content provided");

        return Ok(());
    };

    let reply = llm_client.chat(content).await?;

    if let Some(reasoning) = reply.reasoning {
        info!(reasoning);
    }

    println!("{}", reply.content);

    Ok(())
}
