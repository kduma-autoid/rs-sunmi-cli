use std::path::Path;

use serde_json::json;
use sunmi_openapi::{file_md5, Client, Error, Result, UploadProgress};

use crate::models::*;
use crate::paths;

/// Maximum number of package names per `getAuditResult` call.
pub const AUDIT_BATCH_LIMIT: usize = 100;

/// High-level client for the Sunmi App Store OpenAPI.
#[derive(Debug, Clone)]
pub struct AppStore {
    client: Client,
}

impl AppStore {
    pub fn new(client: Client) -> Self {
        Self { client }
    }

    pub fn client(&self) -> &Client {
        &self.client
    }

    // ---- dictionaries ----------------------------------------------------------------

    /// App categories. `english = false` returns Chinese names.
    pub async fn categories(&self, english: bool) -> Result<Vec<Category>> {
        let req = ClassifyListRequest {
            lan_type: if english { 2 } else { 1 },
        };
        self.client.post(paths::GET_CLASSIFY_LIST, &req).await
    }

    pub async fn terminals(&self) -> Result<Vec<Terminal>> {
        self.client.post(paths::GET_TERMINAL_LIST, &json!({})).await
    }

    pub async fn languages(&self) -> Result<Vec<Language>> {
        self.client.post(paths::GET_LANGUAGE_LIST, &json!({})).await
    }

    // ---- uploads ---------------------------------------------------------------------

    pub async fn upload_apk(
        &self,
        file: &Path,
        key_uuid: Option<String>,
        progress: Option<UploadProgress>,
    ) -> Result<ApkUpload> {
        let params = UploadParams {
            md5: md5(file)?,
            file_type_key: FILE_TYPE_APK.to_string(),
            key_uuid,
        };
        self.client
            .upload(paths::UPLOAD_APK, file, &params, progress)
            .await
    }

    pub async fn upload_image(
        &self,
        file: &Path,
        kind: ImageKind,
        progress: Option<UploadProgress>,
    ) -> Result<ImageUpload> {
        let params = UploadParams {
            md5: md5(file)?,
            file_type_key: kind.file_type_key().to_string(),
            key_uuid: None,
        };
        self.client
            .upload(paths::UPLOAD_IMAGE, file, &params, progress)
            .await
    }

    // ---- apps ------------------------------------------------------------------------

    pub async fn create_app(&self, req: &CreateAppRequest) -> Result<()> {
        self.client
            .post_value(paths::CREATE_APP, req)
            .await
            .map(drop)
    }

    pub async fn app_detail(&self, package_name: &str, pond: Pond) -> Result<AppDetail> {
        self.client
            .post(paths::GET_APP_DETAIL, &package(package_name, pond))
            .await
    }

    pub async fn update_app_detail(&self, req: &UpdateAppDetailRequest) -> Result<()> {
        self.client
            .post_value(paths::UPDATE_APP_DETAIL, req)
            .await
            .map(drop)
    }

    pub async fn remove_app(&self, package_name: &str, pond: Pond) -> Result<()> {
        self.client
            .post_value(paths::REMOVE_APP, &package(package_name, pond))
            .await
            .map(drop)
    }

    // ---- versions --------------------------------------------------------------------

    pub async fn upgrade_version(&self, req: &UpgradeAppVersionRequest) -> Result<()> {
        self.client
            .post_value(paths::UPGRADE_APP_VERSION, req)
            .await
            .map(drop)
    }

    pub async fn newest_version(&self, req: &NewestVersionRequest) -> Result<NewestVersionInfo> {
        self.client
            .post(paths::GET_APP_NEWEST_VERSION_INFO, req)
            .await
    }

    pub async fn update_version_detail(&self, req: &UpdateVersionDetailRequest) -> Result<()> {
        self.client
            .post_value(paths::UPDATE_APP_VERSION_DETAIL, req)
            .await
            .map(drop)
    }

    // ---- audit -----------------------------------------------------------------------

    /// Audit results for any number of packages (split into batches of 100).
    pub async fn audit_result(
        &self,
        package_names: &[String],
        pond: Pond,
    ) -> Result<Vec<AuditResult>> {
        let mut out = Vec::with_capacity(package_names.len());
        for chunk in package_names.chunks(AUDIT_BATCH_LIMIT) {
            let req = AuditResultRequest {
                package_name_list: chunk.to_vec(),
                pond_type: pond,
            };
            let mut part: Vec<AuditResult> =
                self.client.post(paths::GET_AUDIT_RESULT, &req).await?;
            out.append(&mut part);
        }
        Ok(out)
    }

    /// Whether an app with this package name exists in the given pool.
    ///
    /// The API has no dedicated "not found" code, so this interprets `getAppDetail`:
    /// - success with a non-empty `package_name` → exists;
    /// - success with `null`/empty data → does not exist;
    /// - a business error other than a system error → does not exist
    ///   (the error is returned in [`AppPresence::Missing`] for diagnostics);
    /// - system errors (15000, 19105500), HTTP and transport errors are propagated.
    pub async fn app_presence(&self, package_name: &str, pond: Pond) -> Result<AppPresence> {
        let data = match self
            .client
            .post_value(paths::GET_APP_DETAIL, &package(package_name, pond))
            .await
        {
            Ok(v) => v,
            Err(e @ Error::Api { code, .. }) if !is_system_error(code) => {
                return Ok(AppPresence::Missing {
                    reason: Some(e.to_string()),
                })
            }
            Err(e) => return Err(e),
        };
        let has_package = data
            .get("package_name")
            .and_then(|v| v.as_str())
            .is_some_and(|s| !s.is_empty());
        if has_package {
            Ok(AppPresence::Exists)
        } else {
            Ok(AppPresence::Missing { reason: None })
        }
    }

    /// Shorthand for [`AppStore::app_presence`].
    pub async fn app_exists(&self, package_name: &str, pond: Pond) -> Result<bool> {
        Ok(matches!(
            self.app_presence(package_name, pond).await?,
            AppPresence::Exists
        ))
    }
}

/// Result of [`AppStore::app_presence`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppPresence {
    Exists,
    /// `reason` holds the API error that was interpreted as "not found", if any.
    Missing {
        reason: Option<String>,
    },
}

/// Sunmi "system error" codes, which must not be read as "app not found".
pub fn is_system_error(code: i64) -> bool {
    matches!(code, 15000 | 19105500)
}

fn package(package_name: &str, pond: Pond) -> PackageRequest {
    PackageRequest {
        package_name: package_name.to_string(),
        pond_type: pond,
    }
}

fn md5(file: &Path) -> Result<String> {
    file_md5(file).map_err(|source| Error::Io {
        path: file.display().to_string(),
        source,
    })
}
