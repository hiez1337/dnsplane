pub mod bootstrap;
pub mod browser_audit;
pub mod doh;
pub mod dot;
pub mod e2e;

pub use bootstrap::BootstrapResolver;
pub use browser_audit::{BrowserDnsFinding, BrowserDnsMode, audit_installed_browsers};
pub use doh::{DohQueryOutcome, query_doh_raw};
pub use dot::{DotQueryOutcome, query_dot_raw};
pub use e2e::{
    AvailabilityEntry, AvailabilityMatrix, CaptivePortalStatus, DeepDomainResult, DeepProbeReport,
    DomainVerdict, ProbeGoal, ResolverStatus, check_captive_portal, run_availability_matrix,
    run_deep_probe,
};
