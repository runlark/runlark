use clap::Parser;
use runlark_cli::cli::{Cli, Commands, run_cli};
use runlark_cli::logging;
use tracing::level_filters::LevelFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let cli = Cli::parse();
    let default_level = match &cli.command {
        Commands::Daemon { .. } => LevelFilter::INFO,
        Commands::Project { .. }
        | Commands::Task { .. }
        | Commands::Run { .. }
        | Commands::Question { .. }
        | Commands::Chat { .. }
        | Commands::Plugin { .. }
        | Commands::Team { .. }
        | Commands::Runner { .. } => LevelFilter::WARN,
    };
    logging::init(default_level);

    run_cli(cli).await
}
