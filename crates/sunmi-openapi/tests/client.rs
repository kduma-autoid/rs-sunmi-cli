use serde_json::json;
use sunmi_openapi::{signing, Client, Credentials, Error};
use wiremock::matchers::{header_exists, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

fn client(server: &MockServer) -> Client {
    Client::builder(Credentials::new("app-id", "app-key"))
        .base_url(server.uri())
        .build()
        .unwrap()
}

/// Recompute the signature the way the Sunmi server does and compare.
fn assert_signed(req: &Request, signed_body: &str) {
    let h = |k: &str| req.headers.get(k).unwrap().to_str().unwrap().to_string();
    assert_eq!(h("Sunmi-Appid"), "app-id");
    let expected = signing::sign(
        "app-key",
        "app-id",
        signed_body,
        &h("Sunmi-Timestamp"),
        &h("Sunmi-Nonce"),
    );
    assert_eq!(h("Sunmi-Sign"), expected);
}

#[tokio::test]
async fn post_signs_exact_body_and_unwraps_data() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v2/x"))
        .and(header_exists("Sunmi-Sign"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"code":1,"msg":"","data":{"a":5}})),
        )
        .mount(&server)
        .await;

    let v: serde_json::Value = client(&server)
        .post("/v2/x", &json!({"k":"v"}))
        .await
        .unwrap();
    assert_eq!(v, json!({"a":5}));

    let req = &server.received_requests().await.unwrap()[0];
    let body = String::from_utf8(req.body.clone()).unwrap();
    assert_eq!(body, r#"{"k":"v"}"#);
    assert_signed(req, &body);
}

#[tokio::test]
async fn business_error_is_reported() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(
                json!({"code":13002,"msg":"The application package exists","data":""}),
            ),
        )
        .mount(&server)
        .await;
    let err = client(&server)
        .post_value("/v2/y", &json!({}))
        .await
        .unwrap_err();
    assert_eq!(err.api_code(), Some(13002));
    assert!(err.to_string().contains("already exists"));
}

#[tokio::test]
async fn http_error_is_reported() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(502).set_body_string("bad gateway"))
        .mount(&server)
        .await;
    let err = client(&server)
        .post_value("/v2/y", &json!({}))
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Status { status: 502, .. }));
}

#[tokio::test]
async fn upload_sends_multipart_and_signs_params() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v2/midplat/filecore/file/uploadApk"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"code":1,"msg":"","data":{"uuid":"u-1"}})),
        )
        .mount(&server)
        .await;

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("app.apk");
    std::fs::write(&file, b"APKDATA").unwrap();
    let params = json!({"md5": "abc", "file_type_key": "appstore_apk"});

    let calls = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let c2 = calls.clone();
    let v: serde_json::Value = client(&server)
        .upload(
            "/v2/midplat/filecore/file/uploadApk",
            &file,
            &params,
            Some(std::sync::Arc::new(move |sent, total| {
                assert_eq!(total, 7);
                c2.store(sent, std::sync::atomic::Ordering::SeqCst);
            })),
        )
        .await
        .unwrap();
    assert_eq!(v["uuid"], "u-1");
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 7);

    let req = &server.received_requests().await.unwrap()[0];
    let ct = req.headers.get("content-type").unwrap().to_str().unwrap();
    assert!(ct.starts_with("multipart/form-data"));
    let body = String::from_utf8_lossy(&req.body);
    let params_json = serde_json::to_string(&params).unwrap();
    assert!(body.contains("name=\"check\"\r\n\r\nno"));
    assert!(body.contains(&format!("name=\"params\"\r\n\r\n{params_json}")));
    assert!(body.contains("filename=\"app.apk\""));
    assert!(body.contains("APKDATA"));
    assert_signed(req, &params_json);
}
