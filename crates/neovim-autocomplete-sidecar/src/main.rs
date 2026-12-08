//! JSON-lines stdio sidecar for neovim-autocomplete.nvim.
//!
//! Protocol (one JSON object per line):
//!   {"id":"...","method":"ping"}
//!   {"id":"...","method":"complete","params":{...}}
//!   {"id":"...","method":"cancel"}   // id of the complete request to abort
//!   {"id":"...","method":"shutdown"}

use std::io::{IsTerminal, Write};

use neovim_autocomplete_sidecar::complete::CompletionClient;
use neovim_autocomplete_sidecar::config::Config;
use neovim_autocomplete_sidecar::stdio;
use tracing_subscriber::EnvFilter;

fn log_filter(interactive: bool) -> EnvFilter {
    if std::env::var_os("RUST_LOG").is_some() {
        return EnvFilter::from_default_env();
    }
    // A person at a terminal wants the trace. Neovim's pipe stays quiet.
    if interactive {
        EnvFilter::new("neovim_autocomplete_sidecar=debug")
    } else {
        EnvFilter::new("warn")
    }
}

#[tokio::main]
async fn main() {
    let interactive = std::io::stdin().is_terminal();
    tracing_subscriber::fmt()
        .with_env_filter(log_filter(interactive))
        .with_writer(std::io::stderr)
        .init();

    if interactive {
        eprintln!(
            "neovim-autocomplete-sidecar ready. Type one JSON object per line and press Enter."
        );
        eprintln!(r#"example: {{"id":"1","method":"ping"}}"#);
        eprintln!("Ctrl-D exits.");
        let _ = std::io::stderr().flush();
    }

    let config = Config::from_env();
    if config.settings.api_key.is_none() || config.settings.unknown_provider.is_some() {
        tracing::warn!("{}", config.settings.missing_key_message());
    }

    let client = match CompletionClient::new(config) {
        Ok(c) => c,
        Err(err) => {
            tracing::error!(error = %err, "failed to build http client");
            std::process::exit(2);
        }
    };

    if let Err(err) = stdio::run(client, interactive).await {
        tracing::error!(error = %err, "sidecar exited");
        std::process::exit(1);
    }
}
