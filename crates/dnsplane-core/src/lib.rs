pub mod catalog;
pub mod catalog_sync;
pub mod model;
pub mod personal_doh;
pub mod rules;
pub mod store;
pub mod update_check;
pub mod wire;

pub use catalog::{
    BUILTIN_CATALOG_VERSION, builtin_catalog, builtin_rule_packs, excluded_sinkhole_ips,
};
pub use model::*;
pub use personal_doh::{PersonalProvider, build_personal_resolver};
pub use rules::{MatchDecision, RuleMatcher, is_local_or_lan_domain};
pub use store::ConfigStore;
pub use update_check::{ReleaseUpdateInfo, check_github_release, validate_release_url};
