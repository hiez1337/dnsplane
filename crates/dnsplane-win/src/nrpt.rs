use crate::validation::{validate_ip_addr, validate_nrpt_subkey_name};
use anyhow::{Context, Result};
use dnsplane_core::catalog::excluded_sinkhole_ips;
use dnsplane_core::model::NrptRuleSnapshot;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use winreg::RegKey;
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};

const NRPT_POLICY_PATH: &str =
    r"SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DnsPolicyConfig";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NrptAuditReport {
    pub total_rules: usize,
    pub flagged_count: usize,
    pub clean_count: usize,
    pub rules: Vec<NrptRuleSnapshot>,
}

pub fn evaluate_nrpt_flags(
    namespace: &[String],
    servers: &[String],
    comment: Option<&str>,
    excluded_ips: &HashSet<String>,
) -> Vec<String> {
    let mut reasons = Vec::new();
    for srv in servers {
        let clean = srv.trim();
        if clean == "127.0.0.53" {
            reasons.push("Dead local forwarder 127.0.0.53".to_string());
        } else if excluded_ips.contains(clean) {
            reasons.push(format!("Sinkhole or retired IP ({clean})"));
        }
    }
    if let Some(c) = comment {
        let low = c.to_ascii_lowercase();
        if low.contains("unlocker") || low.contains("xbox") {
            reasons.push(format!("Legacy third-party DNS override ({c})"));
        }
    }
    for ns in namespace {
        let low = ns.to_ascii_lowercase();
        if (low.contains("googleapis.com")
            || low.contains("antigravity")
            || low.contains("openai")
            || low.contains("gemini"))
            && !servers.is_empty()
            && !reasons.iter().any(|r| r.contains("AI/Google"))
        {
            reasons.push("Stale AI/Google NRPT override".to_string());
        }
    }
    reasons
}

pub fn audit_nrpt_rules() -> NrptAuditReport {
    let excluded: HashSet<String> = excluded_sinkhole_ips().into_iter().map(|e| e.ip).collect();
    let mut rules = Vec::new();

    if let Ok(root) =
        RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(NRPT_POLICY_PATH, KEY_READ)
    {
        for name in root.enum_keys().flatten() {
            if let Ok(sub) = root.open_subkey_with_flags(&name, KEY_READ) {
                let namespace: Vec<String> = sub
                    .get_value::<Vec<String>, _>("Name")
                    .or_else(|_| sub.get_value::<String, _>("Name").map(|s| vec![s]))
                    .unwrap_or_default();
                let servers_raw: String = sub.get_value("GenericDNSServers").unwrap_or_default();
                let servers: Vec<String> = servers_raw
                    .split([';', ',', ' '])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                let comment: Option<String> = sub.get_value("Comment").ok();
                let reasons =
                    evaluate_nrpt_flags(&namespace, &servers, comment.as_deref(), &excluded);
                rules.push(NrptRuleSnapshot {
                    name,
                    namespace,
                    generic_dns_servers: servers,
                    comment,
                    is_flagged: !reasons.is_empty(),
                    flag_reasons: reasons,
                });
            }
        }
    }

    let flagged_count = rules.iter().filter(|r| r.is_flagged).count();
    let total_rules = rules.len();
    NrptAuditReport {
        total_rules,
        flagged_count,
        clean_count: total_rules.saturating_sub(flagged_count),
        rules,
    }
}

/// Removes only flagged NRPT rules from the registry (caller must save BackupSnapshot first!).
pub fn clean_flagged_nrpt_rules() -> Result<usize> {
    let audit = audit_nrpt_rules();
    if audit.flagged_count == 0 {
        return Ok(0);
    }
    let root = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(NRPT_POLICY_PATH, KEY_WRITE)
        .context("failed to open NRPT DnsPolicyConfig for write (requires Administrator)")?;

    let mut removed = 0usize;
    for rule in audit.rules.into_iter().filter(|r| r.is_flagged) {
        let safe_name = validate_nrpt_subkey_name(&rule.name)?;
        if root.delete_subkey_all(safe_name).is_ok() {
            removed += 1;
        }
    }
    let _ = crate::doh::flush_dns_cache();
    Ok(removed)
}

pub fn restore_nrpt_rules(rules: &[NrptRuleSnapshot]) -> Result<usize> {
    for r in rules {
        validate_nrpt_subkey_name(&r.name)?;
        for srv in &r.generic_dns_servers {
            let trimmed = srv.trim();
            if !trimmed.is_empty() {
                validate_ip_addr(trimmed)?;
            }
        }
    }
    let (root, _) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .create_subkey(NRPT_POLICY_PATH)
        .context("failed to open/create NRPT DnsPolicyConfig (requires Administrator)")?;
    let mut restored = 0usize;
    for r in rules {
        let safe_name = validate_nrpt_subkey_name(&r.name)?;
        let (sub, _) = root.create_subkey(safe_name)?;
        sub.set_value("Version", &2u32)?;
        sub.set_value("Name", &r.namespace)?;
        let joined = r.generic_dns_servers.join(";");
        sub.set_value("GenericDNSServers", &joined)?;
        sub.set_value("ConfigOptions", &8u32)?;
        if let Some(ref c) = r.comment {
            sub.set_value("Comment", c)?;
        }
        restored += 1;
    }
    let _ = crate::doh::flush_dns_cache();
    Ok(restored)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_dead_local_and_xbox_dns_rules() {
        let excl: HashSet<String> = excluded_sinkhole_ips().into_iter().map(|e| e.ip).collect();
        let r1 = evaluate_nrpt_flags(
            &[".googleapis.com".to_string()],
            &["127.0.0.53".to_string()],
            None,
            &excl,
        );
        assert!(r1.iter().any(|s| s.contains("127.0.0.53")));

        let r2 = evaluate_nrpt_flags(
            &[".gemini.google.com".to_string()],
            &["111.88.96.54".to_string()],
            Some("Xbox DNS"),
            &excl,
        );
        assert!(r2.len() >= 2);

        let clean = evaluate_nrpt_flags(
            &[".corp.internal".to_string()],
            &["10.0.0.2".to_string()],
            Some("Company VPN"),
            &excl,
        );
        assert!(clean.is_empty());
    }
}
