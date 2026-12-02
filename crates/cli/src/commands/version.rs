use anyhow::{bail, Context, Result};
use serde_json::json;
use sunmi_appstore::models::{
    Deployment, NewestVersionRequest, UpdateVersionDetailRequest, UpgradeAppVersionRequest,
};

use crate::cli::{AuditTypeArg, DeployArgs, GrayStatusArg, UpgradeArgs, VersionCommand};
use crate::context::Ctx;
use crate::manifest::{merge_gray, validate_release, Manifest, Problems, ReleasePlan};
use crate::output;

use super::{audit, confirm};

pub async fn run(ctx: &Ctx, cmd: VersionCommand) -> Result<()> {
    match cmd {
        VersionCommand::Upgrade(a) => upgrade(ctx, a).await,
        VersionCommand::List {
            package_name,
            pond,
            history,
            page,
            size,
        } => {
            let store = ctx.store()?;
            let info = store
                .newest_version(&NewestVersionRequest {
                    package_name,
                    pond_type: ctx.pond(pond.pond, None),
                    get_extend_version_info: history,
                    page_num: page,
                    page_size: size,
                })
                .await?;
            if ctx.json {
                return output::json(&info);
            }
            let dep = |d: i64| if d == 1 { "gray" } else { "official" }.to_string();
            let mut rows: Vec<Vec<String>> = info
                .version_info
                .iter()
                .map(|v| {
                    vec![
                        "current".into(),
                        v.version_code.to_string(),
                        v.version_name.clone(),
                        dep(v.deployment_type),
                        date(v.update_date),
                        v.version_content.clone(),
                    ]
                })
                .collect();
            rows.extend(info.extend_version_info.iter().map(|v| {
                vec![
                    "history".into(),
                    v.version_code.to_string(),
                    v.version_name.clone(),
                    dep(v.deployment_type),
                    date(v.update_date),
                    v.update_content.clone(),
                ]
            }));
            output::info(format!(
                "{} ({}) — installs in channel: {}",
                info.app_name, info.package_name, info.self_channel_total_sn_install_num
            ));
            output::table(
                &["", "CODE", "NAME", "DEPLOYMENT", "UPDATED", "CONTENT"],
                &rows,
            );
            Ok(())
        }
        VersionCommand::Deploy(a) => deploy(ctx, a).await,
    }
}

fn date(ts: i64) -> String {
    let fmt =
        ::time::format_description::parse_borrowed::<2>("[year]-[month]-[day] [hour]:[minute]")
            .expect("valid format");
    ::time::OffsetDateTime::from_unix_timestamp(ts)
        .ok()
        .and_then(|d| d.format(&fmt).ok())
        .unwrap_or_else(|| ts.to_string())
}

async fn upgrade(ctx: &Ctx, a: UpgradeArgs) -> Result<()> {
    let manifest = if a.manifest.manifest.is_file() {
        Some(Manifest::load(&a.manifest.manifest)?)
    } else if a.package.is_none() {
        bail!(
            "manifest {} not found; pass --package or --manifest",
            a.manifest.manifest.display()
        );
    } else {
        None
    };
    let package_name = a
        .package
        .clone()
        .or_else(|| manifest.as_ref().map(|m| m.package_name.clone()))
        .context("package name is required")?;
    let plan = ReleasePlan::build(manifest.as_ref(), &a.release)?;
    let mut p = Problems::default();
    validate_release(&plan, a.apk_uuid.is_none(), true, &mut p);
    p.into_result()?;

    let store = ctx.store()?;
    let pond = ctx.pond(a.pond.pond, manifest.as_ref().and_then(Manifest::pond));
    let (apk_uuid, version_code) = match (&a.apk_uuid, a.dry_run) {
        (Some(u), _) => (u.clone(), None),
        (None, true) => (
            format!(
                "<upload:{}>",
                plan.apk.as_ref().expect("validated").display()
            ),
            None,
        ),
        (None, false) => {
            let up = store
                .upload_apk(
                    plan.apk.as_ref().expect("validated"),
                    plan.key_uuid.clone(),
                    Some(output::progress("Uploading APK")),
                )
                .await?;
            if !up.package_name.is_empty() && up.package_name != package_name {
                bail!(
                    "the APK package name `{}` does not match `{package_name}`",
                    up.package_name
                );
            }
            output::info(format!(
                "Uploaded {} {} ({})",
                up.package_name, up.version_name, up.version_code
            ));
            (up.uuid, Some(up.version_code))
        }
    };
    let req = UpgradeAppVersionRequest {
        package_name: package_name.clone(),
        remarks: plan.remarks.clone(),
        update_content: plan.update_content.clone().unwrap_or_default(),
        update_flag: plan.deployment,
        apk_uuid: apk_uuid.clone(),
        notify_url: plan.notify_url.clone(),
        pond_type: pond,
        gray: plan.gray.clone(),
    };
    if a.dry_run {
        output::info("Dry run: would call upgradeAppVersion with:");
        return output::json(&req);
    }
    store.upgrade_version(&req).await?;
    let summary = json!({
        "action": "upgrade", "status": "submitted", "package_name": package_name,
        "apk_uuid": apk_uuid, "version_code": version_code,
    });
    if !a.wait.wait {
        if ctx.json {
            return output::json(&summary);
        }
        output::info(format!(
            "Submitted version upgrade of {package_name} for review."
        ));
        return Ok(());
    }
    output::info(format!(
        "Submitted version upgrade of {package_name}; waiting for the audit…"
    ));
    let outcome = audit::wait_for(
        &store,
        &package_name,
        pond,
        AuditTypeArg::Upgrade,
        version_code,
        a.wait.interval,
        a.wait.timeout,
    )
    .await?;
    audit::report(ctx, &package_name, &outcome, Some(summary))
}

async fn deploy(ctx: &Ctx, a: DeployArgs) -> Result<()> {
    if a.full == a.gray {
        bail!("pass exactly one of --full or --gray");
    }
    let gray = merge_gray(None, None, &a.gray_opts)?;
    if a.full && !gray.is_empty() {
        bail!("gray options cannot be combined with --full");
    }
    let pond = ctx.pond(a.pond.pond, None);
    let req = UpdateVersionDetailRequest {
        package_name: a.package_name.clone(),
        version_code: a.version_code,
        deployment_type: if a.full {
            Deployment::Full
        } else {
            Deployment::Gray
        },
        pond_type: pond,
        gray_status: a.gray_status.map(|s| match s {
            GrayStatusArg::Resume => 1,
            GrayStatusArg::Pause => 2,
        }),
        ignore_invalid_gray_msn: a.ignore_invalid_msn.then_some(1),
        gray,
    };
    if a.dry_run {
        output::info("Dry run: would call updateAppVersionDetail with:");
        return output::json(&req);
    }
    if a.full
        && !a.yes
        && !confirm(&format!(
            "Switch {} version {} to full deployment? This cannot be undone.",
            a.package_name, a.version_code
        ))?
    {
        bail!("aborted");
    }
    ctx.store()?.update_version_detail(&req).await?;
    if ctx.json {
        return output::json(
            &json!({"action": "deploy", "status": "updated", "package_name": a.package_name, "version_code": a.version_code}),
        );
    }
    output::info(format!(
        "Updated deployment of {} version {}.",
        a.package_name, a.version_code
    ));
    Ok(())
}
