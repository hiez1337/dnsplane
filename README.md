# 🌐 DNSPlane

<div align="center">
  <img src="apps/desktop/src-tauri/icons/128x128.png" width="68" height="68" alt="DNSPlane icon" />

  <p><strong>Encrypted DoH switcher, Split-DNS proxy, and end-to-end network diagnostics for Windows 10 &amp; 11.</strong></p>

  <img src="docs/screenshots/workspace.png" width="100%" alt="DNSPlane Workspace Overview (Dark Theme, Demo Data)" />

  <br />
  <br />

  [![Download](https://img.shields.io/badge/Download-Windows_x64_ZIP-1b4ed8?logo=windows11&logoColor=white)](https://github.com/hiez1337/dnsplane/releases/latest)
  [![Release](https://img.shields.io/github/v/release/hiez1337/dnsplane?label=Release&color=346bf1)](https://github.com/hiez1337/dnsplane/releases/latest)
  [![Tauri](https://img.shields.io/badge/Tauri-2.5-24C8DB?logo=tauri&logoColor=white)](https://v2.tauri.app/)
  [![React](https://img.shields.io/badge/React-19.1-61DAFB?logo=react&logoColor=black)](https://react.dev/)
  [![Rust](https://img.shields.io/badge/Rust-Edition_2024-DEA584?logo=rust&logoColor=black)](https://www.rust-lang.org/)
  [![Windows CI](https://github.com/hiez1337/dnsplane/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/hiez1337/dnsplane/actions/workflows/ci.yml)
  [![License](https://img.shields.io/badge/License-MIT-555.svg)](LICENSE)

  <br />

  **🇬🇧 English** · [🇷🇺 Русский](README.ru.md) · [📋 Resolver Catalog](catalog/resolvers.v1.json) · [📦 Latest Release](https://github.com/hiez1337/dnsplane/releases/latest)
</div>

---

## 📖 Overview

**DNSPlane** is a lightweight desktop app and CLI utility for configuring encrypted **DNS over HTTPS (DoH)** on Windows without background bloat.

- **Windows 11 Native DoH:** Writes `DohFlags` and encrypted templates directly to Windows adapters—once applied, you can exit the app completely.
- **Split-DNS Local Proxy:** Optional local Windows Service (`127.0.0.53:53` / `127.0.0.1` / `::1`) for domain-level routing, `AAAA` suppression, `HTTPS`/`SVCB` (QUIC) stripping, and Windows 10 support.
- **35 Curated Offline Resolvers + Personal Endpoints:** Built-in catalog with trust-tier labels, parallel latency testing, and custom **NextDNS**, **AdGuard Private**, and **Control D** support.
- **End-to-End Diagnostics:** Verifies the full **DoH → IP → strict TLS SNI → HTTP** path, audits browser Secure DNS settings (Chrome, Edge, Yandex Browser, Brave, Vivaldi, Opera / GX, Chromium, Firefox, Zen), and checks Wi-Fi Captive Portals.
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

> Press **Ctrl+K** anywhere in the app to jump between views, switch resolvers, run probes, or reset to DHCP.

---

## 🏗️ Workspace Architecture

```text
dnsplane/
├── catalog/
│   └── resolvers.v1.json       # 35 curated offline DoH/DoT profiles + trust tiers
├── crates/
│   ├── dnsplane-core/          # Catalog schema, settings, split-DNS rules, validation
│   ├── dnsplane-probe/         # Parallel DoH latency matrix & E2E DNS -> TLS -> HTTP probe
│   ├── dnsplane-proxy/         # Local encrypted Split-DNS proxy & RAM-only ring-buffer log
│   └── dnsplane-win/           # Windows adapters, Native DoH registry, NRPT, NCSI & Service IPC
└── apps/desktop/
    ├── src/                    # React 19 + TypeScript + Tailwind CSS v4 + Lucide icons
    └── src-tauri/              # Tauri 2 desktop host, tray icon & Clap CLI entrypoint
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

### Portable Release
1. Download the `windows-x64` ZIP archive and `SHA256SUMS.txt` from the [Latest Release](https://github.com/hiez1337/dnsplane/releases/latest).
2. Extract the archive and run `dnsplane.exe`.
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
cargo build --release --locked -p dnsplane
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
