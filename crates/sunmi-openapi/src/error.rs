pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Errors returned by the Sunmi OpenAPI client.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The transport failed (DNS, TLS, timeout, connection reset, …).
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),

    /// The server answered with a non-2xx HTTP status.
    #[error("HTTP {status} from {path}: {body}")]
    Status {
        status: u16,
        path: String,
        body: String,
    },

    /// The server answered with a business error (`code != 1`).
    #[error("Sunmi API error {code}{hint} at {path}: {msg}", hint = api_hint(.code))]
    Api {
        code: i64,
        msg: String,
        path: String,
        data: serde_json::Value,
    },

    /// The response could not be decoded.
    #[error("failed to decode response from {path}: {source}; body: {body}")]
    Decode {
        path: String,
        body: String,
        #[source]
        source: serde_json::Error,
    },

    #[error("failed to encode request: {0}")]
    Encode(#[source] serde_json::Error),

    #[error("I/O error on {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

impl Error {
    /// Business error code, if this is an API error.
    pub fn api_code(&self) -> Option<i64> {
        match self {
            Error::Api { code, .. } => Some(*code),
            _ => None,
        }
    }
}

fn api_hint(code: &i64) -> &'static str {
    match *code {
        13002 => " (app package already exists)",
        13009 => " (landscape screenshot validation failed)",
        13010 => " (portrait screenshot validation failed)",
        13011 => " (icon validation failed)",
        13012 => " (invalid app category)",
        13013 => " (invalid compatible terminal)",
        14000 => " (invalid parameters)",
        15000 | 19105500 => " (Sunmi system error)",
        _ => "",
    }
}
