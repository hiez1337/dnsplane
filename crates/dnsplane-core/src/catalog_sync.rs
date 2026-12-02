use crate::catalog::BUILTIN_CATALOG_VERSION;
use crate::model::ResolverCatalog;
use crate::store::ConfigStore;
use anyhow::{Context, Result, bail};
use std::collections::HashSet;
use std::time::Duration;
use url::Url;

pub fn validate_remote_catalog(catalog: &ResolverCatalog) -> Result<()> {
    if catalog.schema_version != BUILTIN_CATALOG_VERSION {
        bail!(
            "unsupported catalog schema_version {} (expected {})",
            catalog.schema_version,
            BUILTIN_CATALOG_VERSION
        );
    }
    if catalog.resolvers.is_empty() || catalog.resolvers.len() > 250 {
        bail!(
            "invalid resolver count in remote catalog: {}",
            catalog.resolvers.len()
        );
    }
    let mut ids = HashSet::new();
    for r in &catalog.resolvers {
        if r.id.trim().is_empty() || !ids.insert(r.id.as_str()) {
            bail!("duplicate or empty resolver id: {}", r.id);
        }
        let parsed = Url::parse(&r.doh_url)
            .with_context(|| format!("invalid doh_url for {}: {}", r.id, r.doh_url))?;
        if parsed.scheme() != "https" {
            bail!("resolver {} doh_url must use https", r.id);
        }
    }
    Ok(())
}

pub fn decode_remote_catalog_json(raw: &str) -> Result<ResolverCatalog> {
    let clean = raw.trim_start_matches('\u{feff}').trim();
    serde_json::from_str::<ResolverCatalog>(clean).context("failed to decode remote catalog JSON")
}

pub async fn sync_catalog_from_url(store: &ConfigStore, url: &str) -> Result<ResolverCatalog> {
    let parsed = Url::parse(url).context("invalid catalog URL")?;
    if parsed.scheme() != "https" {
        bail!("catalog URL must use HTTPS");
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent("DNSPlane/1.0")
        .build()?;
    let body = client
        .get(parsed)
        .send()
        .await
        .context("failed to fetch remote catalog")?
        .error_for_status()
        .context("remote catalog returned non-200 status")?
        .text()
        .await
        .context("failed to read remote catalog body")?;

    let catalog = decode_remote_catalog_json(&body)?;

    validate_remote_catalog(&catalog)?;
    store.save_cached_catalog(&catalog)?;
    Ok(store.effective_catalog())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::builtin_catalog;

    #[test]
    fn validates_builtin_catalog() {
        let cat = builtin_catalog();
        assert!(validate_remote_catalog(&cat).is_ok());
    }

    #[test]
    fn rejects_non_https_remote_resolver() {
        let mut cat = builtin_catalog();
        cat.resolvers[0].doh_url = "http://insecure.example/dns-query".to_string();
        assert!(validate_remote_catalog(&cat).is_err());
    }

    #[test]
    fn decodes_remote_catalog_with_utf8_bom() {
        let cat = builtin_catalog();
        let with_bom = format!("\u{feff}{}", serde_json::to_string(&cat).unwrap());
        let decoded = decode_remote_catalog_json(&with_bom).unwrap();
        assert_eq!(decoded.resolvers.len(), cat.resolvers.len());
    }
}
