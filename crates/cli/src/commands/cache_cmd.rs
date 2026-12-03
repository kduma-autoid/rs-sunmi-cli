use anyhow::{Context, Result};

use crate::cli::CacheCommand;
use crate::{dicts, output};

pub fn run(cmd: CacheCommand) -> Result<()> {
    let dir = dicts::default_dir();
    match cmd {
        CacheCommand::Path => println!("{}", dir.display()),
        CacheCommand::Clear => {
            let n = dicts::clear(&dir).with_context(|| format!("clearing {}", dir.display()))?;
            output::info(format!("Removed {n} cached file(s) from {}", dir.display()));
        }
    }
    Ok(())
}
