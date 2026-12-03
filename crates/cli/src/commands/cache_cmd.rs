use anyhow::{Context, Result};

use crate::cli::CacheCommand;
use crate::{dicts, output};

pub fn run(cmd: CacheCommand) -> Result<()> {
    let dir = dicts::default_dir();
    match cmd {
        CacheCommand::Path => println!("{}", dir.display()),
        CacheCommand::Clear => {
            if dir.is_dir() {
                std::fs::remove_dir_all(&dir)
                    .with_context(|| format!("removing {}", dir.display()))?;
                output::info(format!("Cleared {}", dir.display()));
            } else {
                output::info(format!(
                    "Nothing to clear ({} does not exist)",
                    dir.display()
                ));
            }
        }
    }
    Ok(())
}
