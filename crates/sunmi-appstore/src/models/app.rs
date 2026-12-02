use serde::{Deserialize, Serialize};

use super::{
    null_default, Area, Deployment, GrayOptions, LocalizedIntroduction, LocalizedName, Pond,
    Visibility,
};

/// `createApp` request.
#[derive(Debug, Clone, Serialize)]
pub struct CreateAppRequest {
    pub app_name: String,
    pub icon_url_uuid: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pic_vertical_screen_uuid: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pic_horizontal_screen_uuid: Vec<String>,
    pub apk_uuid: String,
    /// 10–1000 characters.
    pub app_introduction: String,
    pub cf_id: String,
    pub terminals: Vec<String>,
    pub area: Vec<Area>,
    pub range: Visibility,
    pub deployment_type: Deployment,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub language: Vec<LocalizedName>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub language_introduction: Vec<LocalizedIntroduction>,
    /// 10–200 characters.
    pub remarks: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notify_url: Option<String>,
    pub pond_type: Pond,
    #[serde(flatten)]
    pub gray: GrayOptions,
}

/// `updateAppDetail` request. All listing fields are required by the API.
///
/// Note: unlike `createApp`, the API documents `area` here as a string array.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateAppDetailRequest {
    pub package_name: String,
    pub language: Vec<LocalizedName>,
    /// 10–2500 characters.
    pub app_introduction: String,
    pub language_introduction: Vec<LocalizedIntroduction>,
    pub terminals: Vec<String>,
    pub pic_vertical_screen_uuid: Vec<String>,
    pub pic_horizontal_screen_uuid: Vec<String>,
    pub area: Vec<String>,
    pub range: Visibility,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notify_url: Option<String>,
    pub icon_url_uuid: String,
    pub pond_type: Pond,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetailLocalizedName {
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetailLocalizedIntroduction {
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub introduction: String,
}

/// `getAppDetail` response.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppDetail {
    #[serde(default)]
    pub package_name: String,
    #[serde(default)]
    pub app_name: String,
    #[serde(default)]
    pub cf_name: String,
    #[serde(default)]
    pub cf_en_name: String,
    #[serde(default)]
    pub icon_url: String,
    #[serde(default, deserialize_with = "null_default")]
    pub pic_vertical_screen_list: Vec<String>,
    #[serde(default, deserialize_with = "null_default")]
    pub pic_horizontal_screen_list: Vec<String>,
    #[serde(default)]
    pub app_introduction: String,
    /// Region codes as returned by the API (documented as strings, e.g. `"1"`).
    #[serde(default, deserialize_with = "null_default")]
    pub area: Vec<serde_json::Value>,
    #[serde(default)]
    pub range: i64,
    #[serde(default, deserialize_with = "null_default")]
    pub language: Vec<DetailLocalizedName>,
    #[serde(default, deserialize_with = "null_default")]
    pub language_introduction: Vec<DetailLocalizedIntroduction>,
    #[serde(default)]
    pub remarks: String,
    #[serde(default, deserialize_with = "null_default")]
    pub terminals: Vec<String>,
    #[serde(default)]
    pub pond_type: i64,
    #[serde(default)]
    pub is_param_app: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_request_wire_format() {
        let req = CreateAppRequest {
            app_name: "MyApp".into(),
            icon_url_uuid: "icon".into(),
            pic_vertical_screen_uuid: vec!["v1".into()],
            pic_horizontal_screen_uuid: vec![],
            apk_uuid: "apk".into(),
            app_introduction: "intro intro".into(),
            cf_id: "cf".into(),
            terminals: vec!["T2".into()],
            area: vec![Area::MainlandChina, Area::Overseas],
            range: Visibility::All,
            deployment_type: Deployment::Full,
            language: vec![LocalizedName {
                lan_id: "L".into(),
                name: "N".into(),
            }],
            language_introduction: vec![],
            remarks: "remarks remarks".into(),
            notify_url: None,
            pond_type: Pond::Public,
            gray: GrayOptions::default(),
        };
        let v = serde_json::to_value(&req).unwrap();
        assert_eq!(v["area"], serde_json::json!([1, 3]));
        assert_eq!(v["deployment_type"], 1);
        assert!(v.get("pic_horizontal_screen_uuid").is_none());
        assert!(v.get("language_introduction").is_none());
        assert!(v.get("notify_url").is_none());
        assert!(v.get("gray_ppm").is_none());
    }

    #[test]
    fn app_detail_tolerates_nulls() {
        let d: AppDetail = serde_json::from_str(
            r#"{"package_name":"a","language":null,"area":["1","2"],"terminals":["T2"]}"#,
        )
        .unwrap();
        assert!(d.language.is_empty());
        assert_eq!(d.area.len(), 2);
    }
}
