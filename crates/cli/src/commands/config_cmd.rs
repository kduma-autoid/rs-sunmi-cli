use anyhow::{bail, Result};

use crate::cli::{ConfigCommand, GlobalArgs, PondArg};
use crate::config::{self, ConfigFile, Profile};
use crate::output;

pub fn run(cmd: ConfigCommand, global: &GlobalArgs) -> Result<()> {
    let path = config::path(global);
    match cmd {
        ConfigCommand::Path => println!("{}", path.display()),
        ConfigCommand::List => {
            let file = ConfigFile::load(&path)?;
            let default = file
                .default_profile
                .clone()
                .unwrap_or_else(|| "default".into());
            if global.json {
                let v: Vec<_> = file
                    .profiles
                    .iter()
                    .map(|(n, p)| serde_json::json!({"name": n, "app_id": p.app_id, "base_url": p.base_url, "pond": p.pond, "default": *n == default}))
                    .collect();
                return output::json(&v);
            }
            let rows: Vec<Vec<String>> = file
                .profiles
                .iter()
                .map(|(n, p)| {
                    vec![
                        if *n == default {
                            format!("{n} *")
                        } else {
                            n.clone()
                        },
                        p.app_id.clone(),
                        p.pond.clone().unwrap_or_default(),
                        p.base_url.clone().unwrap_or_default(),
                    ]
                })
                .collect();
            output::table(&["PROFILE", "APP ID", "POND", "BASE URL"], &rows);
        }
        ConfigCommand::Set {
            name,
            app_id,
            app_key,
            base_url,
            pond,
            default,
        } => {
            let app_key = match app_key {
                Some(k) => k,
                None => {
                    eprint!("App Key: ");
                    let mut line = String::new();
                    std::io::stdin().read_line(&mut line)?;
                    line.trim().to_string()
                }
            };
            if app_key.is_empty() {
                bail!("App Key must not be empty");
            }
            let mut file = ConfigFile::load(&path)?;
            file.profiles.insert(
                name.clone(),
                Profile {
                    app_id,
                    app_key,
                    base_url,
                    pond: pond.map(|p| match p {
                        PondArg::Public => "public".into(),
                        PondArg::Private => "private".into(),
                    }),
                },
            );
            if default || file.default_profile.is_none() {
                file.default_profile = Some(name.clone());
            }
            file.save(&path)?;
            output::info(format!("Saved profile `{name}` to {}", path.display()));
        }
    }
    Ok(())
}
