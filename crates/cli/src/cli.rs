use std::path::PathBuf;
use std::time::Duration;

use clap::{Args, Parser, Subcommand, ValueEnum};

/// Command-line tool for the Sunmi OpenAPI.
#[derive(Debug, Parser)]
#[command(name = "sunmi", version, about, propagate_version = true)]
pub struct Cli {
    #[command(flatten)]
    pub global: GlobalArgs,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Args)]
pub struct GlobalArgs {
    /// Credentials profile from the config file.
    #[arg(long, global = true, env = "SUNMI_PROFILE")]
    pub profile: Option<String>,

    /// Sunmi OpenAPI App ID (overrides the profile).
    #[arg(long, global = true, env = "SUNMI_APP_ID", hide_env_values = true)]
    pub app_id: Option<String>,

    /// Sunmi OpenAPI App Key (overrides the profile).
    #[arg(long, global = true, env = "SUNMI_APP_KEY", hide_env_values = true)]
    pub app_key: Option<String>,

    /// API base URL.
    #[arg(long, global = true, env = "SUNMI_BASE_URL")]
    pub base_url: Option<String>,

    /// Path of the config file (default: ~/.config/sunmi/config.toml).
    #[arg(long, global = true, env = "SUNMI_CONFIG")]
    pub config: Option<PathBuf>,

    /// Print machine-readable JSON on stdout.
    #[arg(long, global = true)]
    pub json: bool,

    /// Log requests and responses (-v) or everything (-vv) to stderr. Secrets are never logged.
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    pub verbose: u8,
}

#[derive(Debug, Subcommand)]
#[allow(clippy::large_enum_variant)]
pub enum Command {
    /// Sunmi App Store: publish and manage apps.
    #[command(subcommand, visible_alias = "as")]
    Appstore(AppstoreCommand),

    /// Manage the credentials config file.
    #[command(subcommand)]
    Config(ConfigCommand),
}

#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// Print the path of the config file.
    Path,
    /// Store credentials in a profile (file is created with 0600 permissions).
    Set {
        /// Profile name.
        #[arg(long, default_value = "default")]
        name: String,
        #[arg(long)]
        app_id: String,
        /// App Key; read from stdin when omitted.
        #[arg(long)]
        app_key: Option<String>,
        #[arg(long)]
        base_url: Option<String>,
        #[arg(long, value_enum)]
        pond: Option<PondArg>,
        /// Make this the default profile.
        #[arg(long)]
        default: bool,
    },
    /// List configured profiles (keys are not printed).
    List,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PondArg {
    Public,
    Private,
}

#[derive(Debug, Args, Clone, Default)]
pub struct PondOpt {
    /// App store pool (default: manifest value, profile value or `public`).
    #[arg(long, value_enum, env = "SUNMI_POND")]
    pub pond: Option<PondArg>,
}

#[derive(Debug, Args, Clone)]
pub struct ManifestOpt {
    /// Path of the app manifest.
    #[arg(short, long, default_value = "sunmi.toml", env = "SUNMI_MANIFEST")]
    pub manifest: PathBuf,
}

#[derive(Debug, Subcommand)]
#[allow(clippy::large_enum_variant)]
pub enum AppstoreCommand {
    /// Reference lists: categories, terminals, languages.
    #[command(subcommand)]
    Dict(DictCommand),

    /// Upload an APK or image and print its resource UUID.
    #[command(subcommand)]
    Upload(UploadCommand),

    /// Create, show, update or remove apps.
    #[command(subcommand)]
    App(AppCommand),

    /// Upgrade, list and deploy versions.
    #[command(subcommand)]
    Version(VersionCommand),

    /// Query or wait for audit results.
    #[command(subcommand)]
    Audit(AuditCommand),

    /// Create the app if it does not exist, otherwise upload a new version.
    Publish(PublishArgs),

    /// Upload listing assets and update the app details from the manifest.
    SyncListing(SyncListingArgs),

    /// Validate the manifest locally (no network).
    Validate(ManifestOpt),

    /// Write a commented `sunmi.toml` template.
    Init(InitArgs),
}

#[derive(Debug, Subcommand)]
pub enum DictCommand {
    /// App categories (`cf_id` values for the manifest).
    Categories {
        /// Category name language.
        #[arg(long, value_enum, default_value = "en")]
        lang: LangArg,
    },
    /// Terminal models (values for `terminals`).
    Terminals,
    /// Language codes (keys for `[listing.translations.<code>]`).
    Languages,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum LangArg {
    En,
    Zh,
}

#[derive(Debug, Subcommand)]
pub enum UploadCommand {
    /// Upload an APK.
    Apk {
        file: PathBuf,
        /// Channel private key id (signing tool only).
        #[arg(long)]
        key_uuid: Option<String>,
    },
    /// Upload an icon or screenshot.
    Image {
        file: PathBuf,
        #[arg(long, value_enum)]
        kind: ImageKindArg,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ImageKindArg {
    Icon,
    Vscreenshot,
    Hscreenshot,
}

#[derive(Debug, Subcommand)]
#[allow(clippy::large_enum_variant)]
pub enum AppCommand {
    /// Show app details.
    Show {
        package_name: String,
        #[command(flatten)]
        pond: PondOpt,
    },
    /// Create a new app from the manifest (uploads icon, screenshots and APK).
    Create {
        #[command(flatten)]
        manifest: ManifestOpt,
        #[command(flatten)]
        release: ReleaseOverrides,
        #[command(flatten)]
        pond: PondOpt,
        /// Validate and print the request without uploading or creating anything.
        #[arg(long)]
        dry_run: bool,
    },
    /// Update app details from the manifest (same as `sync-listing`).
    Update(SyncListingArgs),
    /// Remove an app from the channel.
    Remove {
        package_name: String,
        #[command(flatten)]
        pond: PondOpt,
        /// Do not ask for confirmation.
        #[arg(long, short)]
        yes: bool,
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Subcommand)]
#[allow(clippy::large_enum_variant)]
pub enum VersionCommand {
    /// Upload an APK (or reuse an uploaded one) and submit a version upgrade.
    Upgrade(UpgradeArgs),
    /// Show the current official/gray versions and optionally the history.
    List {
        package_name: String,
        #[command(flatten)]
        pond: PondOpt,
        /// Include historical versions.
        #[arg(long)]
        history: bool,
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 10)]
        size: u32,
    },
    /// Change deployment of a version: gray → full, gray MSN list, pause/resume gray.
    Deploy(DeployArgs),
}

#[derive(Debug, Args)]
pub struct UpgradeArgs {
    /// Package name (default: from the manifest).
    #[arg(long)]
    pub package: Option<String>,
    #[command(flatten)]
    pub manifest: ManifestOpt,
    /// Use an already uploaded APK instead of uploading one.
    #[arg(long, conflicts_with = "apk")]
    pub apk_uuid: Option<String>,
    #[command(flatten)]
    pub release: ReleaseOverrides,
    #[command(flatten)]
    pub pond: PondOpt,
    #[command(flatten)]
    pub wait: WaitArgs,
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
pub struct DeployArgs {
    pub package_name: String,
    #[arg(long)]
    pub version_code: i64,
    /// Switch to full deployment (irreversible).
    #[arg(long, conflicts_with = "gray")]
    pub full: bool,
    /// Keep/modify gray deployment.
    #[arg(long)]
    pub gray: bool,
    /// Pause or resume the gray release.
    #[arg(long, value_enum)]
    pub gray_status: Option<GrayStatusArg>,
    /// Ignore invalid MSNs in the gray list instead of failing.
    #[arg(long)]
    pub ignore_invalid_msn: bool,
    #[command(flatten)]
    pub gray_opts: GrayArgs,
    #[command(flatten)]
    pub pond: PondOpt,
    #[arg(long, short)]
    pub yes: bool,
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum GrayStatusArg {
    Resume,
    Pause,
}

#[derive(Debug, Subcommand)]
pub enum AuditCommand {
    /// Show audit results (any number of packages; batched by 100).
    Status {
        #[arg(required = true)]
        packages: Vec<String>,
        #[command(flatten)]
        pond: PondOpt,
    },
    /// Wait until the audit of a package finishes. Exit code 0 = approved, 2 = rejected, 3 = timeout.
    Wait {
        package_name: String,
        /// Audit type to watch.
        #[arg(long, value_enum, default_value = "upgrade")]
        r#type: AuditTypeArg,
        /// With `--type upgrade`: only treat the audit as approved once this version code is live.
        #[arg(long)]
        version_code: Option<i64>,
        #[command(flatten)]
        pond: PondOpt,
        #[command(flatten)]
        wait: WaitTiming,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum AuditTypeArg {
    NewApp,
    Upgrade,
    Detail,
    Any,
}

#[derive(Debug, Args, Clone)]
pub struct WaitTiming {
    /// Polling interval.
    #[arg(long, default_value = "60s", value_parser = humantime::parse_duration)]
    pub interval: Duration,
    /// Give up after this long (exit code 3).
    #[arg(long, default_value = "2h", value_parser = humantime::parse_duration)]
    pub timeout: Duration,
}

#[derive(Debug, Args, Clone)]
pub struct WaitArgs {
    /// Wait for the audit result after submitting.
    #[arg(long)]
    pub wait: bool,
    /// Polling interval for --wait.
    #[arg(long = "wait-interval", default_value = "60s", value_parser = humantime::parse_duration)]
    pub interval: Duration,
    /// Timeout for --wait (exit code 3).
    #[arg(long = "wait-timeout", default_value = "2h", value_parser = humantime::parse_duration)]
    pub timeout: Duration,
}

/// Release fields that can override the manifest.
#[derive(Debug, Args, Clone, Default)]
pub struct ReleaseOverrides {
    /// APK to upload (overrides `release.apk`).
    #[arg(long)]
    pub apk: Option<PathBuf>,
    /// "What's new" text, 3–2500 characters.
    #[arg(long, conflicts_with = "update_content_file")]
    pub update_content: Option<String>,
    /// File with the "what's new" text.
    #[arg(long)]
    pub update_content_file: Option<PathBuf>,
    /// Remarks for the reviewer, 10–200 characters.
    #[arg(long)]
    pub remarks: Option<String>,
    /// Deployment mode.
    #[arg(long, value_enum)]
    pub deployment: Option<DeploymentArg>,
    /// Audit result callback URL.
    #[arg(long)]
    pub notify_url: Option<String>,
    /// Channel private key id for the APK upload (signing tool only).
    #[arg(long)]
    pub key_uuid: Option<String>,
    #[command(flatten)]
    pub gray: GrayArgs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DeploymentArg {
    Full,
    Gray,
}

/// Gray release options (override `[release.gray]`).
#[derive(Debug, Args, Clone, Default)]
pub struct GrayArgs {
    /// Gray device MSN (repeatable or comma-separated).
    #[arg(long = "gray-msn", value_delimiter = ',')]
    pub msn: Vec<String>,
    /// File with gray MSNs, one per line.
    #[arg(long = "gray-msn-file")]
    pub msn_file: Option<PathBuf>,
    /// Gray percentage (enables percentage mode), e.g. 5 or 0.5.
    #[arg(long = "gray-percent")]
    pub percent: Option<f64>,
    /// Gray account (entity id), repeatable or comma-separated (percentage mode).
    #[arg(long = "gray-entity", value_delimiter = ',')]
    pub entity: Vec<String>,
    /// Gray start time: RFC 3339 or unix seconds (percentage mode).
    #[arg(long = "gray-start")]
    pub start: Option<String>,
    /// Gray time zone, e.g. Europe/Warsaw (percentage mode).
    #[arg(long = "gray-time-zone")]
    pub time_zone: Option<String>,
    /// Gray deployment region id, repeatable or comma-separated (percentage mode).
    #[arg(long = "gray-location", value_delimiter = ',')]
    pub location: Vec<String>,
    /// Gray release mode.
    #[arg(long = "gray-release-mode", value_enum)]
    pub release_mode: Option<GrayReleaseModeArg>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GrayReleaseModeArg {
    /// SN + percentage.
    SnPercentage,
    /// SN only.
    SnOnly,
}

#[derive(Debug, Args)]
pub struct PublishArgs {
    #[command(flatten)]
    pub manifest: ManifestOpt,
    #[command(flatten)]
    pub release: ReleaseOverrides,
    #[command(flatten)]
    pub pond: PondOpt,
    #[command(flatten)]
    pub wait: WaitArgs,
    /// Validate, check whether the app exists and print the plan; upload and submit nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
pub struct SyncListingArgs {
    #[command(flatten)]
    pub manifest: ManifestOpt,
    #[command(flatten)]
    pub pond: PondOpt,
    #[arg(long)]
    pub notify_url: Option<String>,
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
pub struct InitArgs {
    /// Output file.
    #[arg(short, long, default_value = "sunmi.toml")]
    pub output: PathBuf,
    /// Package name to put into the template.
    #[arg(long)]
    pub package: Option<String>,
    /// Overwrite an existing file.
    #[arg(long)]
    pub force: bool,
    /// Do not query the API for terminal/language/category lists.
    #[arg(long)]
    pub offline: bool,
}

#[cfg(test)]
mod tests {
    #[test]
    fn clap_definition_is_valid() {
        use clap::CommandFactory;
        super::Cli::command().debug_assert();
    }
}
