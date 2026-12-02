# 🌐 DNSPlane

<div align="center">
  <img src="apps/desktop/src-tauri/icons/128x128.png" width="68" height="68" alt="DNSPlane icon" />

  <p><strong>Encrypted DoH switcher, Split-DNS proxy, and end-to-end network diagnostics for Windows 10 &amp; 11.</strong></p>

  <img src="docs/screenshots/workspace.png" width="100%" alt="DNSPlane Workspace Overview (Dark Theme, Demo Data)" />

  <br />
  <br />

  [![Download](https://img.shields.io/badge/Download-Windows_x64_ZIP-1b4ed8?logo=windows11&logoColor=white)](https://github.com/hiez1337/dnsplane/releases/latest)
  [![Release](https://img.shields.io/github/v/release/hiez1337/dnsplane?label=Release&color=346bf1)](https://github.com/hiez1337/dnsplane/releases/latest)
  [![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://v2.tauri.app/)
  [![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](https://react.dev/)
  [![Rust](https://img.shields.io/badge/Rust-Edition_2024-DEA584?logo=rust&logoColor=black)](https://www.rust-lang.org/)
  [![Windows CI](https://github.com/hiez1337/dnsplane/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/hiez1337/dnsplane/actions/workflows/ci.yml)
  [![License](https://img.shields.io/badge/License-MIT-555.svg)](LICENSE)

  <br />

  [🇷🇺 Русский](README.md) · **🇬🇧 English** · [📝 Changelog](CHANGELOG.md) · [📋 Resolver Catalog](catalog/resolvers.v1.json) · [📦 Latest Release](https://github.com/hiez1337/dnsplane/releases/latest)
</div>

---

## 📖 Overview

**DNSPlane** is a lightweight desktop app and CLI utility for configuring encrypted **DNS over HTTPS (DoH)** on Windows without background bloat.

- **Windows 11 Native DoH:** Writes `DohFlags` and encrypted templates directly to Windows adapters. Closing the window exits `DNSPlane` and all `WebView2` processes completely by default while Windows DoH keeps working.
- **Optional System Tray & Single-Instance:** Toggle minimize-to-tray in *Settings* (high-contrast tray icon plus automatic cleanup of stale duplicate entries under `HKCU\Control Panel\NotifyIconSettings`). Relaunching `dnsplane.exe` focuses the existing window, and window size/position persist across restarts.
- **Split-DNS Local Proxy:** Optional local Windows Service (`127.0.0.53:53` / `127.0.0.1` / `::1`) for domain-level routing, `AAAA` suppression, `HTTPS`/`SVCB` (QUIC) stripping, and Windows 10 support.
- **35 Curated Offline Resolvers + Personal Endpoints:** Built-in catalog with trust-tier labels, parallel latency testing, and custom **NextDNS**, **AdGuard Private**, and **Control D** support.
- **End-to-End Diagnostics & Browser Policies:** Verifies the full **DoH → IP → strict TLS SNI → HTTP** path and Captive Portals, audits installed browsers, and manages `HKLM\Software\Policies` Secure DNS policies via quiet UAC (*Apply DoH*, *Follow Windows*, *Reset policy* for Chrome, Edge, Yandex Browser, Brave, Vivaldi, Chromium, Firefox; audit for Opera / GX and Zen).
- **In-App Self-Updater:** Checks GitHub Releases, renders structured release notes, streams downloads with a progress bar, verifies `SHA-256` against `SHA256SUMS.txt`, and swaps/relaunches `dnsplane.exe` automatically.
- **Safety First:** Full **Dry-Run Preview** before applying, automatic snapshots of adapter DNS & Windows **NRPT** policies, **5-minute Captive Portal pause**, and one-click **Panic DHCP Reset** that preserves active VPN routes.

<details>
<summary>🖼️ More screenshots — Light theme catalog, Split-DNS routing, and E2E diagnostics</summary>

<br />

**Resolver Catalog (Light Theme, Demo Data)**
![DNSPlane Resolver Catalog in Light Theme](docs/screenshots/catalog.png)

**Split-DNS Routing & RAM-Only Query Log**
![DNSPlane Split-DNS View](docs/screenshots/split-dns.png)

**End-to-End DoH → TLS → HTTP Diagnostics**
![DNSPlane Diagnostics View](docs/screenshots/diagnostics.png)

</details>

---

## ⚡ DNS Modes

| | OS Native DoH (Windows 11) | Split-DNS Proxy (Windows 10 & 11) |
| :--- | :--- | :--- |
| **Background process** | None required after applying | Optional local Windows Service |
| **Routing scope** | System-wide per-adapter DNS + `DohFlags = 9` / `1` | Per-domain rules + local LAN bypass |
| **Hardening** | Native Windows DoH template registration | Upstream DoH with `1.5s` failover, `AAAA` & `HTTPS`/`SVCB` filters |
| **VPN & IPv6** | Auto-targets active VPN adapter (or physical if off); Panic Reset preserves VPN; IPv6 leak audit | Needs local UDP/TCP access to `::1` on IPv6-enabled adapters |

> Shortcuts: press **Ctrl+K** anywhere for the command palette, or **Ctrl+Alt+A** to toggle dark/light theme immediately.

---

## 🏗️ Workspace Architecture

```text
dnsplane/
├── catalog/
│   └── resolvers.v1.json       # 35 curated offline DoH/DoT profiles + trust tiers
├── crates/
│   ├── dnsplane-core/          # Catalog, settings, split-DNS rules & SHA-256 update staging
│   ├── dnsplane-probe/         # Parallel DoH latency matrix, E2E probe & browser Secure DNS policy/audit
│   ├── dnsplane-proxy/         # Local encrypted Split-DNS proxy & RAM-only ring-buffer log
│   └── dnsplane-win/           # Windows adapters, Native DoH registry, NRPT, NCSI, UAC & Service IPC
└── apps/desktop/
    ├── src/                    # React 19 + TypeScript + Tailwind CSS v4 + bundled Inter font
    └── src-tauri/              # Tauri 2 host, single-instance, tray, self-updater & Clap CLI
```

---

## ⌨️ Command Line (CLI)

The portable `dnsplane.exe` binary includes a full CLI with `--json` output and `--dry-run` previews:

```powershell
.\dnsplane.exe status --json
.\dnsplane.exe switch cloudflare --dry-run --json
.\dnsplane.exe check --json
.\dnsplane.exe probe cloudflare --json
.\dnsplane.exe nrpt status --json
.\dnsplane.exe browser-audit --json
.\dnsplane.exe browser-dns chrome apply --resolver comss --json
.\dnsplane.exe browser-dns chrome follow-os --json
.\dnsplane.exe browser-dns chrome reset --json
.\dnsplane.exe captive-check --json
.\dnsplane.exe backups list --json
.\dnsplane.exe --help
```

---

## 🚀 Quick Start & Build

### Portable Release or Scoop
1. Download the `windows-x64` ZIP archive from the [Latest Release](https://github.com/hiez1337/dnsplane/releases/latest), or install via **Scoop**:
   ```powershell
   scoop install https://raw.githubusercontent.com/hiez1337/dnsplane/main/packaging/scoop/dnsplane.json
   ```
2. Keep `dnsplane.exe` in a constant folder — subsequent updates can be downloaded, verified, and applied in-place from *Settings → About* without losing taskbar tray pin state.
3. Open **Resolvers**, click **Dry-Run** (eye icon) to preview adapter changes, then click **Apply**.

### Build from Source
Requirements: **Rust (stable MSVC + Windows SDK)**, **Node.js 22+**, **pnpm**, and **Microsoft Edge WebView2**.

```powershell
cd apps/desktop
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
pnpm build

cd ../..
cargo test --workspace --locked
cargo build --release --locked -p dnsplane --features custom-protocol
```

---

## 🔒 Privacy & Attribution

- **RAM-only query log:** The Split-DNS proxy keeps at most **500 entries in memory**, with instant pause and clear controls—nothing is written to disk.
- **Provider trust transparency:** Your selected DNS provider receives routed queries. Some *AI & Dev* profiles act as **third-party SNI proxies**; review their trust badges before routing sensitive domains.
- **UI inspiration:** Monochrome layout and palette inspired by [T3 Code](https://github.com/pingdotgg/t3code) (independent project, not affiliated).

---

<div align="center">
  <sub>Licensed under the <a href="LICENSE">MIT License</a> · Built for Windows 10 &amp; 11</sub>
</div>
