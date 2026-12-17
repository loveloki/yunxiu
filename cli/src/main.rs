use std::error;

use clap::Parser;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[derive(Parser, Debug)]
struct Args {
    base_url: String,
    api_key: String,
    model: String,
    content: String,
}

fn main() -> Result<(), Box<dyn error::Error>> {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("warn,yunxiu_cli=info,yunxiu_core=info"));
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(filter)
        .init();

    let home = yunxiu_core::config::Config::load_from_dir(".yunxiu")?;
    info!(?home);

    let args = Args::parse();

    info!(?args);

    Ok(())
}
