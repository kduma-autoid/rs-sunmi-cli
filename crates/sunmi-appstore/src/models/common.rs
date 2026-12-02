use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

/// App store pool (`pond_type`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize_repr, Deserialize_repr)]
#[repr(u8)]
pub enum Pond {
    #[default]
    Public = 0,
    Private = 1,
}

/// Distribution region (`area`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize_repr, Deserialize_repr)]
#[repr(u8)]
pub enum Area {
    MainlandChina = 1,
    HongKongMacauTaiwan = 2,
    Overseas = 3,
}

impl Area {
    pub fn code(self) -> u8 {
        self as u8
    }
}

/// Visibility of the app (`range`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize_repr, Deserialize_repr)]
#[repr(u8)]
pub enum Visibility {
    #[default]
    All = 0,
    OwnChannel = 1,
}

/// Deployment type used by `createApp` (`deployment_type`), `upgradeAppVersion`
/// (`update_flag`) and `updateAppVersionDetail` (`deployment_type`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize_repr, Deserialize_repr)]
#[repr(u8)]
pub enum Deployment {
    #[default]
    Full = 1,
    Gray = 2,
}

/// Multilingual app name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalizedName {
    pub lan_id: String,
    pub name: String,
}

/// Multilingual app introduction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalizedIntroduction {
    pub lan_id: String,
    pub introduction: String,
}

/// Gray (staged) release options shared by create/upgrade/update-version requests.
///
/// Everything except `gray_msn_list` only applies when `gray_version = 2`
/// (percentage-based gray mode).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrayOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gray_msn_list: Option<Vec<String>>,
    /// 0: default gray, 2: percentage-based gray.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gray_version: Option<u8>,
    /// 0..=1_000_000, where 10_000 = 1%.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gray_ppm: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gray_entity_id_list: Option<Vec<String>>,
    /// Unix timestamp (seconds).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gray_start_time: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gray_time_zone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deploy_location_id_list: Option<Vec<String>>,
    /// 0: SN + percentage, 1: SN only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gray_release_mode: Option<u8>,
}

impl GrayOptions {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// Request containing only a package name and pool.
#[derive(Debug, Clone, Serialize)]
pub struct PackageRequest {
    pub package_name: String,
    pub pond_type: Pond,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enums_serialize_as_integers() {
        assert_eq!(serde_json::to_string(&Pond::Private).unwrap(), "1");
        assert_eq!(serde_json::to_string(&Deployment::Gray).unwrap(), "2");
        assert_eq!(
            serde_json::to_string(&vec![Area::MainlandChina, Area::Overseas]).unwrap(),
            "[1,3]"
        );
        assert_eq!(serde_json::to_string(&Visibility::OwnChannel).unwrap(), "1");
    }

    #[test]
    fn empty_gray_options_serialize_to_nothing() {
        assert_eq!(
            serde_json::to_string(&GrayOptions::default()).unwrap(),
            "{}"
        );
    }
}
