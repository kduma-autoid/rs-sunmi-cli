//! Request signing for the Sunmi OpenAPI.

use hmac::{Hmac, Mac};
use rand::Rng;
use sha2::Sha256;

pub const HEADER_APP_ID: &str = "Sunmi-Appid";
pub const HEADER_TIMESTAMP: &str = "Sunmi-Timestamp";
pub const HEADER_NONCE: &str = "Sunmi-Nonce";
pub const HEADER_SIGN: &str = "Sunmi-Sign";

/// Compute `hex(HMAC-SHA256(app_key, body + app_id + timestamp + nonce))`.
pub fn sign(app_key: &str, app_id: &str, body: &str, timestamp: &str, nonce: &str) -> String {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(app_key.as_bytes()).expect("HMAC accepts keys of any size");
    mac.update(body.as_bytes());
    mac.update(app_id.as_bytes());
    mac.update(timestamp.as_bytes());
    mac.update(nonce.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// Authentication headers for a single request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedHeaders {
    pub app_id: String,
    pub timestamp: String,
    pub nonce: String,
    pub sign: String,
}

impl SignedHeaders {
    /// Sign `body` with an explicit timestamp and nonce (deterministic; used in tests).
    pub fn with(app_id: &str, app_key: &str, body: &str, timestamp: u64, nonce: u32) -> Self {
        let timestamp = timestamp.to_string();
        let nonce = nonce.to_string();
        let sign = sign(app_key, app_id, body, &timestamp, &nonce);
        Self {
            app_id: app_id.to_string(),
            timestamp,
            nonce,
            sign,
        }
    }

    /// Sign `body` with the current time and a random 6-digit nonce.
    pub fn now(app_id: &str, app_key: &str, body: &str) -> Self {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        let nonce = rand::thread_rng().gen_range(100_000..=999_999);
        Self::with(app_id, app_key, body, ts, nonce)
    }

    pub fn pairs(&self) -> [(&'static str, &str); 4] {
        [
            (HEADER_APP_ID, &self.app_id),
            (HEADER_TIMESTAMP, &self.timestamp),
            (HEADER_NONCE, &self.nonce),
            (HEADER_SIGN, &self.sign),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference vector produced by the official Python SDK (`client.py`):
    ///
    /// ```python
    /// hmac.new(b"test_key", ('{"package_name": "com.example.app"}' + "test_app" + "1725503361" + "953476").encode(), hashlib.sha256).hexdigest()
    /// ```
    #[test]
    fn matches_python_sdk_vector() {
        let body = r#"{"package_name": "com.example.app"}"#;
        let got = sign("test_key", "test_app", body, "1725503361", "953476");
        assert_eq!(got, PY_VECTOR);
    }

    #[test]
    fn headers_are_deterministic() {
        let h = SignedHeaders::with(
            "test_app",
            "test_key",
            r#"{"package_name": "com.example.app"}"#,
            1725503361,
            953476,
        );
        assert_eq!(h.sign, PY_VECTOR);
        assert_eq!(h.nonce, "953476");
        assert_eq!(h.timestamp, "1725503361");
    }

    #[test]
    fn random_nonce_has_six_digits() {
        for _ in 0..50 {
            let h = SignedHeaders::now("a", "b", "{}");
            assert_eq!(h.nonce.len(), 6);
            assert_eq!(h.timestamp.len(), 10);
        }
    }

    const PY_VECTOR: &str = "1e9a825fb9d1f82605f0a4585f5be625197f31b97d00f3cbf70f0e6db5713320";
}
