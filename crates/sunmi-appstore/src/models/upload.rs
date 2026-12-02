use serde::{Deserialize, Serialize};

pub const FILE_TYPE_APK: &str = "appstore_apk";

/// Kind of image to upload (`file_type_key`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    Icon,
    VerticalScreenshot,
    HorizontalScreenshot,
}

impl ImageKind {
    pub fn file_type_key(self) -> &'static str {
        match self {
            ImageKind::Icon => "appstore_icon",
            ImageKind::VerticalScreenshot => "appstore_vscreenshot",
            ImageKind::HorizontalScreenshot => "appstore_hscreenshot",
        }
    }
}

/// `params` field of an upload.
#[derive(Debug, Clone, Serialize)]
pub struct UploadParams {
    pub md5: String,
    pub file_type_key: String,
    /// Channel private key id (signing tool only); APK uploads only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_uuid: Option<String>,
}

/// Result of `uploadApk`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApkUpload {
    pub uuid: String,
    #[serde(default)]
    pub package_name: String,
    #[serde(default)]
    pub signature: String,
    #[serde(default)]
    pub apk_size_origin: u64,
    #[serde(default)]
    pub version_code: i64,
    #[serde(default)]
    pub version_name: String,
    #[serde(default)]
    pub icon_temp_url: String,
    #[serde(default)]
    pub app_name: String,
}

/// Result of `uploadImage`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImageUpload {
    pub uuid: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}
