use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use futures_util::TryStreamExt;
use reqwest::multipart::{Form, Part};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::signing::SignedHeaders;

pub const DEFAULT_BASE_URL: &str = "https://openapi.sunmi.com";
const SUCCESS_CODE: i64 = 1;

/// Callback invoked while a file is uploaded: `(bytes_sent, total_bytes)`.
pub type UploadProgress = Arc<dyn Fn(u64, u64) + Send + Sync>;

/// Sunmi OpenAPI credentials. `Debug` never prints the key.
#[derive(Clone)]
pub struct Credentials {
    pub app_id: String,
    pub app_key: String,
}

impl Credentials {
    pub fn new(app_id: impl Into<String>, app_key: impl Into<String>) -> Self {
        Self {
            app_id: app_id.into(),
            app_key: app_key.into(),
        }
    }
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("app_id", &self.app_id)
            .field("app_key", &"***")
            .finish()
    }
}

/// Common response envelope.
#[derive(Debug, Deserialize)]
struct Envelope {
    code: i64,
    #[serde(default)]
    msg: String,
    #[serde(default)]
    data: serde_json::Value,
}

pub struct ClientBuilder {
    credentials: Credentials,
    base_url: String,
    timeout: Duration,
    upload_timeout: Duration,
    user_agent: String,
}

impl ClientBuilder {
    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = url.into().trim_end_matches('/').to_string();
        self
    }
    pub fn timeout(mut self, t: Duration) -> Self {
        self.timeout = t;
        self
    }
    pub fn upload_timeout(mut self, t: Duration) -> Self {
        self.upload_timeout = t;
        self
    }
    pub fn user_agent(mut self, ua: impl Into<String>) -> Self {
        self.user_agent = ua.into();
        self
    }
    pub fn build(self) -> Result<Client> {
        let http = reqwest::Client::builder()
            .user_agent(self.user_agent)
            .connect_timeout(Duration::from_secs(30))
            .build()?;
        Ok(Client {
            http,
            credentials: self.credentials,
            base_url: self.base_url,
            timeout: self.timeout,
            upload_timeout: self.upload_timeout,
        })
    }
}

/// Signed Sunmi OpenAPI client.
#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    credentials: Credentials,
    base_url: String,
    timeout: Duration,
    upload_timeout: Duration,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("credentials", &self.credentials)
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

impl Client {
    pub fn builder(credentials: Credentials) -> ClientBuilder {
        ClientBuilder {
            credentials,
            base_url: DEFAULT_BASE_URL.to_string(),
            timeout: Duration::from_secs(60),
            upload_timeout: Duration::from_secs(30 * 60),
            user_agent: concat!("rs-sunmi-cli/", env!("CARGO_PKG_VERSION")).to_string(),
        }
    }

    pub fn new(credentials: Credentials) -> Result<Self> {
        Self::builder(credentials).build()
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Send a signed JSON `POST` and decode `data` of a successful envelope into `T`.
    pub async fn post<B, T>(&self, path: &str, body: &B) -> Result<T>
    where
        B: Serialize + ?Sized,
        T: DeserializeOwned,
    {
        let data = self.post_value(path, body).await?;
        decode_data(path, data)
    }

    /// Send a signed JSON `POST` and return `data` of a successful envelope as raw JSON.
    pub async fn post_value<B>(&self, path: &str, body: &B) -> Result<serde_json::Value>
    where
        B: Serialize + ?Sized,
    {
        // Serialize once: the signature must cover exactly the bytes that are sent.
        let json = serde_json::to_string(body).map_err(Error::Encode)?;
        let headers =
            SignedHeaders::now(&self.credentials.app_id, &self.credentials.app_key, &json);
        tracing::debug!(%path, body = %json, "POST");

        let mut req = self
            .http
            .post(self.url(path))
            .timeout(self.timeout)
            .header(reqwest::header::CONTENT_TYPE, "application/json");
        for (k, v) in headers.pairs() {
            req = req.header(k, v);
        }
        let resp = req.body(json).send().await?;
        self.handle(path, resp).await
    }

    /// Upload a file as `multipart/form-data` with fields `check`, `params` and `file`.
    ///
    /// The signature covers the JSON string of `params`.
    pub async fn upload<P, T>(
        &self,
        path: &str,
        file: &Path,
        params: &P,
        progress: Option<UploadProgress>,
    ) -> Result<T>
    where
        P: Serialize + ?Sized,
        T: DeserializeOwned,
    {
        let params_json = serde_json::to_string(params).map_err(Error::Encode)?;
        let headers = SignedHeaders::now(
            &self.credentials.app_id,
            &self.credentials.app_key,
            &params_json,
        );
        tracing::debug!(%path, params = %params_json, file = %file.display(), "UPLOAD");

        let io_err = |source| Error::Io {
            path: file.display().to_string(),
            source,
        };
        let f = tokio::fs::File::open(file).await.map_err(io_err)?;
        let total = f.metadata().await.map_err(io_err)?.len();
        let file_name = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".to_string());

        let mut sent = 0u64;
        let stream =
            tokio_util::io::ReaderStream::with_capacity(f, 256 * 1024).inspect_ok(move |chunk| {
                sent += chunk.len() as u64;
                if let Some(cb) = &progress {
                    cb(sent, total);
                }
            });
        let part = Part::stream_with_length(reqwest::Body::wrap_stream(stream), total)
            .file_name(file_name)
            .mime_str("application/octet-stream")?;
        let form = Form::new()
            .text("check", "no")
            .text("params", params_json)
            .part("file", part);

        let mut req = self.http.post(self.url(path)).timeout(self.upload_timeout);
        for (k, v) in headers.pairs() {
            req = req.header(k, v);
        }
        let resp = req.multipart(form).send().await?;
        let data = self.handle(path, resp).await?;
        decode_data(path, data)
    }

    fn url(&self, path: &str) -> String {
        format!("{}/{}", self.base_url, path.trim_start_matches('/'))
    }

    async fn handle(&self, path: &str, resp: reqwest::Response) -> Result<serde_json::Value> {
        let status = resp.status();
        let text = resp.text().await?;
        tracing::debug!(%path, status = status.as_u16(), body = %text, "response");
        if !status.is_success() {
            return Err(Error::Status {
                status: status.as_u16(),
                path: path.to_string(),
                body: truncate(&text, 2000),
            });
        }
        let env: Envelope = serde_json::from_str(&text).map_err(|source| Error::Decode {
            path: path.to_string(),
            body: truncate(&text, 2000),
            source,
        })?;
        if env.code != SUCCESS_CODE {
            return Err(Error::Api {
                code: env.code,
                msg: env.msg,
                path: path.to_string(),
                data: env.data,
            });
        }
        Ok(env.data)
    }
}

fn decode_data<T: DeserializeOwned>(path: &str, data: serde_json::Value) -> Result<T> {
    let body = data.to_string();
    serde_json::from_value(data).map_err(|source| Error::Decode {
        path: path.to_string(),
        body: truncate(&body, 2000),
        source,
    })
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &s[..end])
}
