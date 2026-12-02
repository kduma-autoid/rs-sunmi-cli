//! Resolving human-friendly manifest values (category names, language codes, terminal
//! names) to the identifiers expected by the API.

use std::collections::BTreeMap;

use anyhow::{bail, Result};
use sunmi_appstore::models::{Category, Language, Terminal};
use sunmi_appstore::AppStore;

pub async fn category(store: &AppStore, wanted: &str) -> Result<String> {
    let en = store.categories(true).await?;
    if let Some(id) = match_category(&en, wanted) {
        return Ok(id);
    }
    let zh = store.categories(false).await?;
    if let Some(id) = match_category(&zh, wanted) {
        return Ok(id);
    }
    let names: Vec<String> = en
        .iter()
        .map(|c| format!("{} ({})", c.cf_name, c.cf_id))
        .collect();
    bail!(
        "unknown category `{wanted}`; available: {}",
        names.join(", ")
    )
}

fn match_category(list: &[Category], wanted: &str) -> Option<String> {
    let w = wanted.trim();
    list.iter()
        .find(|c| c.cf_id == w)
        .or_else(|| list.iter().find(|c| c.cf_name.eq_ignore_ascii_case(w)))
        .map(|c| c.cf_id.clone())
}

/// Map translation keys (language codes or lan_ids) to lan_ids.
pub async fn languages<'a>(
    store: &AppStore,
    keys: impl IntoIterator<Item = &'a String>,
) -> Result<BTreeMap<String, String>> {
    let keys: Vec<&String> = keys.into_iter().collect();
    if keys.is_empty() {
        return Ok(BTreeMap::new());
    }
    let list = store.languages().await?;
    keys.into_iter()
        .map(|k| Ok((k.clone(), lan_id(&list, k)?)))
        .collect()
}

pub fn lan_id(list: &[Language], key: &str) -> Result<String> {
    let norm = |s: &str| s.trim().replace('-', "_").to_ascii_lowercase();
    let k = norm(key);
    if let Some(l) = list
        .iter()
        .find(|l| l.lan_id == key.trim() || norm(&l.code) == k)
    {
        return Ok(l.lan_id.clone());
    }
    let prefixed: Vec<&Language> = list
        .iter()
        .filter(|l| norm(&l.code).split('_').next() == Some(k.as_str()))
        .collect();
    match prefixed.as_slice() {
        [one] => Ok(one.lan_id.clone()),
        [] => {
            bail!("unknown language `{key}`; run `sunmi appstore dict languages` for valid codes")
        }
        many => bail!(
            "language `{key}` is ambiguous, use one of: {}",
            many.iter()
                .map(|l| l.code.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// Check terminal names against the API list and return their canonical spelling.
pub async fn terminals(store: &AppStore, wanted: &[String]) -> Result<Vec<String>> {
    let list = store.terminals().await?;
    canonical_terminals(&list, wanted)
}

pub fn canonical_terminals(list: &[Terminal], wanted: &[String]) -> Result<Vec<String>> {
    let mut out = Vec::with_capacity(wanted.len());
    let mut unknown = Vec::new();
    for w in wanted {
        match list
            .iter()
            .find(|t| t.name == *w)
            .or_else(|| list.iter().find(|t| t.name.eq_ignore_ascii_case(w)))
        {
            Some(t) => out.push(t.name.clone()),
            None => unknown.push(w.as_str()),
        }
    }
    if !unknown.is_empty() {
        bail!(
            "unknown terminal model(s): {}; run `sunmi appstore dict terminals`",
            unknown.join(", ")
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lang(id: &str, code: &str) -> Language {
        Language {
            lan_id: id.into(),
            code: code.into(),
            ..Default::default()
        }
    }

    #[test]
    fn language_matching() {
        let list = vec![lang("A", "en_US"), lang("B", "en_GB"), lang("C", "pl_PL")];
        assert_eq!(lan_id(&list, "en-us").unwrap(), "A");
        assert_eq!(lan_id(&list, "B").unwrap(), "B");
        assert_eq!(lan_id(&list, "pl").unwrap(), "C");
        assert!(lan_id(&list, "en").is_err());
        assert!(lan_id(&list, "de").is_err());
    }

    #[test]
    fn terminal_matching() {
        let list = vec![
            Terminal {
                name: "T2".into(),
                ..Default::default()
            },
            Terminal {
                name: "V2s".into(),
                ..Default::default()
            },
        ];
        assert_eq!(
            canonical_terminals(&list, &["t2".into(), "V2s".into()]).unwrap(),
            vec!["T2", "V2s"]
        );
        assert!(canonical_terminals(&list, &["X9".into()]).is_err());
    }

    #[test]
    fn category_matching() {
        let list = vec![Category {
            cf_id: "1".into(),
            cf_name: "Tools".into(),
        }];
        assert_eq!(match_category(&list, "tools").as_deref(), Some("1"));
        assert_eq!(match_category(&list, "1").as_deref(), Some("1"));
        assert_eq!(match_category(&list, "Games"), None);
    }
}
