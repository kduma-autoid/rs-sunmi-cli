use std::path::Path;

use anyhow::{bail, Result};
use serde_json::json;
use sunmi_appstore::models::{NewestVersionRequest, UpgradeAppVersionRequest};
use sunmi_appstore::AppPresence;

use crate::cli::{AuditTypeArg, PublishArgs};
use crate::context::Ctx;
use crate::manifest::{
    validate_listing, validate_package, validate_release, ListingFor, Manifest, Problems,
    ReleasePlan,
};
use crate::output;

use super::{app, audit};

/// `publish`: create the app when it does not exist yet, otherwise upgrade it.
pub async fn run(ctx: &Ctx, a: PublishArgs) -> Result<()> {
    let m = Manifest::load(&a.manifest.manifest)?;
    let plan = ReleasePlan::build(Some(&m), &a.release)?;
    let store = ctx.store()?;
    let pond = ctx.pond(a.pond.pond, m.pond());

    let presence = store.app_presence(&m.package_name, pond).await?;
    let exists = presence == AppPresence::Exists;
    output::info(format!(
        "{} {} in the {:?} store → {}",
        m.package_name,
        if exists { "exists" } else { "does not exist" },
        pond,
        if exists {
            "upgrading version"
        } else {
            "creating app"
        }
    ));
    if let AppPresence::Missing { reason: Some(r) } = &presence {
        output::info(format!("  (getAppDetail answered: {r})"));
    }

    let mut p = Problems::default();
    validate_package(&m, &mut p);
    if exists {
        validate_release(&plan, true, true, &mut p);
    } else {
        validate_listing(&m, ListingFor::Create, &mut p);
        validate_release(&plan, true, false, &mut p);
    }
    p.into_result()?;

    let (kind, version_code, summary) = if exists {
        let current = store
            .newest_version(&NewestVersionRequest {
                package_name: m.package_name.clone(),
                pond_type: pond,
                get_extend_version_info: false,
                page_num: 1,
                page_size: 1,
            })
            .await
            .ok()
            .and_then(|i| i.latest_version_code());

        let apk_path = plan.apk.clone().expect("validated");
        if a.dry_run {
            let req = UpgradeAppVersionRequest {
                package_name: m.package_name.clone(),
                remarks: plan.remarks.clone(),
                update_content: plan.update_content.clone().unwrap_or_default(),
                update_flag: plan.deployment,
                apk_uuid: format!("<upload:{}>", apk_path.display()),
                notify_url: plan.notify_url.clone(),
                pond_type: pond,
                gray: plan.gray.clone(),
            };
            if let Some(c) = current {
                output::info(format!("Current version code: {c}"));
            }
            output::info("Dry run: would upload the APK and call upgradeAppVersion with:");
            return output::json(&req);
        }

        let up = store
            .upload_apk(
                &apk_path,
                plan.key_uuid.clone(),
                Some(output::progress("Uploading APK")),
            )
            .await?;
        app::check_package(&m, &up)?;
        if let Some(c) = current {
            if up.version_code <= c {
                bail!(
                    "the APK version code {} must be higher than the current version code {c}",
                    up.version_code
                );
            }
        }
        store
            .upgrade_version(&UpgradeAppVersionRequest {
                package_name: m.package_name.clone(),
                remarks: plan.remarks.clone(),
                update_content: plan.update_content.clone().unwrap_or_default(),
                update_flag: plan.deployment,
                apk_uuid: up.uuid.clone(),
                notify_url: plan.notify_url.clone(),
                pond_type: pond,
                gray: plan.gray.clone(),
            })
            .await?;
        let summary = json!({
            "action": "upgrade", "status": "submitted", "package_name": m.package_name,
            "version_code": up.version_code, "version_name": up.version_name, "apk_uuid": up.uuid,
            "previous_version_code": current,
        });
        output::info(format!(
            "Submitted {} {} ({}) for review.",
            m.package_name, up.version_name, up.version_code
        ));
        (AuditTypeArg::Upgrade, Some(up.version_code), summary)
    } else {
        match app::create(&store, &m, &plan, pond, a.dry_run).await? {
            (_, None) => return Ok(()),
            (_, Some(summary)) => (AuditTypeArg::NewApp, None, summary),
        }
    };

    if a.wait.wait {
        let outcome = audit::wait_for(
            &store,
            &m.package_name,
            pond,
            kind,
            version_code,
            a.wait.interval,
            a.wait.timeout,
        )
        .await?;
        return audit::report(ctx, &m.package_name, &outcome, Some(summary));
    }
    if ctx.json {
        output::json(&summary)?;
    }
    Ok(())
}

/// `validate`: local manifest checks only.
pub fn validate(ctx: &Ctx, path: &Path) -> Result<()> {
    let m = Manifest::load(path)?;
    let mut p = Problems::default();
    validate_package(&m, &mut p);
    if m.listing.is_some() {
        validate_listing(&m, ListingFor::Create, &mut p);
    }
    match ReleasePlan::build(Some(&m), &Default::default()) {
        Ok(plan) => {
            let has_content = plan.update_content.is_some();
            validate_release(&plan, false, has_content, &mut p);
            if let Some(apk) = &plan.apk {
                if !apk.is_file() {
                    output::info(format!(
                        "note: release.apk {} does not exist yet (build it before publishing)",
                        apk.display()
                    ));
                }
            }
        }
        Err(e) => p.push(format!("{e:#}")),
    }
    let ok = p.0.is_empty();
    if ctx.json {
        output::json(&json!({"valid": ok, "problems": p.0}))?;
    }
    p.into_result()?;
    if !ctx.json {
        output::info(format!("{}: OK", path.display()));
    }
    Ok(())
}
