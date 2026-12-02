use serde_json::{json, Value};
use sunmi_appstore::{models::*, AppStore, Client, Credentials};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn store(server: &MockServer) -> AppStore {
    AppStore::new(
        Client::builder(Credentials::new("id", "key"))
            .base_url(server.uri())
            .build()
            .unwrap(),
    )
}

async fn ok(server: &MockServer, p: &str, data: Value) {
    Mock::given(method("POST"))
        .and(path(p))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"code":1,"msg":"","data":data})),
        )
        .mount(server)
        .await;
}

async fn last_body(server: &MockServer) -> Value {
    let reqs = server.received_requests().await.unwrap();
    serde_json::from_slice(&reqs.last().unwrap().body).unwrap()
}

#[tokio::test]
async fn dictionaries() {
    let s = MockServer::start().await;
    ok(
        &s,
        "/v2/appstore/appstore/app/getClassifyList",
        json!([{"cf_id":"1","cf_name":"Tools"}]),
    )
    .await;
    ok(
        &s,
        "/v2/appstore/appstore/app/getTerminalList",
        json!([{"mm_id":"x","name":"T2","screen_type":1,"support_landscape_portrait":0}]),
    )
    .await;
    ok(
        &s,
        "/v2/appstore/appstore/app/getLanguageList",
        json!([{"lan_id":"L","code":"en_US","zn":"","en":"English"}]),
    )
    .await;
    let st = store(&s).await;
    assert_eq!(st.categories(true).await.unwrap()[0].cf_name, "Tools");
    assert_eq!(last_body(&s).await, json!({"lan_type":2}));
    assert_eq!(st.terminals().await.unwrap()[0].name, "T2");
    assert_eq!(st.languages().await.unwrap()[0].code, "en_US");
}

#[tokio::test]
async fn upgrade_and_audit() {
    let s = MockServer::start().await;
    ok(&s, "/v2/appstore/appstore/app/upgradeAppVersion", json!("")).await;
    ok(&s, "/v2/appstore/appstore/app/getAuditResult", json!([{"package_name":"a","ResultList":[{"audit_state":2,"audit_type":2,"audit_result":"bad icon"}],"pond_type":0}])).await;
    let st = store(&s).await;
    st.upgrade_version(&UpgradeAppVersionRequest {
        package_name: "a".into(),
        remarks: "0123456789".into(),
        update_content: "fix".into(),
        update_flag: Deployment::Gray,
        apk_uuid: "u".into(),
        notify_url: None,
        pond_type: Pond::Private,
        gray: GrayOptions {
            gray_msn_list: Some(vec!["M1".into()]),
            ..Default::default()
        },
    })
    .await
    .unwrap();
    assert_eq!(
        last_body(&s).await,
        json!({"package_name":"a","remarks":"0123456789","update_content":"fix","update_flag":2,"apk_uuid":"u","pond_type":1,"gray_msn_list":["M1"]})
    );
    let r = st.audit_result(&["a".into()], Pond::Public).await.unwrap();
    assert_eq!(r[0].result_list[0].state(), AuditState::Rejected);
}

#[tokio::test]
async fn audit_is_batched_by_100() {
    let s = MockServer::start().await;
    ok(&s, "/v2/appstore/appstore/app/getAuditResult", json!([])).await;
    let names: Vec<String> = (0..250).map(|i| format!("p{i}")).collect();
    store(&s)
        .await
        .audit_result(&names, Pond::Public)
        .await
        .unwrap();
    let reqs = s.received_requests().await.unwrap();
    assert_eq!(reqs.len(), 3);
    let sizes: Vec<usize> = reqs
        .iter()
        .map(|r| {
            serde_json::from_slice::<Value>(&r.body).unwrap()["package_name_list"]
                .as_array()
                .unwrap()
                .len()
        })
        .collect();
    assert_eq!(sizes, vec![100, 100, 50]);
}

#[tokio::test]
async fn app_exists_maps_api_error_to_false() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"code":14000,"msg":"app not found","data":null})),
        )
        .mount(&s)
        .await;
    assert!(!store(&s).await.app_exists("x", Pond::Public).await.unwrap());
}

#[tokio::test]
async fn upload_image_uses_kind_key() {
    let s = MockServer::start().await;
    ok(
        &s,
        "/v2/midplat/filecore/file/uploadImage",
        json!({"uuid":"img-1"}),
    )
    .await;
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("icon.png");
    std::fs::write(&f, b"PNG").unwrap();
    let r = store(&s)
        .await
        .upload_image(&f, ImageKind::Icon, None)
        .await
        .unwrap();
    assert_eq!(r.uuid, "img-1");
    let body = String::from_utf8_lossy(&s.received_requests().await.unwrap()[0].body).to_string();
    assert!(body.contains(r#""file_type_key":"appstore_icon""#));
}

#[tokio::test]
async fn app_presence_handles_null_data_and_system_errors() {
    let s = MockServer::start().await;
    ok(&s, "/v2/appstore/appstore/app/getAppDetail", json!(null)).await;
    assert_eq!(
        store(&s)
            .await
            .app_presence("x", Pond::Public)
            .await
            .unwrap(),
        sunmi_appstore::AppPresence::Missing { reason: None }
    );

    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"code":19105500,"msg":"System error","data":null})),
        )
        .mount(&s)
        .await;
    assert!(store(&s)
        .await
        .app_presence("x", Pond::Public)
        .await
        .is_err());

    let s = MockServer::start().await;
    ok(
        &s,
        "/v2/appstore/appstore/app/getAppDetail",
        json!({"package_name":"x"}),
    )
    .await;
    assert!(store(&s).await.app_exists("x", Pond::Public).await.unwrap());
}
