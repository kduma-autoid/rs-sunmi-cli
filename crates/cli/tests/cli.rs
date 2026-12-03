//! End-to-end tests of the `sunmi` binary against a mocked Sunmi API.

use std::path::Path;

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::{json, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const P: &str = "/v2/appstore/appstore/app/";

fn ok(data: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"code": 1, "msg": "", "data": data}))
}

async fn mock(server: &MockServer, p: &str, resp: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path(p))
        .respond_with(resp)
        .mount(server)
        .await;
}

fn write_project(dir: &Path) {
    std::fs::create_dir_all(dir.join("store")).unwrap();
    for f in ["icon.png", "v1.png"] {
        std::fs::write(dir.join("store").join(f), b"PNG").unwrap();
    }
    std::fs::write(dir.join("app.apk"), b"APK").unwrap();
    std::fs::write(
        dir.join("sunmi.toml"),
        r#"
package_name = "com.example.app"
category = "Tools"
terminals = ["t2"]
area = ["mainland", 3]
[listing]
name = "Example"
introduction = "A long enough introduction."
icon = "store/icon.png"
screenshots_vertical = ["store/v1.png"]
[listing.translations.en_US]
name = "Example"
[release]
apk = "app.apk"
remarks = "Build for the reviewer"
update_content = "Bug fixes"
"#,
    )
    .unwrap();
}

async fn sunmi(server: &MockServer, dir: &Path, args: &[&str]) -> assert_cmd::assert::Assert {
    let uri = server.uri();
    let dir = dir.to_path_buf();
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    tokio::task::spawn_blocking(move || {
        Command::cargo_bin("sunmi")
            .unwrap()
            .current_dir(&dir)
            .env_remove("SUNMI_PROFILE")
            .env_remove("SUNMI_POND")
            .env_remove("SUNMI_MANIFEST")
            .env_remove("SUNMI_NO_CACHE")
            .env("SUNMI_CACHE_DIR", dir.join(".cache"))
            .env("SUNMI_APP_ID", "id")
            .env("SUNMI_APP_KEY", "key")
            .env("SUNMI_BASE_URL", uri)
            .env("SUNMI_CONFIG", dir.join("no-config.toml"))
            .args(&args)
            .assert()
    })
    .await
    .unwrap()
}

fn requests_to(reqs: &[wiremock::Request], p: &str) -> usize {
    reqs.iter().filter(|r| r.url.path() == p).count()
}

async fn bodies(server: &MockServer, p: &str) -> Vec<Value> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path() == p)
        .map(|r| serde_json::from_slice(&r.body).unwrap_or(Value::Null))
        .collect()
}

async fn dictionaries(server: &MockServer) {
    mock(
        server,
        &format!("{P}getClassifyList"),
        ok(json!([{"cf_id": "cf-1", "cf_name": "Tools"}])),
    )
    .await;
    mock(server, &format!("{P}getTerminalList"), ok(json!([{"mm_id": "m", "name": "T2", "screen_type": 1, "support_landscape_portrait": 0}]))).await;
    mock(
        server,
        &format!("{P}getLanguageList"),
        ok(json!([{"lan_id": "LAN-EN", "code": "en_US", "zn": "", "en": "English"}])),
    )
    .await;
}

#[tokio::test]
async fn publish_creates_missing_app() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    write_project(dir.path());
    dictionaries(&server).await;
    mock(
        &server,
        &format!("{P}getAppDetail"),
        ResponseTemplate::new(200)
            .set_body_json(json!({"code": 14000, "msg": "not found", "data": null})),
    )
    .await;
    mock(
        &server,
        "/v2/midplat/filecore/file/uploadImage",
        ok(json!({"uuid": "img"})),
    )
    .await;
    mock(&server, "/v2/midplat/filecore/file/uploadApk", ok(json!({"uuid": "apk-1", "package_name": "com.example.app", "version_code": 5, "version_name": "1.0"}))).await;
    mock(&server, &format!("{P}createApp"), ok(json!(""))).await;

    sunmi(&server, dir.path(), &["--json", "appstore", "publish"])
        .await
        .success()
        .stdout(predicate::str::contains("\"action\": \"create\""));

    let create = &bodies(&server, &format!("{P}createApp")).await[0];
    assert_eq!(create["cf_id"], "cf-1");
    assert_eq!(create["terminals"], json!(["T2"]));
    assert_eq!(create["area"], json!([1, 3]));
    assert_eq!(create["apk_uuid"], "apk-1");
    assert_eq!(create["icon_url_uuid"], "img");
    assert_eq!(
        create["language"],
        json!([{"lan_id": "LAN-EN", "name": "Example"}])
    );
    assert_eq!(create["deployment_type"], 1);
    assert_eq!(create["pond_type"], 0);
}

#[tokio::test]
async fn publish_upgrades_existing_app() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    write_project(dir.path());
    mock(
        &server,
        &format!("{P}getAppDetail"),
        ok(json!({"package_name": "com.example.app"})),
    )
    .await;
    mock(
        &server,
        &format!("{P}getAppNewestVersionInfo"),
        ok(json!({"package_name": "com.example.app", "version_info": [{"version_code": 4}]})),
    )
    .await;
    mock(&server, "/v2/midplat/filecore/file/uploadApk", ok(json!({"uuid": "apk-2", "package_name": "com.example.app", "version_code": 5, "version_name": "1.1"}))).await;
    mock(&server, &format!("{P}upgradeAppVersion"), ok(json!(""))).await;

    sunmi(
        &server,
        dir.path(),
        &[
            "--json",
            "appstore",
            "publish",
            "--pond",
            "private",
            "--remarks",
            "Please review this build",
        ],
    )
    .await
    .success()
    .stdout(predicate::str::contains("\"action\": \"upgrade\""))
    .stdout(predicate::str::contains("\"version_code\": 5"))
    .stdout(predicate::str::contains("\"previous_version_code\": 4"));

    let up = &bodies(&server, &format!("{P}upgradeAppVersion")).await[0];
    assert_eq!(
        *up,
        json!({"package_name": "com.example.app", "remarks": "Please review this build", "update_content": "Bug fixes", "update_flag": 1, "apk_uuid": "apk-2", "pond_type": 1})
    );
    // Publishing never polls the audit result.
    assert!(bodies(&server, &format!("{P}getAuditResult"))
        .await
        .is_empty());
}

#[tokio::test]
async fn audit_wait_reports_rejection_with_exit_code_2() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    mock(&server, &format!("{P}getAuditResult"), ok(json!([{"package_name": "a.b", "ResultList": [{"audit_state": 2, "audit_type": 2, "audit_result": "icon blurry"}]}]))).await;
    // Rejection is confirmed after three observations.
    sunmi(
        &server,
        dir.path(),
        &[
            "--json",
            "appstore",
            "audit",
            "wait",
            "a.b",
            "--interval",
            "1s",
        ],
    )
    .await
    .code(2)
    .stderr(predicate::str::contains("icon blurry"))
    .stdout(predicate::str::contains("\"audit\": \"rejected\""));
}

#[tokio::test]
async fn publish_refuses_lower_version_code() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    write_project(dir.path());
    mock(
        &server,
        &format!("{P}getAppDetail"),
        ok(json!({"package_name": "com.example.app"})),
    )
    .await;
    mock(
        &server,
        &format!("{P}getAppNewestVersionInfo"),
        ok(json!({"version_info": [{"version_code": 9}]})),
    )
    .await;
    mock(
        &server,
        "/v2/midplat/filecore/file/uploadApk",
        ok(json!({"uuid": "apk", "package_name": "com.example.app", "version_code": 5})),
    )
    .await;

    sunmi(&server, dir.path(), &["appstore", "publish"])
        .await
        .failure()
        .stderr(predicate::str::contains("must be higher"));
    assert!(bodies(&server, &format!("{P}upgradeAppVersion"))
        .await
        .is_empty());
}

#[tokio::test]
async fn audit_wait_approved_requires_version_live() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    mock(&server, &format!("{P}getAuditResult"), ok(json!([{"package_name": "a.b", "ResultList": [{"audit_state": 1, "audit_type": 2, "audit_result": ""}]}]))).await;
    mock(
        &server,
        &format!("{P}getAppNewestVersionInfo"),
        ok(json!({"version_info": [{"version_code": 7}]})),
    )
    .await;

    sunmi(
        &server,
        dir.path(),
        &[
            "appstore",
            "audit",
            "wait",
            "a.b",
            "--version-code",
            "7",
            "--interval",
            "1s",
        ],
    )
    .await
    .success();
    sunmi(
        &server,
        dir.path(),
        &[
            "appstore",
            "audit",
            "wait",
            "a.b",
            "--version-code",
            "8",
            "--interval",
            "1s",
            "--timeout",
            "2s",
        ],
    )
    .await
    .code(3);
}

#[tokio::test]
async fn dry_run_uploads_nothing() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    write_project(dir.path());
    mock(
        &server,
        &format!("{P}getAppDetail"),
        ok(json!({"package_name": "com.example.app"})),
    )
    .await;
    mock(
        &server,
        &format!("{P}getAppNewestVersionInfo"),
        ok(json!({"version_info": [{"version_code": 4}]})),
    )
    .await;

    sunmi(&server, dir.path(), &["appstore", "publish", "--dry-run"])
        .await
        .success()
        .stdout(predicate::str::contains("<upload:"));
    let paths: Vec<String> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| r.url.path().to_string())
        .collect();
    assert!(
        paths
            .iter()
            .all(|p| !p.contains("upload") && !p.contains("upgradeAppVersion")),
        "{paths:?}"
    );
}

#[tokio::test]
async fn validate_reports_all_problems() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("sunmi.toml"), "package_name = \"nodots\"\n[listing]\nintroduction = \"short\"\n[release]\nremarks = \"tiny\"\n").unwrap();
    sunmi(&server, dir.path(), &["appstore", "validate"])
        .await
        .failure()
        .stderr(predicate::str::contains("package_name"))
        .stderr(predicate::str::contains("listing.introduction must be"))
        .stderr(predicate::str::contains(
            "remarks (--remarks / release.remarks) must be",
        ))
        .stderr(predicate::str::contains("listing.icon is required"));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn missing_remarks_are_required() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("sunmi.toml"),
        "package_name = \"com.example.app\"\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("app.apk"), b"apk").unwrap();
    sunmi(
        &server,
        dir.path(),
        &[
            "appstore",
            "version",
            "upgrade",
            "--apk",
            "app.apk",
            "--update-content",
            "Bug fixes",
        ],
    )
    .await
    .failure()
    .stderr(predicate::str::contains(
        "remarks (--remarks / release.remarks) is required",
    ));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn missing_credentials_are_explained() {
    let dir = tempfile::tempdir().unwrap();
    let dir2 = dir.path().to_path_buf();
    tokio::task::spawn_blocking(move || {
        Command::cargo_bin("sunmi")
            .unwrap()
            .env_remove("SUNMI_APP_ID")
            .env_remove("SUNMI_APP_KEY")
            .env_remove("SUNMI_PROFILE")
            .env("XDG_CONFIG_HOME", dir2.join("xdg"))
            .env("SUNMI_CONFIG", dir2.join("none.toml"))
            .args(["appstore", "dict", "terminals"])
            .assert()
            .failure()
            .stderr(predicate::str::contains("SUNMI_APP_ID"));
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn dictionaries_are_cached() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    mock(
        &server,
        &format!("{P}getTerminalList"),
        ok(json!([{"name": "T2"}])),
    )
    .await;
    let terminal_calls = || async {
        requests_to(
            &server.received_requests().await.unwrap(),
            &format!("{P}getTerminalList"),
        )
    };

    for _ in 0..2 {
        sunmi(&server, dir.path(), &["appstore", "dict", "terminals"])
            .await
            .success()
            .stdout(predicate::str::contains("T2"));
    }
    assert_eq!(terminal_calls().await, 1);

    sunmi(
        &server,
        dir.path(),
        &["--no-cache", "appstore", "dict", "terminals"],
    )
    .await
    .success();
    assert_eq!(terminal_calls().await, 2);

    let cache = dir.path().join(".cache");
    sunmi(&server, dir.path(), &["cache", "path"])
        .await
        .success()
        .stdout(predicate::str::contains(cache.to_string_lossy().as_ref()));
    sunmi(&server, dir.path(), &["cache", "clear"])
        .await
        .success();
    assert!(!cache.exists());
    sunmi(&server, dir.path(), &["appstore", "dict", "terminals"])
        .await
        .success();
    assert_eq!(terminal_calls().await, 3);
}

#[tokio::test]
async fn unknown_name_in_cached_list_refetches() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    write_project(dir.path());
    let toml = dir.path().join("sunmi.toml");
    let text = std::fs::read_to_string(&toml).unwrap().replace(
        "[listing.translations.en_US]\nname = \"Example\"\n",
        "[listing.translations.en_US]\nname = \"Example\"\nintroduction = \"A long enough introduction.\"\n",
    );
    std::fs::write(&toml, text).unwrap();
    mock(
        &server,
        &format!("{P}getTerminalList"),
        ok(json!([{"name": "T2"}])),
    )
    .await;
    mock(
        &server,
        &format!("{P}getLanguageList"),
        ok(json!([{"lan_id": "L1", "code": "en_US"}])),
    )
    .await;

    // A fresh cache entry from before the T2 model existed.
    let endpoint = server.uri().replace("://", "_").replace(':', "_");
    let cached = dir.path().join(".cache").join(endpoint).join("id");
    std::fs::create_dir_all(&cached).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    std::fs::write(
        cached.join("terminals.json"),
        json!({"fetched_at": now, "data": [{"name": "V2s"}]}).to_string(),
    )
    .unwrap();
    std::fs::write(
        cached.join("languages.json"),
        json!({"fetched_at": now, "data": [{"lan_id": "L1", "code": "en_US"}]}).to_string(),
    )
    .unwrap();

    sunmi(
        &server,
        dir.path(),
        &["appstore", "sync-listing", "--dry-run"],
    )
    .await
    .success()
    .stdout(predicate::str::contains("\"T2\""));
    let reqs = server.received_requests().await.unwrap();
    // Languages came from the seeded cache, so the one terminal request is the retry.
    assert_eq!(requests_to(&reqs, &format!("{P}getLanguageList")), 0);
    assert_eq!(requests_to(&reqs, &format!("{P}getTerminalList")), 1);
    let refreshed = std::fs::read_to_string(cached.join("terminals.json")).unwrap();
    assert!(refreshed.contains("T2"), "{refreshed}");
}
