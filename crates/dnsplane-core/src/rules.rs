use crate::model::SplitDnsRule;

const LOCAL_SUFFIXES: &[&str] = &[
    "local",
    "lan",
    "home",
    "home.arpa",
    "internal",
    "intranet",
    "corp",
    "localdomain",
    "arpa",
    "localhost",
    "msftconnecttest.com",
    "msftncsi.com",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatchDecision {
    /// Local/LAN/Active Directory/NCSI captive-portal check — bypass encrypted Split-DNS to local/DHCP DNS.
    LanBypass,
    /// Matched a specific enabled Split-DNS rule.
    Rule {
        rule_id: String,
        rule_name: String,
        primary_resolver_id: String,
        fallback_resolver_ids: Vec<String>,
        block_aaaa: bool,
        strip_https_svcb: bool,
    },
    /// No specific rule matched — use default clean upstream.
    DefaultUpstream,
}

#[derive(Debug, Clone)]
enum CompiledPattern {
    Exact(String),
    Suffix(String),
}

#[derive(Debug, Clone)]
struct CompiledRule {
    rule: SplitDnsRule,
    patterns: Vec<CompiledPattern>,
}

#[derive(Debug, Clone)]
pub struct RuleMatcher {
    bypass_lan: bool,
    rules: Vec<CompiledRule>,
}

impl RuleMatcher {
    pub fn new(rules: Vec<SplitDnsRule>, bypass_lan: bool) -> Self {
        let compiled = rules
            .into_iter()
            .filter(|r| r.enabled)
            .map(|rule| {
                let patterns = rule
                    .domains
                    .iter()
                    .filter_map(|raw| compile_pattern(raw))
                    .collect();
                CompiledRule { rule, patterns }
            })
            .collect();
        Self {
            bypass_lan,
            rules: compiled,
        }
    }

    pub fn evaluate(&self, qname: &str) -> MatchDecision {
        let normalized = qname.trim().trim_end_matches('.').to_ascii_lowercase();
        if normalized.is_empty() {
            return MatchDecision::DefaultUpstream;
        }
        if self.bypass_lan && is_local_or_lan_domain(&normalized) {
            return MatchDecision::LanBypass;
        }

        // Prefer exact matches first, then most specific (longest) suffix match across all enabled rules.
        let mut best: Option<(usize, bool, &SplitDnsRule)> = None;
        for cr in &self.rules {
            for pat in &cr.patterns {
                match pat {
                    CompiledPattern::Exact(target) if normalized == *target => {
                        let score = target.len() + 10_000;
                        if best.map(|(s, _, _)| score > s).unwrap_or(true) {
                            best = Some((score, true, &cr.rule));
                        }
                    }
                    CompiledPattern::Suffix(sfx)
                        if normalized == *sfx
                            || (normalized.len() > sfx.len()
                                && normalized.ends_with(sfx.as_str())
                                && normalized.as_bytes()[normalized.len() - sfx.len() - 1]
                                    == b'.') =>
                    {
                        let score = sfx.len();
                        if best.map(|(s, _, _)| score > s).unwrap_or(true) {
                            best = Some((score, false, &cr.rule));
                        }
                    }
                    _ => {}
                }
            }
        }

        if let Some((_, _, rule)) = best {
            MatchDecision::Rule {
                rule_id: rule.id.clone(),
                rule_name: rule.name.clone(),
                primary_resolver_id: rule.primary_resolver_id.clone(),
                fallback_resolver_ids: rule.fallback_resolver_ids.clone(),
                block_aaaa: rule.block_aaaa,
                strip_https_svcb: rule.strip_https_svcb,
            }
        } else {
            MatchDecision::DefaultUpstream
        }
    }
}

pub fn is_local_or_lan_domain(domain: &str) -> bool {
    let clean = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    if clean.is_empty() || !clean.contains('.') {
        // Single-label NetBIOS/workgroup/router names (e.g., "printer", "nas", "wpad")
        return true;
    }
    for sfx in LOCAL_SUFFIXES {
        if clean == *sfx
            || (clean.len() > sfx.len()
                && clean.ends_with(sfx)
                && clean.as_bytes()[clean.len() - sfx.len() - 1] == b'.')
        {
            return true;
        }
    }
    false
}

fn compile_pattern(raw: &str) -> Option<CompiledPattern> {
    let trimmed = raw.trim().trim_end_matches('.').to_ascii_lowercase();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix("=:") {
        let host = rest.trim();
        if host.is_empty() {
            return None;
        }
        return Some(CompiledPattern::Exact(host.to_string()));
    }
    if let Some(rest) = trimmed.strip_prefix("*.") {
        return Some(CompiledPattern::Suffix(rest.to_string()));
    }
    if let Some(rest) = trimmed.strip_prefix('.') {
        return Some(CompiledPattern::Suffix(rest.to_string()));
    }
    // Standard domain entry ("openai.com") matches both apex and subdomains ("api.openai.com")
    Some(CompiledPattern::Suffix(trimmed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::builtin_rule_packs;

    #[test]
    fn lan_and_single_label_domains_bypass() {
        let matcher = RuleMatcher::new(builtin_rule_packs(), true);
        assert_eq!(matcher.evaluate("nas"), MatchDecision::LanBypass);
        assert_eq!(matcher.evaluate("printer.local"), MatchDecision::LanBypass);
        assert_eq!(matcher.evaluate("router.lan."), MatchDecision::LanBypass);
        assert_eq!(
            matcher.evaluate("www.msftconnecttest.com"),
            MatchDecision::LanBypass
        );
    }

    #[test]
    fn matches_ai_subdomains_and_prefers_most_specific_rule() {
        let mut rules = builtin_rule_packs();
        rules.push(SplitDnsRule {
            id: "exact-override".to_string(),
            name: "Exact Override".to_string(),
            enabled: true,
            domains: vec!["=:api.openai.com".to_string()],
            primary_resolver_id: "malw".to_string(),
            fallback_resolver_ids: vec![],
            block_aaaa: true,
            strip_https_svcb: true,
            builtin: false,
        });
        let matcher = RuleMatcher::new(rules, true);

        match matcher.evaluate("chat.openai.com") {
            MatchDecision::Rule {
                primary_resolver_id,
                block_aaaa,
                strip_https_svcb,
                ..
            } => {
                assert_eq!(primary_resolver_id, "magicdns");
                assert!(block_aaaa);
                assert!(strip_https_svcb);
            }
            other => panic!("unexpected: {other:?}"),
        }

        match matcher.evaluate("api.openai.com") {
            MatchDecision::Rule {
                primary_resolver_id,
                ..
            } => assert_eq!(primary_resolver_id, "malw"),
            other => panic!("unexpected: {other:?}"),
        }

        match matcher.evaluate("sberbank.ru") {
            MatchDecision::Rule {
                primary_resolver_id,
                block_aaaa,
                ..
            } => {
                assert_eq!(primary_resolver_id, "yandex-basic");
                assert!(!block_aaaa);
            }
            other => panic!("unexpected: {other:?}"),
        }

        assert_eq!(
            matcher.evaluate("example.org"),
            MatchDecision::DefaultUpstream
        );
    }
}
