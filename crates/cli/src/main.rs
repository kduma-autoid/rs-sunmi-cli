//! `sunmi` — command-line tool for the Sunmi OpenAPI.

mod cli;
mod commands;
mod config;
mod context;
mod dicts;
mod exit;
mod manifest;
mod output;
mod resolve;

use clap::Parser;

fn main() -> std::process::ExitCode {
    let cli = cli::Cli::parse();
    init_tracing(cli.global.verbose);

    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("error: cannot start runtime: {e}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let global = cli.global;
    match rt.block_on(commands::run(cli.command, &global)) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(err) => {
            if let Some(e) = err.downcast_ref::<exit::ExitError>() {
                eprintln!("error: {e}");
                return std::process::ExitCode::from(e.code as u8);
            }
            eprintln!("error: {err:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn init_tracing(verbose: u8) {
    let level = match verbose {
        0 => "warn",
        1 => "warn,sunmi_openapi=debug",
        _ => "debug",
    };
    let filter = tracing_subscriber::EnvFilter::try_from_env("SUNMI_LOG")
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(level));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .without_time()
        .init();
}
