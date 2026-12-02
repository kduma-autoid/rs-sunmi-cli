//! Shared state for commands: settings, API client, output mode.

use anyhow::{anyhow, Result};
use sunmi_appstore::models::Pond;
use sunmi_appstore::AppStore;
use sunmi_openapi::{Client, Credentials};

use crate::cli::{GlobalArgs, PondArg};
use crate::config::{self, Settings};
use crate::manifest::pond_of;

pub struct Ctx {
    pub settings: Settings,
    pub json: bool,
}

impl Ctx {
    pub fn new(global: &GlobalArgs) -> Result<Self> {
        Ok(Self {
            settings: config::resolve(global)?,
            json: global.json,
        })
    }

    pub fn store(&self) -> Result<AppStore> {
        let app_id = self
            .settings
            .app_id
            .clone()
            .ok_or_else(missing_credentials)?;
        let app_key = self
            .settings
            .app_key
            .clone()
            .ok_or_else(missing_credentials)?;
        let mut b = Client::builder(Credentials::new(app_id, app_key));
        if let Some(url) = &self.settings.base_url {
            b = b.base_url(url);
        }
        Ok(AppStore::new(b.build()?))
    }

    /// Pool: CLI/env flag, then manifest, then profile, then public.
    pub fn pond(&self, flag: Option<PondArg>, manifest: Option<PondArg>) -> Pond {
        pond_of(flag.or(manifest).or(self.settings.pond))
    }
}

fn missing_credentials() -> anyhow::Error {
    anyhow!(
        "Sunmi credentials are missing: set SUNMI_APP_ID and SUNMI_APP_KEY, pass --app-id/--app-key, \
         or run `sunmi config set --app-id <ID>`"
    )
}
