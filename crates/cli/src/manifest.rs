//! The `sunmi.toml` app manifest: parsing, merging with CLI overrides and local validation.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use serde::Deserialize;
use sunmi_appstore::models::{Area, Deployment, GrayOptions, Pond, Visibility};

use crate::cli::{DeploymentArg, GrayArgs, GrayReleaseModeArg, PondArg, ReleaseOverrides};

pub const DEFAULT_REMARKS: &str = "Release submitted with rs-sunmi-cli.";
pub const MAX_SCREENSHOTS: usize = 5;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub package_name: String,
    #[serde(default)]
    pub pond: Option<PondArgSerde>,
    /// Category id (`cf_id`) or category name.
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub terminals: Vec<String>,
    #[serde(default)]
    pub area: Vec<AreaSpec>,
    #[serde(default)]
    pub visibility: Option<VisibilitySpec>,
    #[serde(default)]
    pub notify_url: Option<String>,
    #[serde(default)]
    pub listing: Option<Listing>,
    #[serde(default)]
    pub release: Release,
    /// Directory relative paths are resolved against.
    #[serde(skip)]
    pub base_dir: PathBuf,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PondArgSerde {
    Public,
    Private,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum AreaSpec {
    Code(u8),
    Name(String),
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisibilitySpec {
    All,
    OwnChannel,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listing {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub introduction: Option<String>,
    #[serde(default)]
    pub introduction_file: Option<PathBuf>,
    #[serde(default)]
    pub icon: Option<PathBuf>,
    #[serde(default)]
    pub screenshots_vertical: Vec<PathBuf>,
    #[serde(default)]
    pub screenshots_horizontal: Vec<PathBuf>,
    /// Keyed by language code (`en_US`) or `lan_id`.
    #[serde(default)]
    pub translations: BTreeMap<String, Translation>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Translation {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub introduction: Option<String>,
    #[serde(default)]
    pub introduction_file: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    #[serde(default)]
    pub apk: Option<PathBuf>,
    #[serde(default)]
    pub remarks: Option<String>,
    #[serde(default)]
    pub update_content: Option<String>,
    #[serde(default)]
    pub update_content_file: Option<PathBuf>,
    #[serde(default)]
    pub deployment: Option<DeploymentSpec>,
    #[serde(default)]
    pub key_uuid: Option<String>,
    #[serde(default)]
    pub gray: Option<GrayManifest>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeploymentSpec {
    Full,
    Gray,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrayManifest {
    #[serde(default)]
    pub msn_list: Vec<String>,
    #[serde(default)]
    pub msn_file: Option<PathBuf>,
    #[serde(default)]
    pub percent: Option<f64>,
    #[serde(default)]
    pub entity_ids: Vec<String>,
    #[serde(default)]
    pub start_time: Option<toml::Value>,
    #[serde(default)]
    pub time_zone: Option<String>,
    #[serde(default)]
    pub locations: Vec<String>,
    #[serde(default)]
    pub release_mode: Option<GrayReleaseModeArg>,
}

impl Manifest {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("cannot read manifest {}", path.display()))?;
        let mut m: Manifest = toml::from_str(&text)
            .with_context(|| format!("invalid manifest {}", path.display()))?;
        m.base_dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        if m.base_dir.as_os_str().is_empty() {
            m.base_dir = PathBuf::from(".");
        }
        Ok(m)
    }

    pub fn path(&self, p: &Path) -> PathBuf {
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            self.base_dir.join(p)
        }
    }

    pub fn pond(&self) -> Option<PondArg> {
        self.pond.map(|p| match p {
            PondArgSerde::Public => PondArg::Public,
            PondArgSerde::Private => PondArg::Private,
        })
    }

    pub fn visibility(&self) -> Visibility {
        match self.visibility {
            Some(VisibilitySpec::OwnChannel) => Visibility::OwnChannel,
            _ => Visibility::All,
        }
    }

    pub fn areas(&self) -> Result<Vec<Area>> {
        self.area.iter().map(parse_area).collect()
    }

    pub fn listing(&self) -> Result<&Listing> {
        self.listing
            .as_ref()
            .ok_or_else(|| anyhow!("manifest has no [listing] section"))
    }

    /// App introduction (inline or from `introduction_file`).
    pub fn introduction(&self) -> Result<Option<String>> {
        let Some(l) = &self.listing else {
            return Ok(None);
        };
        text_or_file(
            self,
            l.introduction.as_deref(),
            l.introduction_file.as_deref(),
        )
    }

    pub fn translation_introduction(&self, t: &Translation) -> Result<Option<String>> {
        text_or_file(
            self,
            t.introduction.as_deref(),
            t.introduction_file.as_deref(),
        )
    }
}

fn text_or_file(m: &Manifest, text: Option<&str>, file: Option<&Path>) -> Result<Option<String>> {
    match (text, file) {
        (Some(_), Some(_)) => bail!("use either an inline text or a file, not both"),
        (Some(t), None) => Ok(Some(t.trim().to_string())),
        (None, Some(f)) => {
            let p = m.path(f);
            Ok(Some(
                std::fs::read_to_string(&p)
                    .with_context(|| format!("cannot read {}", p.display()))?
                    .trim()
                    .to_string(),
            ))
        }
        (None, None) => Ok(None),
    }
}

pub fn parse_area(a: &AreaSpec) -> Result<Area> {
    Ok(match a {
        AreaSpec::Code(1) => Area::MainlandChina,
        AreaSpec::Code(2) => Area::HongKongMacauTaiwan,
        AreaSpec::Code(3) => Area::Overseas,
        AreaSpec::Code(n) => bail!("invalid area code {n} (expected 1, 2 or 3)"),
        AreaSpec::Name(s) => match s.to_ascii_lowercase().replace('-', "_").as_str() {
            "1" | "mainland" | "mainland_china" | "cn" | "china" => Area::MainlandChina,
            "2" | "hk_mo_tw" | "hkmotw" | "hongkong_macau_taiwan" => Area::HongKongMacauTaiwan,
            "3" | "overseas" | "global" | "international" => Area::Overseas,
            other => bail!("invalid area `{other}` (expected mainland, hk_mo_tw or overseas)"),
        },
    })
}

pub fn pond_of(p: Option<PondArg>) -> Pond {
    match p {
        Some(PondArg::Private) => Pond::Private,
        _ => Pond::Public,
    }
}

/// Release settings after merging the manifest with CLI overrides.
#[derive(Debug, Clone)]
pub struct ReleasePlan {
    pub apk: Option<PathBuf>,
    pub update_content: Option<String>,
    pub remarks: String,
    pub deployment: Deployment,
    pub gray: GrayOptions,
    pub notify_url: Option<String>,
    pub key_uuid: Option<String>,
}

impl ReleasePlan {
    /// Merge `manifest` (optional) with CLI `overrides`.
    pub fn build(manifest: Option<&Manifest>, o: &ReleaseOverrides) -> Result<Self> {
        let r = manifest.map(|m| m.release.clone()).unwrap_or_default();
        let mpath = |p: &Path| {
            manifest
                .map(|m| m.path(p))
                .unwrap_or_else(|| p.to_path_buf())
        };

        let apk = o.apk.clone().or_else(|| r.apk.as_deref().map(mpath));

        let update_content = if let Some(t) = &o.update_content {
            Some(t.trim().to_string())
        } else if let Some(f) = &o.update_content_file {
            Some(read_trimmed(f)?)
        } else if let Some(t) = &r.update_content {
            Some(t.trim().to_string())
        } else if let Some(f) = &r.update_content_file {
            Some(read_trimmed(&mpath(f))?)
        } else {
            None
        };

        let remarks = o
            .remarks
            .clone()
            .or(r.remarks.clone())
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| DEFAULT_REMARKS.to_string());

        let deployment = match (o.deployment, r.deployment) {
            (Some(DeploymentArg::Gray), _) | (None, Some(DeploymentSpec::Gray)) => Deployment::Gray,
            _ => Deployment::Full,
        };

        let gray = merge_gray(manifest, r.gray.as_ref(), &o.gray)?;
        if deployment == Deployment::Full && !gray.is_empty() {
            bail!("gray options were given but deployment is `full`; use --deployment gray or `release.deployment = \"gray\"`");
        }
        if deployment == Deployment::Gray
            && gray.gray_msn_list.as_ref().is_none_or(Vec::is_empty)
            && gray.gray_ppm.is_none()
        {
            bail!("gray deployment needs a gray MSN list (--gray-msn / release.gray.msn_list) or a percentage (--gray-percent / release.gray.percent)");
        }

        Ok(Self {
            apk,
            update_content,
            remarks,
            deployment,
            gray,
            notify_url: o
                .notify_url
                .clone()
                .or_else(|| manifest.and_then(|m| m.notify_url.clone())),
            key_uuid: o.key_uuid.clone().or(r.key_uuid),
        })
    }
}

fn read_trimmed(p: &Path) -> Result<String> {
    Ok(std::fs::read_to_string(p)
        .with_context(|| format!("cannot read {}", p.display()))?
        .trim()
        .to_string())
}

fn read_list(p: &Path) -> Result<Vec<String>> {
    Ok(read_trimmed(p)?
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect())
}

/// Merge gray options from the manifest and the CLI (CLI wins per field).
pub fn merge_gray(
    manifest: Option<&Manifest>,
    m: Option<&GrayManifest>,
    a: &GrayArgs,
) -> Result<GrayOptions> {
    let m = m.cloned().unwrap_or_default();
    let mpath = |p: &Path| {
        manifest
            .map(|x| x.path(p))
            .unwrap_or_else(|| p.to_path_buf())
    };

    let mut msn: Vec<String> = if !a.msn.is_empty() || a.msn_file.is_some() {
        let mut v = a.msn.clone();
        if let Some(f) = &a.msn_file {
            v.extend(read_list(f)?);
        }
        v
    } else {
        let mut v = m.msn_list.clone();
        if let Some(f) = &m.msn_file {
            v.extend(read_list(&mpath(f))?);
        }
        v
    };
    msn.retain(|s| !s.trim().is_empty());
    msn.dedup();

    let percent = a.percent.or(m.percent);
    let gray_ppm = match percent {
        Some(p) if !(0.0..=100.0).contains(&p) => {
            bail!("gray percent must be between 0 and 100, got {p}")
        }
        Some(p) => Some((p * 10_000.0).round() as u32),
        None => None,
    };
    let entities = if a.entity.is_empty() {
        m.entity_ids.clone()
    } else {
        a.entity.clone()
    };
    let locations = if a.location.is_empty() {
        m.locations.clone()
    } else {
        a.location.clone()
    };
    let start = match &a.start {
        Some(s) => Some(parse_time(s)?),
        None => match &m.start_time {
            Some(toml::Value::Integer(i)) => Some(*i),
            Some(toml::Value::String(s)) => Some(parse_time(s)?),
            Some(toml::Value::Datetime(d)) => Some(parse_time(&d.to_string())?),
            Some(other) => bail!("invalid release.gray.start_time: {other}"),
            None => None,
        },
    };
    let time_zone = a.time_zone.clone().or(m.time_zone.clone());
    let release_mode = a.release_mode.or(m.release_mode).map(|r| match r {
        GrayReleaseModeArg::SnPercentage => 0,
        GrayReleaseModeArg::SnOnly => 1,
    });

    let percentage_mode = gray_ppm.is_some()
        || !entities.is_empty()
        || !locations.is_empty()
        || start.is_some()
        || time_zone.is_some();
    Ok(GrayOptions {
        gray_msn_list: (!msn.is_empty()).then_some(msn),
        gray_version: percentage_mode.then_some(2),
        gray_ppm,
        gray_entity_id_list: (!entities.is_empty()).then_some(entities),
        gray_start_time: start,
        gray_time_zone: time_zone,
        deploy_location_id_list: (!locations.is_empty()).then_some(locations),
        gray_release_mode: release_mode,
    })
}

/// Parse unix seconds or an RFC 3339 timestamp.
pub fn parse_time(s: &str) -> Result<i64> {
    let s = s.trim();
    if let Ok(n) = s.parse::<i64>() {
        return Ok(n);
    }
    let dt = time::OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339)
        .with_context(|| format!("invalid time `{s}` (expected RFC 3339, e.g. 2026-12-10T08:00:00+01:00, or unix seconds)"))?;
    Ok(dt.unix_timestamp())
}

// ---- validation ------------------------------------------------------------------------

/// Collects validation problems so all of them can be reported at once.
#[derive(Debug, Default)]
pub struct Problems(pub Vec<String>);

impl Problems {
    pub fn push(&mut self, msg: impl Into<String>) {
        self.0.push(msg.into());
    }
    pub fn check(&mut self, ok: bool, msg: impl Into<String>) {
        if !ok {
            self.push(msg);
        }
    }
    pub fn len_between(&mut self, field: &str, value: Option<&str>, min: usize, max: usize) {
        match value {
            None => self.push(format!("{field} is required ({min}–{max} characters)")),
            Some(v) => {
                let n = v.chars().count();
                self.check(
                    (min..=max).contains(&n),
                    format!("{field} must be {min}–{max} characters, got {n}"),
                );
            }
        }
    }
    pub fn file(&mut self, field: &str, p: &Path) {
        self.check(
            p.is_file(),
            format!("{field}: file not found: {}", p.display()),
        );
    }
    pub fn into_result(self) -> Result<()> {
        if self.0.is_empty() {
            Ok(())
        } else {
            bail!("validation failed:\n  - {}", self.0.join("\n  - "))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListingFor {
    Create,
    Update,
}

pub fn validate_package(m: &Manifest, p: &mut Problems) {
    let ok = m.package_name.contains('.') && !m.package_name.contains(char::is_whitespace);
    p.check(
        ok,
        format!(
            "package_name `{}` does not look like an Android package name",
            m.package_name
        ),
    );
}

pub fn validate_listing(m: &Manifest, purpose: ListingFor, p: &mut Problems) {
    let Some(l) = &m.listing else {
        p.push("[listing] section is required");
        return;
    };
    if purpose == ListingFor::Create {
        p.check(
            l.name.as_deref().is_some_and(|n| !n.trim().is_empty()),
            "listing.name is required",
        );
        p.check(
            m.category.as_deref().is_some_and(|c| !c.trim().is_empty()),
            "category is required",
        );
    }
    let max_intro = if purpose == ListingFor::Create {
        1000
    } else {
        2500
    };
    match m.introduction() {
        Ok(i) => p.len_between("listing.introduction", i.as_deref(), 10, max_intro),
        Err(e) => p.push(format!("listing.introduction: {e:#}")),
    }
    match &l.icon {
        Some(i) => p.file("listing.icon", &m.path(i)),
        None => p.push("listing.icon is required"),
    }
    p.check(
        l.screenshots_vertical.len() <= MAX_SCREENSHOTS,
        format!("at most {MAX_SCREENSHOTS} vertical screenshots are allowed"),
    );
    p.check(
        l.screenshots_horizontal.len() <= MAX_SCREENSHOTS,
        format!("at most {MAX_SCREENSHOTS} horizontal screenshots are allowed"),
    );
    for s in l
        .screenshots_vertical
        .iter()
        .chain(&l.screenshots_horizontal)
    {
        p.file("screenshot", &m.path(s));
    }
    p.check(
        !m.terminals.is_empty(),
        "terminals must list at least one terminal model",
    );
    match m.areas() {
        Ok(a) => p.check(!a.is_empty(), "area must list at least one region"),
        Err(e) => p.push(format!("area: {e:#}")),
    }
    if purpose == ListingFor::Update && l.translations.is_empty() {
        p.push("updateAppDetail requires at least one [listing.translations.<code>] with `name` and `introduction`");
    }
    for (code, t) in &l.translations {
        if purpose == ListingFor::Update {
            match m.translation_introduction(t) {
                Ok(Some(_)) => {}
                Ok(None) => p.push(format!(
                    "listing.translations.{code}.introduction is required for a listing update"
                )),
                Err(_) => {}
            }
        }
        if purpose == ListingFor::Create || purpose == ListingFor::Update || t.name.is_some() {
            p.check(
                t.name.as_deref().is_some_and(|n| !n.trim().is_empty()),
                format!("listing.translations.{code}.name is required"),
            );
        }
        if let Err(e) = m.translation_introduction(t) {
            p.push(format!("listing.translations.{code}.introduction: {e:#}"));
        }
    }
    if let Some(u) = &m.notify_url {
        p.check(
            u.chars().count() <= 100,
            "notify_url must be at most 100 characters",
        );
    }
}

pub fn validate_release(
    plan: &ReleasePlan,
    need_apk: bool,
    need_update_content: bool,
    p: &mut Problems,
) {
    if need_apk {
        match &plan.apk {
            Some(a) => p.file("apk", a),
            None => p.push("an APK is required (--apk or release.apk)"),
        }
    }
    if need_update_content {
        p.len_between(
            "update content (--update-content / release.update_content)",
            plan.update_content.as_deref(),
            3,
            2500,
        );
    }
    p.len_between("remarks", Some(&plan.remarks), 10, 200);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(text: &str) -> Manifest {
        let mut m: Manifest = toml::from_str(text).unwrap();
        m.base_dir = PathBuf::from(".");
        m
    }

    #[test]
    fn parses_full_example() {
        let m = manifest(include_str!("../../../examples/sunmi.toml"));
        assert_eq!(m.package_name, "com.example.app");
        assert_eq!(
            m.areas().unwrap(),
            vec![
                Area::MainlandChina,
                Area::HongKongMacauTaiwan,
                Area::Overseas
            ]
        );
        assert!(m.listing.unwrap().translations.contains_key("en_US"));
    }

    #[test]
    fn rejects_unknown_fields() {
        assert!(toml::from_str::<Manifest>("package_name = \"a.b\"\ntypo = 1").is_err());
    }

    #[test]
    fn area_names_and_codes() {
        assert_eq!(parse_area(&AreaSpec::Code(3)).unwrap(), Area::Overseas);
        assert_eq!(
            parse_area(&AreaSpec::Name("HK-MO-TW".into())).unwrap(),
            Area::HongKongMacauTaiwan
        );
        assert!(parse_area(&AreaSpec::Name("mars".into())).is_err());
    }

    #[test]
    fn gray_percentage_sets_mode_and_ppm() {
        let args = GrayArgs {
            percent: Some(1.5),
            start: Some("2026-12-10T08:00:00+01:00".into()),
            ..Default::default()
        };
        let g = merge_gray(None, None, &args).unwrap();
        assert_eq!(g.gray_version, Some(2));
        assert_eq!(g.gray_ppm, Some(15_000));
        assert_eq!(g.gray_start_time, Some(1_796_886_000));
    }

    #[test]
    fn cli_overrides_manifest() {
        let m = manifest(
            "package_name = \"a.b\"\n[release]\nremarks = \"from manifest remarks\"\nupdate_content = \"abc\"\ndeployment = \"gray\"\n[release.gray]\nmsn_list = [\"M1\"]\n",
        );
        let o = ReleaseOverrides {
            remarks: Some("from cli remarks".into()),
            ..Default::default()
        };
        let plan = ReleasePlan::build(Some(&m), &o).unwrap();
        assert_eq!(plan.remarks, "from cli remarks");
        assert_eq!(plan.update_content.as_deref(), Some("abc"));
        assert_eq!(plan.deployment, Deployment::Gray);
        assert_eq!(plan.gray.gray_msn_list, Some(vec!["M1".to_string()]));
    }

    #[test]
    fn gray_without_targets_is_rejected() {
        let o = ReleaseOverrides {
            deployment: Some(DeploymentArg::Gray),
            ..Default::default()
        };
        assert!(ReleasePlan::build(None, &o).is_err());
    }

    #[test]
    fn gray_options_with_full_deployment_are_rejected() {
        let o = ReleaseOverrides {
            gray: GrayArgs {
                msn: vec!["M".into()],
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(ReleasePlan::build(None, &o).is_err());
    }

    #[test]
    fn length_checks() {
        let mut p = Problems::default();
        p.len_between("x", Some("short"), 10, 20);
        p.len_between("y", None, 1, 2);
        assert_eq!(p.0.len(), 2);
    }
}
