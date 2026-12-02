use serde::{Deserialize, Serialize};

use super::Pond;

/// `getAuditResult` request (at most 100 package names, same pool).
#[derive(Debug, Clone, Serialize)]
pub struct AuditResultRequest {
    pub package_name_list: Vec<String>,
    pub pond_type: Pond,
}

/// Audit result of one package.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AuditResult {
    #[serde(default)]
    pub package_name: String,
    #[serde(
        rename = "ResultList",
        default,
        deserialize_with = "super::null_default"
    )]
    pub result_list: Vec<AuditEntry>,
    #[serde(default)]
    pub pond_type: i64,
}

/// One audit record.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AuditEntry {
    /// 0: pending, 1: approved, 2: rejected.
    #[serde(default)]
    pub audit_state: i64,
    /// 1: new app, 2: version upgrade, 3: detail update.
    #[serde(default)]
    pub audit_type: i64,
    /// Reviewer comment (may be empty).
    #[serde(default)]
    pub audit_result: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditState {
    Pending,
    Approved,
    Rejected,
    Unknown(i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditType {
    NewApp,
    Upgrade,
    Detail,
    Unknown(i64),
}

impl AuditEntry {
    pub fn state(&self) -> AuditState {
        match self.audit_state {
            0 => AuditState::Pending,
            1 => AuditState::Approved,
            2 => AuditState::Rejected,
            n => AuditState::Unknown(n),
        }
    }

    pub fn kind(&self) -> AuditType {
        match self.audit_type {
            1 => AuditType::NewApp,
            2 => AuditType::Upgrade,
            3 => AuditType::Detail,
            n => AuditType::Unknown(n),
        }
    }
}

impl std::fmt::Display for AuditState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuditState::Pending => f.write_str("pending"),
            AuditState::Approved => f.write_str("approved"),
            AuditState::Rejected => f.write_str("rejected"),
            AuditState::Unknown(n) => write!(f, "unknown({n})"),
        }
    }
}

impl std::fmt::Display for AuditType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuditType::NewApp => f.write_str("new-app"),
            AuditType::Upgrade => f.write_str("upgrade"),
            AuditType::Detail => f.write_str("detail"),
            AuditType::Unknown(n) => write!(f, "unknown({n})"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_documented_example() {
        let v: Vec<AuditResult> = serde_json::from_str(
            r#"[{"package_name":"com.example.app","ResultList":[{"audit_state":1,"audit_type":1,"audit_result":""},{"audit_state":0,"audit_type":2,"audit_result":""}],"pond_type":0}]"#,
        )
        .unwrap();
        assert_eq!(v[0].result_list[0].state(), AuditState::Approved);
        assert_eq!(v[0].result_list[1].kind(), AuditType::Upgrade);
    }
}
