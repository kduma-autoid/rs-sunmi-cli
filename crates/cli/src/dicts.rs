//! Dictionary lists (categories, terminals, languages) with an on-disk cache.
//!
//! The lists rarely change, so they are kept for [`TTL`] in
//! `<cache dir>/<base URL>/<app id>/<name>.json`. Cache problems never fail a command: an unreadable
//! or unwritable cache just means the list is fetched from the API.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sunmi_appstore::models::{Category, Language, Terminal};
use sunmi_appstore::AppStore;

/// How long a cached list is used before it is fetched again.
pub const TTL: Duration = Duration::from_secs(24 * 60 * 60);

/// Root cache directory: `SUNMI_CACHE_DIR`, `$XDG_CACHE_HOME/sunmi`, or the platform
/// cache directory: `~/Library/Caches/sunmi` on macOS, `%LOCALAPPDATA%\sunmi` on Windows,
/// `~/.cache/sunmi` elsewhere.
pub fn default_dir() -> PathBuf {
    if let Some(x) = std::env::var_os("SUNMI_CACHE_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(x);
    }
    if let Some(x) = std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(x).join("sunmi");
    }
    #[cfg(any(windows, target_os = "macos"))]
    {
        if let Some(d) = dirs::cache_dir() {
            return d.join("sunmi");
        }
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".cache")
        .join("sunmi")
}

/// Files this cache writes in each endpoint directory.
pub const FILES: [&str; 4] = [
    "categories-en.json",
    "categories-zh.json",
    "terminals.json",
    "languages.json",
];

/// Delete the cache files under `root` (and directories left empty), leaving anything
/// else in place. Returns how many files were removed.
pub fn clear(root: &Path) -> std::io::Result<usize> {
    // root/<base URL>/<app id>/<file>
    clear_dir(root, 2)
}

fn clear_dir(dir: &Path, depth: u8) -> std::io::Result<usize> {
    let mut removed = 0;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(0);
    };
    for entry in entries {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() {
            if depth > 0 {
                removed += clear_dir(&path, depth - 1)?;
            }
        } else if FILES.contains(&name.as_ref())
            || (name.ends_with(".tmp") && FILES.iter().any(|n| name.starts_with(&format!("{n}."))))
        {
            std::fs::remove_file(&path)?;
            removed += 1;
        }
    }
    let _ = std::fs::remove_dir(dir); // only succeeds when empty
    Ok(removed)
}

/// A string as a safe single path component.
fn component(s: &str) -> String {
    let c: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if c.is_empty() || c.chars().all(|c| c == '.') {
        format!("_{c}")
    } else {
        c
    }
}

/// Cache directory for one API base URL and App ID,
/// e.g. `https_openapi.sunmi.com/<app id>`.
fn cache_dir(root: &Path, base_url: &str, app_id: &str) -> PathBuf {
    root.join(component(
        &base_url.trim_end_matches('/').replace("://", "_"),
    ))
    .join(component(app_id))
}

#[derive(Serialize, Deserialize)]
struct Entry<T> {
    /// Unix seconds.
    fetched_at: u64,
    data: T,
}

/// A list and whether it came from the cache.
pub struct Cached<T> {
    pub value: T,
    pub from_cache: bool,
}

pub struct Dicts<'a> {
    store: &'a AppStore,
    /// `None` disables the cache.
    dir: Option<PathBuf>,
    /// Ignore cached lists (fresh results are still written).
    refresh: bool,
}

impl<'a> Dicts<'a> {
    pub fn new(
        store: &'a AppStore,
        root: Option<&Path>,
        base_url: &str,
        app_id: &str,
        refresh: bool,
    ) -> Self {
        Self {
            store,
            dir: root.map(|r| cache_dir(r, base_url, app_id)),
            refresh,
        }
    }

    /// Category list; `english` selects English names (otherwise Chinese).
    pub async fn categories(&self, english: bool, fresh: bool) -> Result<Cached<Vec<Category>>> {
        let name = if english {
            "categories-en"
        } else {
            "categories-zh"
        };
        self.get(name, fresh, self.store.categories(english)).await
    }

    pub async fn terminals(&self, fresh: bool) -> Result<Cached<Vec<Terminal>>> {
        self.get("terminals", fresh, self.store.terminals()).await
    }

    pub async fn languages(&self, fresh: bool) -> Result<Cached<Vec<Language>>> {
        self.get("languages", fresh, self.store.languages()).await
    }

    async fn get<T, F>(&self, name: &str, fresh: bool, fetch: F) -> Result<Cached<T>>
    where
        T: Serialize + DeserializeOwned,
        F: Future<Output = sunmi_openapi::Result<T>>,
    {
        let file = self.dir.as_ref().map(|d| d.join(format!("{name}.json")));
        if let (Some(f), false, false) = (&file, fresh, self.refresh) {
            if let Some(value) = read(f) {
                tracing::debug!("using cached {name} from {}", f.display());
                return Ok(Cached {
                    value,
                    from_cache: true,
                });
            }
        }
        let value = fetch.await?;
        if let Some(f) = &file {
            if let Err(e) = write(f, &value) {
                tracing::debug!("could not cache {name} in {}: {e}", f.display());
            }
        }
        Ok(Cached {
            value,
            from_cache: false,
        })
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn read<T: DeserializeOwned>(file: &Path) -> Option<T> {
    let text = std::fs::read_to_string(file).ok()?;
    let entry: Entry<T> = serde_json::from_str(&text).ok()?;
    let age = now().checked_sub(entry.fetched_at)?;
    (age < TTL.as_secs()).then_some(entry.data)
}

fn write<T: Serialize>(file: &Path, data: &T) -> std::io::Result<()> {
    let dir = file.parent().expect("cache file has a parent");
    std::fs::create_dir_all(dir)?;
    let entry = Entry {
        fetched_at: now(),
        data,
    };
    let tmp = file.with_extension(format!("json.{}.tmp", std::process::id()));
    std::fs::write(&tmp, serde_json::to_vec(&entry)?)?;
    std::fs::rename(&tmp, file).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_dir_uses_safe_names() {
        let d = cache_dir(Path::new("/c"), "http://127.0.0.1:8080/", "app/1");
        assert_eq!(d, Path::new("/c/http_127.0.0.1_8080/app_1"));
        let d = cache_dir(Path::new("/c"), "https://openapi.sunmi.com", "..");
        assert_eq!(d, Path::new("/c/https_openapi.sunmi.com/_.."));
    }

    #[test]
    fn clear_keeps_foreign_files() {
        let root = tempfile::tempdir().unwrap();
        let ours = root.path().join("https_x").join("app");
        let foreign = root.path().join("other");
        std::fs::create_dir_all(&ours).unwrap();
        std::fs::create_dir_all(&foreign).unwrap();
        std::fs::write(ours.join("terminals.json"), b"{}").unwrap();
        std::fs::write(ours.join("languages.json.42.tmp"), b"{}").unwrap();
        std::fs::write(foreign.join("keep.json"), b"{}").unwrap();
        std::fs::write(root.path().join("keep.txt"), b"x").unwrap();

        assert_eq!(clear(root.path()).unwrap(), 2);
        assert!(!root.path().join("https_x").exists());
        assert!(foreign.join("keep.json").exists());
        assert!(root.path().join("keep.txt").exists());
    }

    #[test]
    fn expired_and_future_entries_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("x.json");
        write(&f, &vec![1, 2]).unwrap();
        assert_eq!(read::<Vec<i32>>(&f), Some(vec![1, 2]));

        let old = Entry {
            fetched_at: now() - TTL.as_secs() - 1,
            data: vec![1],
        };
        std::fs::write(&f, serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(read::<Vec<i32>>(&f), None);

        let future = Entry {
            fetched_at: now() + 3600,
            data: vec![1],
        };
        std::fs::write(&f, serde_json::to_vec(&future).unwrap()).unwrap();
        assert_eq!(read::<Vec<i32>>(&f), None);

        std::fs::write(&f, b"not json").unwrap();
        assert_eq!(read::<Vec<i32>>(&f), None);
    }
}
