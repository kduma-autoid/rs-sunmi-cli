//! Listing assets and requests built from the manifest (create / update detail).

use anyhow::{Context, Result};
use serde_json::json;
use sunmi_appstore::models::{
    CreateAppRequest, ImageKind, LocalizedIntroduction, LocalizedName, Pond, UpdateAppDetailRequest,
};
use sunmi_appstore::AppStore;

use crate::cli::SyncListingArgs;
use crate::context::Ctx;
use crate::dicts::Dicts;
use crate::manifest::{
    validate_listing, validate_package, ListingFor, Manifest, Problems, ReleasePlan,
};
use crate::{output, resolve};

/// UUIDs of uploaded listing images (placeholders in dry-run mode).
pub struct Assets {
    pub icon: String,
    pub vertical: Vec<String>,
    pub horizontal: Vec<String>,
}

pub async fn upload_assets(store: &AppStore, m: &Manifest, dry_run: bool) -> Result<Assets> {
    let l = m.listing()?;
    let icon_path = m.path(l.icon.as_ref().context("listing.icon is required")?);
    let up = |path: std::path::PathBuf, kind: ImageKind| async move {
        if dry_run {
            return Ok::<_, anyhow::Error>(format!("<upload:{}>", path.display()));
        }
        let label = format!(
            "Uploading {}",
            path.file_name().unwrap_or_default().to_string_lossy()
        );
        let r = store
            .upload_image(&path, kind, Some(output::progress(&label)))
            .await
            .with_context(|| format!("uploading {}", path.display()))?;
        Ok(r.uuid)
    };
    let icon = up(icon_path, ImageKind::Icon).await?;
    let mut vertical = Vec::new();
    for s in &l.screenshots_vertical {
        vertical.push(up(m.path(s), ImageKind::VerticalScreenshot).await?);
    }
    let mut horizontal = Vec::new();
    for s in &l.screenshots_horizontal {
        horizontal.push(up(m.path(s), ImageKind::HorizontalScreenshot).await?);
    }
    Ok(Assets {
        icon,
        vertical,
        horizontal,
    })
}

pub async fn localized(
    dicts: &Dicts<'_>,
    m: &Manifest,
) -> Result<(Vec<LocalizedName>, Vec<LocalizedIntroduction>)> {
    let l = m.listing()?;
    let ids = resolve::languages(dicts, l.translations.keys()).await?;
    let mut names = Vec::new();
    let mut intros = Vec::new();
    for (key, t) in &l.translations {
        let lan_id = ids[key].clone();
        if let Some(n) = &t.name {
            names.push(LocalizedName {
                lan_id: lan_id.clone(),
                name: n.trim().to_string(),
            });
        }
        if let Some(i) = m.translation_introduction(t)? {
            intros.push(LocalizedIntroduction {
                lan_id,
                introduction: i,
            });
        }
    }
    Ok((names, intros))
}

/// Build a `createApp` request (uploads listing images unless `dry_run`).
pub async fn create_request(
    store: &AppStore,
    dicts: &Dicts<'_>,
    m: &Manifest,
    plan: &ReleasePlan,
    apk_uuid: String,
    pond: Pond,
    dry_run: bool,
) -> Result<CreateAppRequest> {
    let l = m.listing()?;
    let cf_id = resolve::category(dicts, m.category.as_deref().unwrap_or_default()).await?;
    let terminals = resolve::terminals(dicts, &m.terminals).await?;
    let (language, language_introduction) = localized(dicts, m).await?;
    let assets = upload_assets(store, m, dry_run).await?;
    Ok(CreateAppRequest {
        app_name: l.name.clone().unwrap_or_default().trim().to_string(),
        icon_url_uuid: assets.icon,
        pic_vertical_screen_uuid: assets.vertical,
        pic_horizontal_screen_uuid: assets.horizontal,
        apk_uuid,
        app_introduction: m.introduction()?.unwrap_or_default(),
        cf_id,
        terminals,
        area: m.areas()?,
        range: m.visibility(),
        deployment_type: plan.deployment,
        language,
        language_introduction,
        remarks: plan.remarks.clone().unwrap_or_default(),
        notify_url: plan.notify_url.clone(),
        pond_type: pond,
        gray: plan.gray.clone(),
    })
}

pub async fn sync(ctx: &Ctx, args: SyncListingArgs) -> Result<()> {
    let m = Manifest::load(&args.manifest.manifest)?;
    let mut p = Problems::default();
    validate_package(&m, &mut p);
    validate_listing(&m, ListingFor::Update, &mut p);
    p.into_result()?;
    if m.listing.as_ref().is_some_and(|l| l.name.is_some()) {
        output::info(
            "note: listing.name is not sent — updateAppDetail has no app name field; \
             names are updated through [listing.translations.<code>].name",
        );
    }

    let store = ctx.store()?;
    let pond = ctx.pond(args.pond.pond, m.pond());
    let dicts = ctx.dicts(&store);
    let terminals = resolve::terminals(&dicts, &m.terminals).await?;
    let (language, language_introduction) = localized(&dicts, &m).await?;
    let assets = upload_assets(&store, &m, args.dry_run).await?;
    let req = UpdateAppDetailRequest {
        package_name: m.package_name.clone(),
        language,
        app_introduction: m.introduction()?.unwrap_or_default(),
        language_introduction,
        terminals,
        pic_vertical_screen_uuid: assets.vertical,
        pic_horizontal_screen_uuid: assets.horizontal,
        area: m.areas()?.iter().map(|a| a.code().to_string()).collect(),
        range: m.visibility(),
        notify_url: args.notify_url.or(m.notify_url.clone()),
        icon_url_uuid: assets.icon,
        pond_type: pond,
    };

    if args.dry_run {
        output::info("Dry run: would call updateAppDetail with:");
        return output::json(&req);
    }
    store.update_app_detail(&req).await?;
    if ctx.json {
        return output::json(
            &json!({"action": "update-detail", "package_name": m.package_name, "status": "submitted"}),
        );
    }
    output::info(format!(
        "Submitted listing update for {} — it will be reviewed by Sunmi.",
        m.package_name
    ));
    Ok(())
}
