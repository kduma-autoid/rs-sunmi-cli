use anyhow::Result;
use sunmi_appstore::models::ImageKind;

use crate::cli::{ImageKindArg, UploadCommand};
use crate::context::Ctx;
use crate::output;

pub async fn run(ctx: &Ctx, cmd: UploadCommand) -> Result<()> {
    let store = ctx.store()?;
    match cmd {
        UploadCommand::Apk { file, key_uuid } => {
            let r = store
                .upload_apk(&file, key_uuid, Some(output::progress("Uploading APK")))
                .await?;
            if ctx.json {
                return output::json(&r);
            }
            output::info(format!(
                "{} {} ({}) — {}",
                r.package_name, r.version_name, r.version_code, r.app_name
            ));
            println!("{}", r.uuid);
        }
        UploadCommand::Image { file, kind } => {
            let kind = match kind {
                ImageKindArg::Icon => ImageKind::Icon,
                ImageKindArg::Vscreenshot => ImageKind::VerticalScreenshot,
                ImageKindArg::Hscreenshot => ImageKind::HorizontalScreenshot,
            };
            let r = store
                .upload_image(&file, kind, Some(output::progress("Uploading image")))
                .await?;
            if ctx.json {
                return output::json(&r);
            }
            println!("{}", r.uuid);
        }
    }
    Ok(())
}
