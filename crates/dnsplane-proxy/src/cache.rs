use parking_lot::RwLock;
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const DEFAULT_MAX_CACHE_ENTRIES: usize = 4096;

#[derive(Debug, Clone)]
struct Entry {
    wire_response: Vec<u8>,
    expires_at: Instant,
    inserted_at: Instant,
}

#[derive(Debug, Clone)]
pub struct DnsCache {
    max_entries: usize,
    entries: std::sync::Arc<RwLock<HashMap<(String, u16), Entry>>>,
}

impl DnsCache {
    pub fn new(max_entries: usize) -> Self {
        Self {
            max_entries: max_entries.max(64),
            entries: std::sync::Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn get(&self, qname: &str, qtype: u16) -> Option<Vec<u8>> {
        let key = (qname.to_ascii_lowercase(), qtype);
        let now = Instant::now();
        let guard = self.entries.read();
        if let Some(e) = guard.get(&key)
            && e.expires_at > now
        {
            return Some(e.wire_response.clone());
        }
        None
    }

    pub fn insert(&self, qname: &str, qtype: u16, wire_response: Vec<u8>, ttl_secs: u32) {
        let ttl = ttl_secs.clamp(10, 3600) as u64;
        let now = Instant::now();
        let key = (qname.to_ascii_lowercase(), qtype);
        let mut guard = self.entries.write();
        if guard.len() >= self.max_entries {
            // Evict expired first; if still full, drop oldest 25%.
            guard.retain(|_, v| v.expires_at > now);
            if guard.len() >= self.max_entries {
                let mut by_age: Vec<((String, u16), Instant)> = guard
                    .iter()
                    .map(|(k, v)| (k.clone(), v.inserted_at))
                    .collect();
                by_age.sort_by_key(|(_, ts)| *ts);
                let drop_count = (self.max_entries / 4).max(1);
                for (k, _) in by_age.into_iter().take(drop_count) {
                    guard.remove(&k);
                }
            }
        }
        guard.insert(
            key,
            Entry {
                wire_response,
                expires_at: now + Duration::from_secs(ttl),
                inserted_at: now,
            },
        );
    }

    pub fn clear(&self) {
        self.entries.write().clear();
    }

    pub fn len(&self) -> usize {
        self.entries.read().len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.read().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_cache_evicts_cleanly() {
        let cache = DnsCache::new(64);
        for i in 0..90 {
            cache.insert(&format!("d{i}.example.com"), 1, vec![0; 16], 60);
        }
        assert!(cache.len() <= 64);
    }
}
