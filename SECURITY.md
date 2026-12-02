# Security Policy

## Threat Model & Principals

DNSPlane manages Windows DNS, encrypted DoH templates, NRPT policies, browser Secure DNS policies, and an optional local Split-DNS proxy. Its security model separates four principals:

1. **Standard-user Desktop UI & CLI (`dnsplane.exe`)** — runs unprivileged in the interactive user session. It reads network/adapter status, manages user settings and resolver lists, runs diagnostics, and requests privileged mutations only through explicit user actions.
2. **One-shot elevated helper (`dnsplane.exe --internal-apply <plan> --result <result>`)** — spawned on demand via Windows UAC (`ShellExecuteW` with `"runas"`) in `crates/dnsplane-win/src/elevation.rs` when applying OS DNS/DoH, NRPT, or `HKLM` browser policies without the background service.
3. **Optional Windows Service (`DNSPlaneService`, `dnsplane.exe --service`)** — runs as `LocalSystem` (implemented in `crates/dnsplane-win/src/service.rs`) to host the local Split-DNS proxy on port 53 and apply DNS changes without repeated UAC prompts.
4. **Remote network endpoints** — user-selected DoH/DoT upstreams and `https://github.com/hiez1337/dnsplane/` (contacted only for user-initiated catalog sync or update checks).

## Trust Boundaries & Enforcement

### Named-Pipe IPC & Loopback Listener (`crates/dnsplane-win/src/pipe_ipc.rs`, `crates/dnsplane-proxy/`)

- `DNSPlaneService` exposes a single local named pipe: `\\.\pipe\dnsplane-svc-v1`.
- Remote SMB/network clients are explicitly rejected (`reject_remote_clients(true)`).
- Access is locked with an explicit SDDL DACL: `D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;IU)` (`LocalSystem`, `Administrators`, and local `Interactive` desktop sessions only).
- IPC payloads are deserialized into strongly typed `ServiceCommand` variants (`serde` JSON); the service does not accept arbitrary shell commands or raw registry paths.
- The Split-DNS proxy binds strictly to loopback addresses (`127.0.0.53`, `127.0.0.1`, `::1`) and never listens on LAN/WAN interfaces.

### Registry & OS Mutation Boundary (`crates/dnsplane-win/`, `crates/dnsplane-probe/`)

- Privileged registry writes are scoped to Windows `Dnscache` DoH keys (`HKLM\SYSTEM\CurrentControlSet\Services\Dnscache`), adapter DNS settings, Windows NRPT policy keys, and explicit browser Secure DNS policy keys under `HKLM\Software\Policies`.
- Before mutating adapter DNS or NRPT state, DNSPlane snapshots existing configuration so users can restore or run Panic DHCP Reset without disrupting active VPN routes.

### SHA-256 Self-Updater Trust Model (`crates/dnsplane-core/src/update_check.rs`, `apps/desktop/src-tauri/src/updater.rs`)

- Release metadata, browser links, and download URLs are validated to require `https://` under `https://github.com/hiez1337/dnsplane/` (no arbitrary redirect/host downloads).
- Release archive downloads are capped (`100 MiB`), verified against `SHA256SUMS.txt` using SHA-256 before staging, and extracted against a strict filename allowlist (`dnsplane.exe`, `README.md`, `README.en.md`, `LICENSE`) to prevent Zip Slip or unexpected file drops.
- Binary replacement elevates via UAC only when the target directory is not writable by the current user or when `DNSPlaneService` must be stopped and restarted.
- Portable binaries are currently not Authenticode-signed; integrity relies on HTTPS transport and `SHA256SUMS.txt` verification.

### Zero-Telemetry & Privacy Invariant

- DNSPlane collects **zero telemetry**, analytics, or crash reports and makes no background network requests on startup.
- The Split-DNS query log is strictly **RAM-only** (capped at 500 entries in memory), with instant pause and clear controls; DNS queries are never written to disk.

## In-Scope Security Findings

We treat the following as valid security vulnerabilities:

- Privilege escalation across the standard-user UI / named-pipe / UAC helper / `LocalSystem` service boundary (e.g., arbitrary command execution, argument injection, or arbitrary file/registry write).
- Remote network access to `\\.\pipe\dnsplane-svc-v1` or exposure of the Split-DNS proxy beyond loopback.
- Self-updater integrity bypasses: URL validation bypass, SHA-256 verification bypass, Zip Slip / path traversal during staging, or unsafe temp-file/script hijacking during elevated update swap.
- Unintended corruption or bypass of input validation when applying Windows DNS, DoH, NRPT, or browser policies.

## Intended Non-Vulnerabilities

The following are outside DNSPlane's threat model and are **not** security vulnerabilities:

- An already-elevated local Administrator modifying Windows DNS/registry keys, stopping `DNSPlaneService`, or replacing `dnsplane.exe`.
- A local interactive desktop user invoking supported DNS/Split-DNS operations through `DNSPlaneService` (this is the service's intended purpose).
- Configured DNS providers observing queries routed to them, including third-party SNI proxy profiles explicitly labeled with trust tiers in `catalog/resolvers.v1.json`.
- Windows Defender SmartScreen warnings resulting from unsigned portable releases.

## Reporting a Vulnerability

Please **do not** report security vulnerabilities in public GitHub issues or pull requests.

1. Use **GitHub Private Vulnerability Reporting** under the repository's **Security -> Advisories** tab (`https://github.com/hiez1337/dnsplane/security/advisories/new`).
2. Include the affected DNSPlane version, Windows version/build, reproduction steps or proof-of-concept, and estimated security impact.
3. Expect an initial acknowledgement within 7 days and coordinated disclosure once a fix is ready.
