//! Low-level, signed HTTP client for the Sunmi OpenAPI.
//!
//! Every Sunmi OpenAPI call is an HTTP `POST` authenticated with four headers
//! (`Sunmi-Appid`, `Sunmi-Timestamp`, `Sunmi-Nonce`, `Sunmi-Sign`). The signature is
//! `hex(HMAC-SHA256(app_key, body + app_id + timestamp + nonce))`, where `body` is the
//! exact JSON string sent (for multipart uploads: the `params` field).
//!
//! Responses use a common envelope `{"code": 1, "msg": "...", "data": ...}` where
//! `code == 1` means success.

mod client;
mod error;
pub mod signing;

pub use client::{Client, ClientBuilder, Credentials, UploadProgress, DEFAULT_BASE_URL};
pub use error::{Error, Result};

/// Compute the hex-encoded MD5 digest of a file, streaming it in chunks.
pub fn file_md5(path: impl AsRef<std::path::Path>) -> std::io::Result<String> {
    use md5::{Digest, Md5};
    use std::io::Read;

    let mut file = std::fs::File::open(path)?;
    let mut hasher = Md5::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_of_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.txt");
        std::fs::write(&p, b"hello").unwrap();
        assert_eq!(file_md5(&p).unwrap(), "5d41402abc4b2a76b9719d911017c592");
    }
}
