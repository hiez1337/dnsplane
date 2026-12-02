pub mod bootstrap;
pub mod browser_audit;
pub mod doh;
pub mod e2e;

pub use bootstrap::BootstrapResolver;
pub use browser_audit::{
    BrowserDnsFinding, BrowserDnsMode, BrowserPolicyAction, apply_browser_policy,
    audit_installed_browsers, validate_browser_policy,
};
pub use doh::{DohClient, DohQueryOutcome, query_doh_raw};
pub use e2e::{
    AvailabilityEntry, AvailabilityMatrix, CaptivePortalStatus, DeepDomainResult, DeepProbeReport,
    DomainVerdict, ProbeGoal, ResolverStatus, check_captive_portal, resolve_candidate_doh_ips,
    run_availability_matrix, run_deep_probe,
};
