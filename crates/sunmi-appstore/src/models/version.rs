use serde::{Deserialize, Serialize};

use super::{null_default, Deployment, GrayOptions, Pond};

/// `upgradeAppVersion` request.
#[derive(Debug, Clone, Serialize)]
pub struct UpgradeAppVersionRequest {
    pub package_name: String,
    /// 10–200 characters.
    pub remarks: String,
    /// 3–2500 characters.
    pub update_content: String,
    pub update_flag: Deployment,
    pub apk_uuid: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notify_url: Option<String>,
    pub pond_type: Pond,
    #[serde(flatten)]
    pub gray: GrayOptions,
}

/// `getAppNewestVersionInfo` request.
#[derive(Debug, Clone, Serialize)]
pub struct NewestVersionRequest {
    pub package_name: String,
    pub pond_type: Pond,
    pub get_extend_version_info: bool,
    pub page_num: u32,
    pub page_size: u32,
}

/// `updateAppVersionDetail` request.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateVersionDetailRequest {
    pub package_name: String,
    pub version_code: i64,
    /// Switching to `Full` is irreversible.
    pub deployment_type: Deployment,
    pub pond_type: Pond,
    /// 0: no change, 1: resume gray, 2: pause gray.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gray_status: Option<u8>,
    /// 0: no, 1: ignore invalid MSNs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignore_invalid_gray_msn: Option<u8>,
    #[serde(flatten)]
    pub gray: GrayOptions,
}

/// Current version (official or gray) in `getAppNewestVersionInfo`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VersionInfo {
    #[serde(default)]
    pub version_code: i64,
    #[serde(default)]
    pub version_name: String,
    #[serde(default)]
    pub update_date: i64,
    #[serde(default)]
    pub version_content: String,
    #[serde(default)]
    pub remarks: String,
    /// NOTE: in responses 0 = official, 1 = gray.
    #[serde(default)]
    pub deployment_type: i64,
}

/// Historical version in `getAppNewestVersionInfo`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExtendVersionInfo {
    #[serde(default)]
    pub version_code: i64,
    #[serde(default)]
    pub version_name: String,
    #[serde(default)]
    pub update_date: i64,
    #[serde(default)]
    pub update_content: String,
    #[serde(default)]
    pub remarks: String,
    /// 0 = official, 1 = gray.
    #[serde(default)]
    pub deployment_type: i64,
    /// 1: gray running, 2: gray paused.
    #[serde(default)]
    pub gray_status: Option<i64>,
    #[serde(default)]
    pub gray_ppm: Option<i64>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// `getAppNewestVersionInfo` response.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NewestVersionInfo {
    #[serde(default)]
    pub package_name: String,
    #[serde(default)]
    pub app_name: String,
    #[serde(default)]
    pub icon_url: String,
    #[serde(default)]
    pub cf_id: String,
    #[serde(default)]
    pub cf_name: String,
    #[serde(default)]
    pub cf_name_en: String,
    #[serde(default)]
    pub app_introduction: String,
    /// JSON-encoded string array, e.g. `"[\"T2\",\"V2\"]"`.
    #[serde(default, deserialize_with = "null_default")]
    pub terminals: String,
    /// JSON-encoded string array, e.g. `"[\"1\",\"3\"]"`.
    #[serde(default, deserialize_with = "null_default")]
    pub area: String,
    #[serde(default)]
    pub range: i64,
    #[serde(default, deserialize_with = "null_default")]
    pub version_info: Vec<VersionInfo>,
    #[serde(default, deserialize_with = "null_default")]
    pub extend_version_info: Vec<ExtendVersionInfo>,
    #[serde(default)]
    pub extend_version_count: i64,
    #[serde(default)]
    pub self_channel_total_sn_install_num: i64,
    #[serde(default)]
    pub pond_type: i64,
}

impl NewestVersionInfo {
    /// Highest version code among the current official/gray versions.
    pub fn latest_version_code(&self) -> Option<i64> {
        self.version_info.iter().map(|v| v.version_code).max()
    }

    /// Decoded `terminals` list.
    pub fn terminal_list(&self) -> Vec<String> {
        serde_json::from_str(&self.terminals).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_documented_example() {
        let v: NewestVersionInfo = serde_json::from_str(
            r#"{"app_name":"MyApp","package_name":"com.example.app","language":null,"terminals":"[\"T2\",\"V2\"]","area":"[\"1\"]","range":0,
                "version_info":[{"version_code":10,"version_name":"1.0.0","update_date":1725503361,"version_content":"Initial","remarks":"","deployment_type":0}],
                "extend_version_info":[],"extend_version_count":0,"self_channel_total_sn_install_num":0,"pond_type":0}"#,
        )
        .unwrap();
        assert_eq!(v.latest_version_code(), Some(10));
        assert_eq!(v.terminal_list(), vec!["T2", "V2"]);
    }
}
