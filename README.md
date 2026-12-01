# DNSPlane

**Native Windows 10/11 Encrypted DNS (IPv4 + IPv6 DoH), Optional Split-DNS Proxy, and Network Diagnostics — in a single ~9.7 MB Rust binary.**

[Русская версия (README.ru.md)](README.ru.md) · [Resolver Catalog](catalog/resolvers.v1.json) · [MIT License](LICENSE)

---

## Why DNSPlane?

Most Windows DNS switchers rely on legacy `wmic.exe` scripts, spawn heavyweight Electron runtimes, break when VPN TUN adapters are active, silently leak IPv6 DNS, or leave dead `127.0.0.1:53` entries after a reboot.

**DNSPlane** is engineered from first principles in **Rust + Tauri v2 (WebView2)** around a **hybrid zero-bloat architecture**:

1. **Portable OS Native DoH (Default — Zero Background Process)**
   Directly configures Windows 11 native DNS-over-HTTPS (`DohWellKnownServers` + per-interface `DohInterfaceSettings` `DohFlags = 9` Encrypted Only / `1` Auto) for both **IPv4 and IPv6** without running any background daemon.
2. **Optional 1-Click Windows Service (`DNSPlaneService`) + Split-DNS**
   Need per-domain routing (e.g., route AI/Dev domains through a Smart-DNS while keeping banking and general traffic on clean Cloudflare/Google/domestic DNS) or zero-UAC profile switching? Install the built-in Windows Service (`dnsplane.exe --service`):
   - Hardened Named Pipe IPC (`\\.\pipe\dnsplane-svc-v1`) with strict SDDL ACL & remote-client rejection.
   - Local encrypted Split-DNS proxy bound strictly to `127.0.0.53..55:53` (never `0.0.0.0:53`, zero conflicts with WSL2/Docker/ICS).
   - Automatic `AAAA` suppression (prevents ISP IPv6 leaks on IPv4-only relays) & `HTTPS`/`SVCB` (Type 64/65) stripping (prevents QUIC UDP/443 bypassing TCP SNI proxies).
   - Automatic LAN / Active Directory / NCSI bypass (`.local`, `.lan`, `.corp`, `.home.arpa`, `msftconnecttest.com`).
   - `1.5s` fast failover + `30s` circuit breaker, bounded `4,096`-entry TTL cache, and bounded `500`-entry RAM-only query log ring buffer.
   - SCM auto-recovery (`1s` / `3s` / `5s`) + graceful shutdown DNS auto-restore so a crash or reboot never breaks your internet.

---

## Key Features

- **35 Curated Live-Verified Resolvers** across 6 categories (**AI & Dev**, **Speed**, **Privacy**, **AdBlock & Security**, **Family Safe**, **Regional Clean**) with built-in offline geometric SVG provider icons and optional GitHub catalog sync.
- **Personal DoH Wizard**: First-class setup for **NextDNS** (Profile ID + Device Label), **AdGuard DNS Private**, **Control D Custom**, and any custom `https://` RFC 8484 endpoint.
- **Dynamic Bootstrap IP Refresh**: Automatically resolves fresh IPv4 endpoints over pinned DoH (`1.1.1.1` / `8.8.8.8` / `77.88.8.1`) before applying Smart-DNS providers that rotate IPs.
- **VPN-Aware & IPv6-Leak-Safe**: Detects active TUN/WireGuard/OpenVPN/sing-box adapters via Win32 `GetAdaptersAddresses`, preserves VPN routes during Panic Reset, and flags unencrypted IPv6 DNS leaks.
- **Real E2E Diagnostics**: Verifies the full path (`DoH -> Resolved IP -> Strict TLS SNI -> HTTP status`), audits Chromium/Firefox Secure DNS bypasses (read-only), and detects Wi-Fi Captive Portals via NCSI with 1-click **5-minute Pause**.
- **NRPT Policy Auditor & Atomic Backups**: Detects stale/sinkhole Windows NRPT (`DnsPolicyConfig`) rules and creates atomic JSON snapshots before every change.
- **Monochrome Keyboard-First Desktop UI + Full Native CLI**: Dark/Light/System themes, Russian & English localization, `Ctrl+K` Command Palette, Dry-Run preview, and full scriptable `--json` CLI in the exact same `dnsplane.exe` binary.

---

## Installation

### Portable ZIP (Recommended)

1. Download `dnsplane-v1.0.0-windows-x64.zip` from [GitHub Releases](https://github.com/hiez1337/dnsplane/releases).
2. Verify checksum against `SHA256SUMS.txt`.
3. Extract anywhere and run `dnsplane.exe` (no installer required; statically linked VC++ runtime).

### Scoop

```powershell
scoop install https://raw.githubusercontent.com/hiez1337/dnsplane/main/packaging/scoop/dnsplane.json
```

---

## CLI Quick Reference

`dnsplane.exe` launches the GUI when invoked with no arguments, and acts as a full native CLI when given a subcommand:

```powershell
# Inspect adapters, VPN state, IPv4+IPv6 DoH templates, IPv6 leak risk & NRPT
dnsplane status --json

# List all 35 built-in + custom resolvers
dnsplane list
dnsplane list --category ai-access

# Parallel HTTP/2 DoH latency benchmark across all resolvers
dnsplane check --timeout 3

# Deep E2E probe (DoH -> IP -> TLS SNI -> HTTP) for AI & Dev domains
dnsplane probe cloudflare --json

# Preview (Dry-Run) switching DNS & Win11 DoH without modifying the OS
dnsplane switch cloudflare --dry-run --json

# Apply a resolver profile (auto-elevates quietly via UAC or uses DNSPlaneService)
dnsplane switch cloudflare

# Panic Reset physical adapters back to DHCP (preserves active VPN routes)
dnsplane reset --dry-run
dnsplane reset

# Read-only browser Secure DNS bypass audit & Captive Portal check
dnsplane browser-audit --json
dnsplane captive-check --json

# Manage optional background Windows Service
dnsplane service status
dnsplane service install
dnsplane service uninstall
```

---

## Security & Trust Model

- **Zero Telemetry & Offline-First**: DNSPlane sends zero analytics. Query logs live strictly in a 500-entry RAM ring buffer and are never written to disk.
- **Explicit SNI-Proxy Disclosure**: Resolvers in the **AI & Dev** category (`GeoHide`, `MagicDNS`, `Malw`, `Comss`, `DNS-AI`) operate as third-party SNI proxies for specific geo-restricted AI endpoints. TLS remains end-to-end encrypted, but the operator observes SNI hostnames and client IP. DNSPlane clearly labels them as `3rd-Party SNI Proxy` and recommends scoping them via Split-DNS rules while routing banking/domestic domains directly.
- **No `wmic.exe`**: Uses Win32 `GetAdaptersAddresses`, `NotifyIpInterfaceChange`, `dnsapi.dll::DnsFlushResolverCache`, Registry `Dnscache` / `DnsPolicyConfig`, and `netsh` — fully compatible with Windows 11 24H2+.

---

## Building from Source

Prerequisites: Windows 10/11 x64, Rust stable (`1.92+`, MSVC toolchain), Node.js 22+, `pnpm`.

```powershell
# 1. Build frontend
cd apps/desktop
pnpm install
pnpm typecheck
pnpm test
pnpm build

# 2. Test & build Rust workspace + single executable
cd ../..
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --release -p dnsplane
# Output: target/release/dnsplane.exe
```

---

## Design Attribution

DNSPlane's monochrome, quiet, precision-tool visual aesthetic is inspired by **[T3 Code](https://github.com/pingdotgg/t3code)**.
DNSPlane is an independent open-source project with original code, architecture, branding, and iconography, and is **not affiliated with, endorsed by, or sponsored by Ping Labs or T3 Code**.
