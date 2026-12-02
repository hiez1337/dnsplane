use crate::catalog::{builtin_catalog, builtin_rule_packs};
use crate::model::{AppSettings, BackupSnapshot, ResolverCatalog, ResolverProfile, SplitDnsRule, UserBundle};
use anyhow::{Context, Result};
use chrono::Utc;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ConfigStore {
    root_dir: PathBuf,
}

impl ConfigStore {
    pub fn default_app_dir() -> PathBuf {
        if let Ok(local) = std::env::var("LOCALAPPDATA")
            && !local.trim().is_empty()
        {
            return PathBuf::from(local).join("DNSPlane");
        }
        std::env::temp_dir().join("DNSPlane")
    }

    pub fn new(root_dir: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root_dir)
            .with_context(|| format!("failed to create config dir {}", root_dir.display()))?;
        fs::create_dir_all(root_dir.join("backups"))
            .with_context(|| "failed to create backups dir".to_string())?;
        Ok(Self { root_dir })
    }

    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    fn settings_path(&self) -> PathBuf {
        self.root_dir.join("settings.json")
    }

    fn custom_resolvers_path(&self) -> PathBuf {
        self.root_dir.join("custom_resolvers.json")
    }

    fn rules_path(&self) -> PathBuf {
        self.root_dir.join("split_rules.json")
    }

    fn cached_catalog_path(&self) -> PathBuf {
        self.root_dir.join("catalog_cache.json")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.root_dir.join("backups")
    }

    pub fn load_settings(&self) -> AppSettings {
        match read_json::<AppSettings>(&self.settings_path()) {
            Ok(mut settings) => {
                if settings.settings_version < 2 {
                    settings.close_to_tray = false;
                    settings.settings_version = 2;
                    let _ = self.save_settings(&settings);
                }
                settings
            }
            Err(_) => AppSettings::default(),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        write_json_atomic(&self.settings_path(), settings)
    }

    pub fn load_custom_resolvers(&self) -> Vec<ResolverProfile> {
        read_json(&self.custom_resolvers_path()).unwrap_or_default()
    }

    pub fn save_custom_resolvers(&self, resolvers: &[ResolverProfile]) -> Result<()> {
        write_json_atomic(&self.custom_resolvers_path(), resolvers)
    }

    pub fn load_rules(&self) -> Vec<SplitDnsRule> {
        read_json(&self.rules_path()).unwrap_or_else(|_| builtin_rule_packs())
    }

    pub fn save_rules(&self, rules: &[SplitDnsRule]) -> Result<()> {
        write_json_atomic(&self.rules_path(), rules)
    }

    pub fn load_cached_catalog(&self) -> Option<ResolverCatalog> {
        read_json(&self.cached_catalog_path()).ok()
    }

    pub fn save_cached_catalog(&self, catalog: &ResolverCatalog) -> Result<()> {
        write_json_atomic(&self.cached_catalog_path(), catalog)
    }

    /// Returns merged resolver list: synced/built-in catalog + user custom resolvers (custom IDs preserved).
    pub fn effective_catalog(&self) -> ResolverCatalog {
        let mut base = self.load_cached_catalog().unwrap_or_else(builtin_catalog);
        let custom = self.load_custom_resolvers();
        let mut by_id: HashMap<String, usize> = base
            .resolvers
            .iter()
            .enumerate()
            .map(|(idx, r)| (r.id.clone(), idx))
            .collect();
        for mut c in custom {
            c.builtin = false;
            if let Some(&idx) = by_id.get(&c.id) {
                base.resolvers[idx] = c;
            } else {
                by_id.insert(c.id.clone(), base.resolvers.len());
                base.resolvers.push(c);
            }
        }
        base
    }

    pub fn export_bundle(&self) -> UserBundle {
        UserBundle {
            schema_version: 1,
            settings: self.load_settings(),
            custom_resolvers: self.load_custom_resolvers(),
            split_rules: self.load_rules(),
        }
    }

    pub fn import_bundle(&self, bundle: &UserBundle) -> Result<()> {
        self.save_settings(&bundle.settings)?;
        self.save_custom_resolvers(&bundle.custom_resolvers)?;
        self.save_rules(&bundle.split_rules)?;
        Ok(())
    }

    pub fn save_backup(&self, mut snapshot: BackupSnapshot) -> Result<BackupSnapshot> {
        if snapshot.id.trim().is_empty() {
            let stamp = Utc::now().format("%Y%m%d-%H%M%S");
            let safe_label: String = snapshot
                .label
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' })
                .take(28)
                .collect();
            let trimmed = safe_label.trim_matches('-');
            let label_part = if trimmed.is_empty() { "snapshot" } else { trimmed };
            // Distinct names even when concurrent service tasks save the same label.
            let nonce = uuid::Uuid::new_v4().simple();
            snapshot.id = format!("dns-backup-{stamp}-{nonce}-{label_part}");
        } else if snapshot.id.contains('/') || snapshot.id.contains('\\') || snapshot.id.contains("..") || snapshot.id.contains(':') {
            anyhow::bail!("invalid backup id");
        }
        let path = self.backups_dir().join(format!("{}.json", snapshot.id));
        write_json_atomic(&path, &snapshot)?;
        Ok(snapshot)
    }

    pub fn list_backups(&self) -> Result<Vec<BackupSnapshot>> {
        let mut items = Vec::new();
        for entry in fs::read_dir(self.backups_dir())? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json")
                && let Ok(snap) = read_json::<BackupSnapshot>(&path)
            {
                items.push(snap);
            }
        }
        items.sort_by_key(|a| std::cmp::Reverse(a.created_at));
        Ok(items)
    }

    pub fn load_backup(&self, id: &str) -> Result<BackupSnapshot> {
        if id.contains('/') || id.contains('\\') || id.contains("..") || id.contains(':') {
            anyhow::bail!("invalid backup id");
        }
        let path = self.backups_dir().join(format!("{id}.json"));
        read_json(&path)
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    serde_json::from_str(&raw).with_context(|| format!("failed to parse {}", path.display()))
}

pub fn write_json_atomic<T: serde::Serialize + ?Sized>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp-{}", uuid::Uuid::new_v4().simple()));
    let json = serde_json::to_string_pretty(value)?;
    fs::write(&tmp, json.as_bytes())?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::personal_doh::{PersonalProvider, build_personal_resolver};
    use tempfile::tempdir;

    #[test]
    fn atomic_store_preserves_custom_resolvers_and_roundtrips_bundle() {
        let dir = tempdir().unwrap();
        let store = ConfigStore::new(dir.path().to_path_buf()).unwrap();

        let custom = build_personal_resolver(
            PersonalProvider::NextDns,
            "abc123",
            Some("My NextDNS"),
            None,
            vec![],
        )
        .unwrap();
        store.save_custom_resolvers(std::slice::from_ref(&custom)).unwrap();

        let eff = store.effective_catalog();
        assert!(eff.resolvers.iter().any(|r| r.id == custom.id));

        let bundle = store.export_bundle();
        let dir2 = tempdir().unwrap();
        let store2 = ConfigStore::new(dir2.path().to_path_buf()).unwrap();
        store2.import_bundle(&bundle).unwrap();
        assert_eq!(store2.load_custom_resolvers().len(), 1);
    }

    #[test]
    fn backup_save_list_and_load_roundtrip() {
        let dir = tempdir().unwrap();
        let store = ConfigStore::new(dir.path().to_path_buf()).unwrap();
        let saved = store
            .save_backup(BackupSnapshot {
                id: String::new(),
                label: "pre-switch".to_string(),
                created_at: Utc::now(),
                adapters: vec![],
                nrpt_rules: vec![],
            })
            .unwrap();
        assert!(saved.id.starts_with("dns-backup-"));
        let list = store.list_backups().unwrap();
        assert_eq!(list.len(), 1);
        let loaded = store.load_backup(&saved.id).unwrap();
        assert_eq!(loaded.label, "pre-switch");
    }

    #[test]
    fn save_backup_rejects_path_traversal_and_avoids_collisions() {
        let dir = tempdir().unwrap();
        let store = ConfigStore::new(dir.path().to_path_buf()).unwrap();

        for bad_id in ["../escape", "sub/file", r"sub\file"] {
            let res = store.save_backup(BackupSnapshot {
                id: bad_id.to_string(),
                label: "bad".to_string(),
                created_at: Utc::now(),
                adapters: vec![],
                nrpt_rules: vec![],
            });
            assert!(res.is_err(), "expected error for backup id {bad_id}");
        }

        let non_ascii = store
            .save_backup(BackupSnapshot {
                id: String::new(),
                label: "Бэкап системы".to_string(),
                created_at: Utc::now(),
                adapters: vec![],
                nrpt_rules: vec![],
            })
            .unwrap();
        assert!(non_ascii.id.ends_with("-snapshot"), "got {}", non_ascii.id);

        let first = store
            .save_backup(BackupSnapshot {
                id: String::new(),
                label: "same-second".to_string(),
                created_at: Utc::now(),
                adapters: vec![],
                nrpt_rules: vec![],
            })
            .unwrap();
        let second = store
            .save_backup(BackupSnapshot {
                id: String::new(),
                label: "same-second".to_string(),
                created_at: Utc::now(),
                adapters: vec![],
                nrpt_rules: vec![],
            })
            .unwrap();
        assert_ne!(first.id, second.id);
        assert_eq!(store.list_backups().unwrap().len(), 3);
    }

    #[test]
    fn settings_migrate_pre_v2_close_to_tray_default_and_preserve_v2_opt_in() {
        let dir = tempdir().unwrap();
        let store = ConfigStore::new(dir.path().to_path_buf()).unwrap();

        // Missing file -> defaults have close_to_tray == false and settings_version == 2
        let fresh = store.load_settings();
        assert!(!fresh.close_to_tray);
        assert_eq!(fresh.settings_version, 2);

        // Pre-v2 file (no settingsVersion field, old closeToTray: true default) -> migrates once
        let legacy_json = r#"{
  "mode": "os-native-doh",
  "theme": "dark",
  "language": "ru",
  "targetMode": "auto",
  "activeResolverId": null,
  "defaultSplitUpstreamId": "cloudflare",
  "fallbackSplitUpstreamIds": ["google"],
  "encryptedOnlyDoh": true,
  "enableIpv6Doh": true,
  "bypassLanDomains": true,
  "closeToTray": true,
  "autoWatchNetwork": true,
  "catalogUrl": "https://example.invalid/catalog.json",
  "favoriteResolverIds": []
}"#;
        fs::write(store.root_dir().join("settings.json"), legacy_json).unwrap();
        let migrated = store.load_settings();
        assert!(!migrated.close_to_tray);
        assert_eq!(migrated.settings_version, 2);

        // Explicit v2 opt-in -> preserved across reloads
        let mut opted_in = migrated;
        opted_in.close_to_tray = true;
        store.save_settings(&opted_in).unwrap();
        let reloaded = store.load_settings();
        assert!(reloaded.close_to_tray);
        assert_eq!(reloaded.settings_version, 2);
    }
}
