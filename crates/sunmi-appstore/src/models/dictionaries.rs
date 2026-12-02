use serde::{Deserialize, Serialize};

/// `getClassifyList` request. `lan_type`: 1 Chinese, 2 English.
#[derive(Debug, Clone, Serialize)]
pub struct ClassifyListRequest {
    pub lan_type: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    #[serde(default)]
    pub cf_id: String,
    #[serde(default)]
    pub cf_name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Terminal {
    #[serde(default)]
    pub mm_id: String,
    #[serde(default)]
    pub name: String,
    /// 0: portrait, 1: landscape.
    #[serde(default)]
    pub screen_type: i64,
    /// 0: not supported, 1: supported.
    #[serde(default)]
    pub support_landscape_portrait: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Language {
    #[serde(default)]
    pub lan_id: String,
    /// Locale code, e.g. `en_US`.
    #[serde(default)]
    pub code: String,
    /// Chinese description.
    #[serde(default)]
    pub zn: String,
    /// English description.
    #[serde(default)]
    pub en: String,
}
