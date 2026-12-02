# AGENTS.md

Concise engineering guardrails for working in the **DNSPlane** repository.

## Workspace Map

- `crates/dnsplane-core/` — Resolver catalog, settings store, split-DNS rules, backup models, and SHA-256 update staging.
- `crates/dnsplane-probe/` — Parallel DoH latency benchmark, E2E DoH/TLS/HTTP probes, captive portal check, and browser Secure DNS policy audit/apply.
- `crates/dnsplane-proxy/` — Local encrypted Split-DNS UDP/TCP proxy (`127.0.0.53` / `127.0.0.1` / `::1`) and RAM-only ring-buffer query log.
- `crates/dnsplane-win/` — Windows adapter inspection, Native DoH (`Dnscache`) registry, NRPT audit/cleanup, UAC helper, `DNSPlaneService` SCM lifecycle, and named-pipe IPC.
- `apps/desktop/src/` — React 19 + TypeScript + Tailwind CSS v4 UI (`src/lib/tauriApi.ts`, `src/i18n/messages.ts`).
- `apps/desktop/src-tauri/` — Tauri 2 desktop host, single-instance tray, in-app self-updater, and Clap CLI (`src/cli.rs`, `src/commands.rs`, `src/main.rs`).
- `catalog/resolvers.v1.json` — Offline curated DoH/DoT resolver catalog with trust tiers.
- `packaging/scoop/dnsplane.json` — Scoop manifest updated on release.
- `scripts/` — Local validation (`check.ps1`) and version sync (`bump-version.ps1`).

## Shell & Line-Ending Rules (Windows)

- Assume **Windows PowerShell 5.1**: never chain commands with `&&`; separate statements with `;` and check `$LASTEXITCODE`.
- Respect `.gitattributes`: keep source, YAML, TOML, JSON, Markdown, and `.ps1` files on **LF** line endings (UTF-8 without BOM); only `.bat`/`.cmd` use CRLF.
- Never write machine-specific or user-specific local paths into tracked files.

## Windows Host & Security Safety Invariants

- **Never mutate the real host in unit tests:** tests must never modify live Windows network adapters, `HKLM\SYSTEM\CurrentControlSet\Services\Dnscache`, NRPT policies, `HKLM\Software\Policies` browser keys, or install/stop/start `DNSPlaneService`. Isolate filesystem tests inside temporary directories.
- `.github/tests/service-restore.ps1` mutates real Windows service/backup state and must only run on disposable CI runners with `-DisposableMachine`.
- Keep raw `@tauri-apps/api/core` `invoke` calls confined to `apps/desktop/src/lib/tauriApi.ts`.
- Preserve zero-telemetry and RAM-only query-log invariants: never persist DNS queries to disk and never add background phone-home network requests.
- Keep `\\.\pipe\dnsplane-svc-v1` restricted to local clients (`reject_remote_clients(true)` + SDDL DACL) and keep the Split-DNS listener bound strictly to loopback.

## Hit Every Surface Checklist

When implementing or changing a user-facing feature, verify every applicable layer stays in sync:

1. **Core / OS logic** (`crates/dnsplane-*`) — pure logic and unit tests at the lowest crate layer.
2. **Tauri IPC** — command in `apps/desktop/src-tauri/src/commands.rs`, registered in `apps/desktop/src-tauri/src/main.rs`, and typed wrapper in `apps/desktop/src/lib/tauriApi.ts`.
3. **CLI** — matching subcommand/flag (`--json`, `--dry-run` where applicable) in `apps/desktop/src-tauri/src/cli.rs`.
4. **i18n** — update both Russian (`ru`) and English (`en`) keys in `apps/desktop/src/i18n/messages.ts` (parity is enforced by tests).
5. **Release surface** — run `.\scripts\bump-version.ps1 -Version X.Y.Z` so `Cargo.toml`, `apps/desktop/package.json`, and `apps/desktop/src-tauri/tauri.conf.json` match the `vX.Y.Z` tag and update `CHANGELOG.md` (`packaging/scoop/dnsplane.json` is synced automatically by `.github/workflows/release.yml` after publish).

## Verification Commands

Run the full local gate from the repository root:

```powershell
.\scripts\check.ps1
```

Or run each suite directly:

```powershell
# Frontend (from apps/desktop)
pnpm fmt:check; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
pnpm lint; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
pnpm knip; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
pnpm typecheck; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
pnpm test; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
pnpm build; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# Rust (from repository root)
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo clippy --workspace --all-targets --locked -- -D warnings; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo test --workspace --locked; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
```

## Documentation Discipline

- Keep documentation concise, accurate, and grounded in actual code paths; avoid duplicating implementation details across multiple docs.
