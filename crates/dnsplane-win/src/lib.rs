pub mod adapters;
pub mod doh;
pub mod elevation;
pub mod nrpt;
pub mod pipe_ipc;
pub mod service;
pub mod switcher;
pub mod validation;
pub mod watcher;

pub use adapters::{
    Ipv6LeakStatus, NetworkOverview, VpnSummary, WindowsVersionInfo, classify_adapter_is_vpn,
    classify_adapter_should_ignore, detect_ipv6_leak, inspect_network_overview,
    inspect_windows_version,
};
pub use doh::{DohStatusSummary, flush_dns_cache, inspect_doh_summary};
pub use elevation::{is_elevated, open_https_url_in_browser, run_elevated_apply_plan};
pub use nrpt::{NrptAuditReport, audit_nrpt_rules, clean_flagged_nrpt_rules, restore_nrpt_rules};
pub use pipe_ipc::{
    PIPE_NAME, ServiceCommand, ServiceResponse, is_service_pipe_reachable, send_service_command,
};
pub use service::{
    SERVICE_NAME, ServiceInstallStatus, install_service, query_service_status, run_windows_service,
    uninstall_service,
};
pub use switcher::{
    ApplyActionPlan, ApplyOutcome, ApplyRequest, execute_apply_request, execute_panic_reset,
    execute_restore_backup, execute_restore_backup_snapshot,
};
pub use watcher::{NetworkChangeHandle, start_network_watcher};
