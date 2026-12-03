mod app;
mod audit;
mod cache_cmd;
mod config_cmd;
mod dict;
mod init;
pub mod listing;
mod publish;
mod upload;
mod version;

use anyhow::Result;

use crate::cli::{AppstoreCommand, Command, GlobalArgs};
use crate::context::Ctx;

pub async fn run(command: Command, global: &GlobalArgs) -> Result<()> {
    match command {
        Command::Config(c) => config_cmd::run(c, global),
        Command::Cache(c) => cache_cmd::run(c),
        Command::Appstore(c) => {
            let ctx = Ctx::new(global)?;
            match c {
                AppstoreCommand::Dict(c) => dict::run(&ctx, c).await,
                AppstoreCommand::Upload(c) => upload::run(&ctx, c).await,
                AppstoreCommand::App(c) => app::run(&ctx, c).await,
                AppstoreCommand::Version(c) => version::run(&ctx, c).await,
                AppstoreCommand::Audit(c) => audit::run(&ctx, c).await,
                AppstoreCommand::Publish(a) => publish::run(&ctx, a).await,
                AppstoreCommand::SyncListing(a) => listing::sync(&ctx, a).await,
                AppstoreCommand::Validate(m) => publish::validate(&ctx, &m.manifest),
                AppstoreCommand::Init(a) => init::run(&ctx, a).await,
            }
        }
    }
}

/// Ask for confirmation on a TTY; refuse on non-interactive stdin.
pub fn confirm(prompt: &str) -> Result<bool> {
    use std::io::{BufRead, IsTerminal, Write};
    if !std::io::stdin().is_terminal() {
        anyhow::bail!(
            "{prompt} — refusing without confirmation on a non-interactive terminal; pass --yes"
        );
    }
    eprint!("{prompt} [y/N] ");
    std::io::stderr().flush()?;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    Ok(matches!(
        line.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}
