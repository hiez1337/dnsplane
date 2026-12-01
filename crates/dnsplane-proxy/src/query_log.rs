use chrono::{DateTime, Utc};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tokio::sync::broadcast;

pub const MAX_RING_ENTRIES: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QueryAction {
    RuleRouted,
    DefaultRouted,
    LanBypass,
    CacheHit,
    SuppressedAaaa,
    SuppressedQuic,
    Failover,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryEvent {
    pub seq: u64,
    pub timestamp: DateTime<Utc>,
    pub domain: String,
    pub qtype: u16,
    pub action: QueryAction,
    pub rule_name: Option<String>,
    pub upstream_id: String,
    pub latency_ms: f64,
    pub ok: bool,
}

/// Strictly bounded 500-entry in-memory ring buffer (never persisted to disk by default).
#[derive(Debug, Clone)]
pub struct QueryLog {
    ring: Arc<RwLock<VecDeque<QueryEvent>>>,
    paused: Arc<AtomicBool>,
    seq: Arc<AtomicU64>,
    tx: broadcast::Sender<QueryEvent>,
}

impl Default for QueryLog {
    fn default() -> Self {
        Self::new()
    }
}

impl QueryLog {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(256);
        Self {
            ring: Arc::new(RwLock::new(VecDeque::with_capacity(MAX_RING_ENTRIES))),
            paused: Arc::new(AtomicBool::new(false)),
            seq: Arc::new(AtomicU64::new(0)),
            tx,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn push(
        &self,
        domain: String,
        qtype: u16,
        action: QueryAction,
        rule_name: Option<String>,
        upstream_id: String,
        latency_ms: f64,
        ok: bool,
    ) {
        if self.paused.load(Ordering::Relaxed) {
            return;
        }
        let event = QueryEvent {
            seq: self.seq.fetch_add(1, Ordering::Relaxed) + 1,
            timestamp: Utc::now(),
            domain,
            qtype,
            action,
            rule_name,
            upstream_id,
            latency_ms: (latency_ms * 10.0).round() / 10.0,
            ok,
        };
        {
            let mut guard = self.ring.write();
            if guard.len() >= MAX_RING_ENTRIES {
                guard.pop_front();
            }
            guard.push_back(event.clone());
        }
        let _ = self.tx.send(event);
    }

    pub fn snapshot(&self, limit: usize) -> Vec<QueryEvent> {
        let guard = self.ring.read();
        let take = limit.min(guard.len());
        guard.iter().rev().take(take).cloned().collect()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<QueryEvent> {
        self.tx.subscribe()
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    pub fn clear(&self) {
        self.ring.write().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_caps_at_500_entries() {
        let log = QueryLog::new();
        for i in 0..650 {
            log.push(
                format!("host{i}.example.com"),
                1,
                QueryAction::DefaultRouted,
                None,
                "cloudflare".to_string(),
                12.3,
                true,
            );
        }
        let all = log.snapshot(1000);
        assert_eq!(all.len(), MAX_RING_ENTRIES);
        assert_eq!(all[0].seq, 650);
    }
}
