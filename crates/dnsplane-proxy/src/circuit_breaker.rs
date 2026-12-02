use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
struct UpstreamState {
    consecutive_failures: u32,
    open_until: Option<Instant>,
}

/// Prevents 30-second stall cascades by temporarily skipping unhealthy upstreams for 30s
/// after 2 consecutive failures while probing again once cooldown expires.
#[derive(Debug, Clone)]
pub struct UpstreamCircuitBreaker {
    cooldown: Duration,
    threshold: u32,
    states: Arc<Mutex<HashMap<String, UpstreamState>>>,
}

impl UpstreamCircuitBreaker {
    pub fn new(threshold: u32, cooldown: Duration) -> Self {
        Self {
            cooldown,
            threshold: threshold.max(1),
            states: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn is_open(&self, resolver_id: &str) -> bool {
        let mut guard = self.states.lock();
        if let Some(st) = guard.get_mut(resolver_id)
            && let Some(until) = st.open_until
        {
            if until > Instant::now() {
                return true;
            }
            // Half-open recovery
            st.open_until = None;
            st.consecutive_failures = 0;
        }
        false
    }

    pub fn record_success(&self, resolver_id: &str) {
        self.states.lock().remove(resolver_id);
    }

    pub fn record_failure(&self, resolver_id: &str) {
        let mut guard = self.states.lock();
        let st = guard
            .entry(resolver_id.to_string())
            .or_insert(UpstreamState {
                consecutive_failures: 0,
                open_until: None,
            });
        st.consecutive_failures += 1;
        if st.consecutive_failures >= self.threshold {
            st.open_until = Some(Instant::now() + self.cooldown);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_after_threshold_and_closes_on_success() {
        let cb = UpstreamCircuitBreaker::new(2, Duration::from_secs(30));
        assert!(!cb.is_open("r1"));
        cb.record_failure("r1");
        assert!(!cb.is_open("r1"));
        cb.record_failure("r1");
        assert!(cb.is_open("r1"));
        cb.record_success("r1");
        assert!(!cb.is_open("r1"));
    }
}
