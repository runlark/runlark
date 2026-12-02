use std::io::IsTerminal;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::EnvFilter;

/// Initialises the process-wide `tracing` subscriber writing to `stderr`.
///
/// Reads `RUST_LOG` when present and non-empty; if `RUST_LOG` cannot be parsed, writes a single
/// diagnostic line to `stderr` and falls back to `default_level`. ANSI escape sequences are
/// enabled only when `stderr` is attached to a terminal.
pub fn init(default_level: LevelFilter) {
    let filter = resolve_filter(default_level);
    let use_ansi = std::io::stderr().is_terminal();

    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(use_ansi)
        .with_env_filter(filter)
        .init();
}

fn default_filter(default_level: LevelFilter) -> EnvFilter {
    EnvFilter::default().add_directive(default_level.into())
}

fn resolve_filter(default_level: LevelFilter) -> EnvFilter {
    let Some(raw_os) = std::env::var_os(EnvFilter::DEFAULT_ENV) else {
        return default_filter(default_level);
    };

    let Ok(raw) = raw_os.into_string() else {
        eprintln!(
            "Invalid RUST_LOG (not valid UTF-8); falling back to default level {default_level}"
        );
        return default_filter(default_level);
    };

    if raw.trim().is_empty() {
        return default_filter(default_level);
    }

    match EnvFilter::try_new(&raw) {
        Ok(filter) => filter,
        Err(err) => {
            eprintln!(
                "Invalid RUST_LOG {raw:?} ({err}); falling back to default level {default_level}"
            );
            default_filter(default_level)
        }
    }
}
