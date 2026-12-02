## Summary

<!-- Briefly describe what changed and why. -->

## Surfaces Touched

- [ ] Rust crates (`crates/dnsplane-*`)
- [ ] Tauri IPC commands (`apps/desktop/src-tauri/src/commands.rs`, `src/lib/tauriApi.ts`)
- [ ] CLI (`apps/desktop/src-tauri/src/cli.rs`)
- [ ] Frontend UI (`apps/desktop/src/**`)
- [ ] RU & EN i18n (`apps/desktop/src/i18n/messages.ts`)
- [ ] Windows DNS / NRPT / Service / Browser policies
- [ ] CI / packaging / docs

## Verification

- [ ] Frontend checks passed (`pnpm fmt:check`, `pnpm lint`, `pnpm knip`, `pnpm typecheck`, `pnpm test`, `pnpm build`)
- [ ] Rust checks passed (`cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`)
- [ ] Confirmed no tests mutate real host Windows DNS, NRPT, registry, or `DNSPlaneService`
