use anyhow::{bail, Result};
use serde_json::json;

use crate::cli::AppCommand;
use crate::context::Ctx;
use crate::manifest::{
    validate_listing, validate_package, validate_release, ListingFor, Manifest, Problems,
    ReleasePlan,
};
use crate::output;

use super::{confirm, listing};

pub async fn run(ctx: &Ctx, cmd: AppCommand) -> Result<()> {
    match cmd {
        AppCommand::Show { package_name, pond } => {
            let store = ctx.store()?;
            let d = store
                .app_detail(&package_name, ctx.pond(pond.pond, None))
                .await?;
            if ctx.json {
                return output::json(&d);
            }
            let area: Vec<String> = d
                .area
                .iter()
                .map(|a| {
                    a.as_str()
                        .map(String::from)
                        .unwrap_or_else(|| a.to_string())
                })
                .collect();
            let rows = vec![
                vec!["package".into(), d.package_name.clone()],
                vec!["name".into(), d.app_name.clone()],
                vec![
                    "category".into(),
                    format!("{} / {}", d.cf_en_name, d.cf_name),
                ],
                vec!["terminals".into(), d.terminals.join(", ")],
                vec!["area".into(), area.join(", ")],
                vec![
                    "visibility".into(),
                    if d.range == 1 {
                        "own channel".into()
                    } else {
                        "all".into()
                    },
                ],
                vec!["icon".into(), d.icon_url.clone()],
                vec![
                    "screenshots".into(),
                    format!(
                        "{} vertical, {} horizontal",
                        d.pic_vertical_screen_list.len(),
                        d.pic_horizontal_screen_list.len()
                    ),
                ],
                vec![
                    "languages".into(),
                    d.language
                        .iter()
                        .map(|l| format!("{}: {}", l.code, l.name))
                        .collect::<Vec<_>>()
                        .join("; "),
                ],
                vec!["introduction".into(), d.app_introduction.clone()],
            ];
            output::table(&["FIELD", "VALUE"], &rows);
        }
        AppCommand::Create {
            manifest,
            release,
            pond,
            dry_run,
        } => {
            let m = Manifest::load(&manifest.manifest)?;
            let plan = ReleasePlan::build(Some(&m), &release)?;
            let mut p = Problems::default();
            validate_package(&m, &mut p);
            validate_listing(&m, ListingFor::Create, &mut p);
            validate_release(&plan, true, false, &mut p);
            p.into_result()?;
            let store = ctx.store()?;
            let pond = ctx.pond(pond.pond, m.pond());
            let (_, summary) = create(&store, &ctx.dicts(&store), &m, &plan, pond, dry_run).await?;
            if ctx.json {
                if let Some(s) = summary {
                    output::json(&s)?;
                }
            }
        }
        AppCommand::Update(args) => listing::sync(ctx, args).await?,
        AppCommand::Remove {
            package_name,
            pond,
            yes,
            dry_run,
        } => {
            let pond = ctx.pond(pond.pond, None);
            if dry_run {
                output::info(format!(
                    "Dry run: would remove {package_name} ({pond:?} store)"
                ));
                return Ok(());
            }
            if !yes
                && !confirm(&format!(
                    "Remove {package_name} from the {pond:?} Sunmi App Store?"
                ))?
            {
                bail!("aborted");
            }
            ctx.store()?.remove_app(&package_name, pond).await?;
            if ctx.json {
                return output::json(
                    &json!({"action": "remove", "package_name": package_name, "status": "removed"}),
                );
            }
            output::info(format!("Removed {package_name}."));
        }
    }
    Ok(())
}

/// Upload everything and call `createApp`.
///
/// Returns the uploaded APK info and a JSON summary (both `None` in dry-run).
pub async fn create(
    store: &sunmi_appstore::AppStore,
    dicts: &crate::dicts::Dicts<'_>,
    m: &Manifest,
    plan: &ReleasePlan,
    pond: sunmi_appstore::models::Pond,
    dry_run: bool,
) -> Result<(
    Option<sunmi_appstore::models::ApkUpload>,
    Option<serde_json::Value>,
)> {
    let apk_path = plan.apk.clone().expect("validated");
    let apk = if dry_run {
        None
    } else {
        let a = store
            .upload_apk(
                &apk_path,
                plan.key_uuid.clone(),
                Some(output::progress("Uploading APK")),
            )
            .await?;
        check_package(m, &a)?;
        Some(a)
    };
    let apk_uuid = apk
        .as_ref()
        .map(|a| a.uuid.clone())
        .unwrap_or_else(|| format!("<upload:{}>", apk_path.display()));
    let req = listing::create_request(store, dicts, m, plan, apk_uuid, pond, dry_run).await?;
    if dry_run {
        output::info("Dry run: would call createApp with:");
        output::json(&req)?;
        return Ok((None, None));
    }
    store.create_app(&req).await?;
    let a = apk.expect("uploaded");
    output::info(format!(
        "Created {} {} ({}) — waiting for Sunmi review.",
        m.package_name, a.version_name, a.version_code
    ));
    let summary = json!({
        "action": "create", "status": "submitted", "package_name": m.package_name,
        "version_code": a.version_code, "version_name": a.version_name, "apk_uuid": a.uuid,
    });
    Ok((Some(a), Some(summary)))
}

pub fn check_package(m: &Manifest, apk: &sunmi_appstore::models::ApkUpload) -> Result<()> {
    if !apk.package_name.is_empty() && apk.package_name != m.package_name {
        bail!(
            "the APK package name `{}` does not match the manifest package_name `{}`",
            apk.package_name,
            m.package_name
        );
    }
    Ok(())
}
