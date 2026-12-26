# ADR-008: One-Command Plugin Installation & Zero-Toolchain Auto-Bootstrap

- **Status:** Accepted
- **Date:** 2026-12-26
- **Related Specs:** [spec/05-transport-and-surface-contracts.md](../spec/05-transport-and-surface-contracts.md), [spec/06-code-api-and-harness-extensibility.md](../spec/06-code-api-and-harness-extensibility.md)

## Context
Although `engine/` is implemented in Rust for `<2 ms` hook latency, zero-GC real-time audio safety, and native cross-platform WASAPI/CoreAudio/PipeWire support, **end users MUST NOT need a Rust toolchain, `cargo build`, or manual daemon setup** to install Agent Orchestra. Installing the plugin should feel as effortless as any single-command marketplace plugin (`agy plugin install ...`).

## Decision
1. **Cross-Compiled Prebuilt Binaries via GitHub Releases:**
   - GitHub Actions release workflows cross-compile standalone (~2 MB) native binaries (`orchestra-hook` and `orchestra-daemon`) for:
     - `aarch64-apple-darwin` & `x86_64-apple-darwin` (macOS)
     - `x86_64-pc-windows-msvc` (Windows)
     - `x86_64-unknown-linux-gnu` & `aarch64-unknown-linux-gnu` (Linux)
2. **First-Run Auto-Bootstrap Shim (`PLUGIN_ROOT` + `PLUGIN_DATA`):**
   - Each CLI/Antigravity plugin bundles a tiny cross-platform launcher (`bin/orchestra-hook.sh` / `.cmd`).
   - On the **first run only**, if `$PLUGIN_DATA/bin/orchestra-hook` is absent, the launcher downloads the matching platform binary from GitHub Releases (verifying SHA-256 checksum) and silently spawns `orchestra-daemon` in the background.
   - Every subsequent hook call executes the cached native binary directly in **`<2 ms`**.
3. **Root-Packaged Distribution Bundles:**
   - While the monorepo keeps `integrations/antigravity/` cleanly separated from `engine/` ([ADR-004](./ADR-004-pure-engine-vs-integrations-split.md)), the release pipeline packages a ready-to-install archive (and Marketplace bundle) with `plugin.json`, `hooks.json`, `mcp_config.json`, `harness.toml`, and the bootstrap shim directly at the bundle root so `agy plugin install` works in a single command.

## Alternatives Considered & Rejected
- **Requiring `cargo install` or `npm install -g` Before Plugin Install:** Adds friction and fails for non-Rust developers.
- **Bundling Node/Python Scripts Only:** Slower cold-start (`30–120 ms` per synchronous hook) and fragile OS audio driver dependencies.

## Consequences
- End users get true 1-command installation with zero external runtime dependencies.
- `integrations/antigravity/hooks.json` will point to the bundled relative shim (`./bin/orchestra-hook`) once release binaries ship in Phase 3.
