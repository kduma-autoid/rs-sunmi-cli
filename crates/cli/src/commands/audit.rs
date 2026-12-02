use std::time::{Duration, Instant};

use anyhow::Result;
use serde::Serialize;
use sunmi_appstore::models::{AuditEntry, AuditState, AuditType, NewestVersionRequest, Pond};
use sunmi_appstore::AppStore;

use crate::cli::{AuditCommand, AuditTypeArg};
use crate::context::Ctx;
use crate::exit::ExitError;
use crate::output;

pub async fn run(ctx: &Ctx, cmd: AuditCommand) -> Result<()> {
    let store = ctx.store()?;
    match cmd {
        AuditCommand::Status { packages, pond } => {
            let results = store
                .audit_result(&packages, ctx.pond(pond.pond, None))
                .await?;
            if ctx.json {
                return output::json(&results);
            }
            let mut rows = Vec::new();
            for r in &results {
                if r.result_list.is_empty() {
                    rows.push(vec![
                        r.package_name.clone(),
                        "-".into(),
                        "-".into(),
                        String::new(),
                    ]);
                }
                for e in &r.result_list {
                    rows.push(vec![
                        r.package_name.clone(),
                        e.kind().to_string(),
                        e.state().to_string(),
                        e.audit_result.clone(),
                    ]);
                }
            }
            output::table(&["PACKAGE", "TYPE", "STATE", "COMMENT"], &rows);
            Ok(())
        }
        AuditCommand::Wait {
            package_name,
            r#type,
            version_code,
            pond,
            wait,
        } => {
            let pond = ctx.pond(pond.pond, None);
            let outcome = wait_for(
                &store,
                &package_name,
                pond,
                r#type,
                version_code,
                wait.interval,
                wait.timeout,
            )
            .await?;
            report(ctx, &package_name, &outcome, None)
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "audit", rename_all = "lowercase")]
pub enum Outcome {
    Approved,
    Rejected { comment: String },
    Timeout,
}

impl Outcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            Outcome::Approved => "approved",
            Outcome::Rejected { .. } => "rejected",
            Outcome::Timeout => "timeout",
        }
    }
}

/// Print the outcome and turn rejection/timeout into exit codes 2/3.
///
/// With `--json`, `summary` (if any) is printed together with the outcome as one object.
pub fn report(
    ctx: &Ctx,
    package_name: &str,
    outcome: &Outcome,
    summary: Option<serde_json::Value>,
) -> Result<()> {
    if ctx.json {
        let mut v = summary.unwrap_or_else(|| serde_json::json!({ "package_name": package_name }));
        v["audit"] = serde_json::json!(outcome.as_str());
        if let Outcome::Rejected { comment } = outcome {
            v["audit_comment"] = serde_json::json!(comment);
        }
        output::json(&v)?;
    }
    match outcome {
        Outcome::Approved => {
            if !ctx.json {
                output::info(format!("{package_name}: audit approved."));
            }
            Ok(())
        }
        Outcome::Rejected { comment } => {
            Err(ExitError::new(2, format!("{package_name}: audit rejected: {comment}")).into())
        }
        Outcome::Timeout => Err(ExitError::new(
            3,
            format!("{package_name}: timed out waiting for the audit result"),
        )
        .into()),
    }
}

fn matches(kind: AuditTypeArg, e: &AuditEntry) -> bool {
    match kind {
        AuditTypeArg::Any => true,
        AuditTypeArg::NewApp => e.kind() == AuditType::NewApp,
        AuditTypeArg::Upgrade => e.kind() == AuditType::Upgrade,
        AuditTypeArg::Detail => e.kind() == AuditType::Detail,
    }
}

/// Poll `getAuditResult` until the watched audit is decided.
///
/// A rejection is only trusted after a pending state was observed (or after it has been
/// seen three times in a row) so a stale result of a previous submission is not reported.
/// With `version_code`, approval also requires that version to be visible as current.
pub async fn wait_for(
    store: &AppStore,
    package_name: &str,
    pond: Pond,
    kind: AuditTypeArg,
    version_code: Option<i64>,
    interval: Duration,
    timeout: Duration,
) -> Result<Outcome> {
    let deadline = Instant::now() + timeout;
    let interval = interval.max(Duration::from_secs(1));
    let mut seen_pending = false;
    let mut rejected_streak = 0;
    let mut last_state = String::new();
    loop {
        let results = store
            .audit_result(&[package_name.to_string()], pond)
            .await?;
        let entries: Vec<&AuditEntry> = results
            .iter()
            .filter(|r| r.package_name == package_name || results.len() == 1)
            .flat_map(|r| r.result_list.iter())
            .filter(|e| matches(kind, e))
            .collect();

        let state = if entries.is_empty() {
            "no audit record yet".to_string()
        } else if let Some(rej) = entries.iter().find(|e| e.state() == AuditState::Rejected) {
            rejected_streak += 1;
            if seen_pending || rejected_streak >= 3 {
                return Ok(Outcome::Rejected {
                    comment: rej.audit_result.clone(),
                });
            }
            "rejected (confirming)".into()
        } else if entries.iter().any(|e| e.state() == AuditState::Pending) {
            seen_pending = true;
            rejected_streak = 0;
            "pending".into()
        } else if entries.iter().all(|e| e.state() == AuditState::Approved) {
            rejected_streak = 0;
            match version_code {
                None => return Ok(Outcome::Approved),
                Some(vc) => {
                    let info = store
                        .newest_version(&NewestVersionRequest {
                            package_name: package_name.to_string(),
                            pond_type: pond,
                            get_extend_version_info: false,
                            page_num: 1,
                            page_size: 1,
                        })
                        .await?;
                    if info.latest_version_code().is_some_and(|c| c >= vc) {
                        return Ok(Outcome::Approved);
                    }
                    format!("approved, waiting for version {vc} to go live")
                }
            }
        } else {
            "unknown".into()
        };

        if state != last_state {
            output::info(format!("{package_name}: {state}"));
            last_state = state;
        }
        let now = Instant::now();
        if now >= deadline {
            return Ok(Outcome::Timeout);
        }
        tokio::time::sleep(interval.min(deadline - now)).await;
    }
}
