use clap::Parser;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(filter)
        .try_init();

    let cli = agent_cli::Cli::parse();
    if let Err(error) = agent_cli::run(cli).await {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}
