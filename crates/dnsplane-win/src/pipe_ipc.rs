use crate::switcher::{ApplyOutcome, ApplyRequest};
use anyhow::{Context, Result, bail};
use dnsplane_core::model::{ResolverProfile, SplitDnsRule};
use dnsplane_proxy::{ProxyStats, QueryEvent};
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};

pub const PIPE_NAME: &str = r"\\.\pipe\dnsplane-svc-v1";

/// SDDL restricting Named Pipe strictly to Local System (SY), Administrators (BA),
/// and local Interactive desktop sessions (IU). Combined with `reject_remote_clients(true)`.
pub const PIPE_SDDL: &str = "D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;IU)";

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "kebab-case")]
pub enum ServiceCommand {
    Ping,
    GetProxyStatus,
    GetQueryLog { limit: usize },
    ClearQueryLog,
    SetQueryLogPaused { paused: bool },
    ApplyOsProfile { request: ApplyRequest },
    StartSplitProxy {
        resolvers: Vec<ResolverProfile>,
        rules: Vec<SplitDnsRule>,
        default_upstream_id: String,
        fallback_upstream_ids: Vec<String>,
        bypass_lan: bool,
    },
    StopSplitProxy,
    CleanNrpt,
    PanicReset,
    RestoreBackup { backup_id: String, restore_nrpt: bool },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ServiceResponse {
    Pong { version: String },
    ProxyStatus { stats: Option<ProxyStats> },
    QueryLog { events: Vec<QueryEvent>, paused: bool },
    ApplyResult { outcome: ApplyOutcome },
    NrptCleaned { removed: usize },
    Ok { message: String },
    Error { message: String },
}

/// Creates a Named Pipe server instance locked down with SDDL DACL and `reject_remote_clients(true)`.
pub fn create_secure_pipe_server(first_instance: bool) -> Result<NamedPipeServer> {
    let sddl_w: Vec<u16> = OsStr::new(PIPE_SDDL)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl_w.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || sd.is_null() {
        bail!("ConvertStringSecurityDescriptorToSecurityDescriptorW failed");
    }

    let mut sa = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd,
        bInheritHandle: 0,
    };

    let res = unsafe {
        ServerOptions::new()
            .first_pipe_instance(first_instance)
            .reject_remote_clients(true)
            .max_instances(16)
            .create_with_security_attributes_raw(PIPE_NAME, &mut sa as *mut _ as *mut _)
    };

    unsafe {
        LocalFree(sd);
    }

    res.with_context(|| format!("failed to create secure named pipe {PIPE_NAME}"))
}

pub fn is_service_pipe_reachable() -> bool {
    ClientOptions::new().open(PIPE_NAME).is_ok()
}

pub async fn send_service_command(cmd: &ServiceCommand) -> Result<ServiceResponse> {
    let mut client = ClientOptions::new()
        .open(PIPE_NAME)
        .context("DNSPlane background service is not running")?;

    let mut payload = serde_json::to_string(cmd)?;
    payload.push('\n');
    client.write_all(payload.as_bytes()).await?;
    client.flush().await?;

    let mut reader = BufReader::new(client);
    let mut line = String::new();
    reader.read_line(&mut line).await?;
    if line.trim().is_empty() {
        bail!("empty response from DNSPlane service");
    }
    let resp: ServiceResponse = serde_json::from_str(&line)?;
    Ok(resp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_command_and_response_roundtrip_serde() {
        let cmd = ServiceCommand::GetQueryLog { limit: 100 };
        let j = serde_json::to_string(&cmd).unwrap();
        let back: ServiceCommand = serde_json::from_str(&j).unwrap();
        assert!(matches!(back, ServiceCommand::GetQueryLog { limit: 100 }));

        let resp = ServiceResponse::Pong {
            version: "1.0.0".to_string(),
        };
        let rj = serde_json::to_string(&resp).unwrap();
        let rback: ServiceResponse = serde_json::from_str(&rj).unwrap();
        assert!(matches!(rback, ServiceResponse::Pong { .. }));
    }
}
