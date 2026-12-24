# Phase 3 — Contributor DX
**Goal:** Make building, testing, and iterating on community Bricks effortless for contributors across all three extension tiers.

## Key Deliverables
- **`brick` CLI crate**: a thin `brick-cli` binary reusing `brick-core` loaders —
  `brick install/remove/list`, `brick load/unload`, `brick slot`, `brick new <name>`
  scaffolding, and `brick install @official/essentials` pack onboarding. The
  installer/registry plumbing already lives in `brick-core::loader`.
- **CI**: GitHub Actions running `make check` plus `cargo build -p brick-ide` on every
  PR (repo hygiene — untracked build artifacts — lands with the 003 ship).
- **Brick Scaffolding (`brick new <name>` / `cargo-generate` Template)**:
  working `brick.toml`, starter `brick-sdk` Rust/WASM or UI-only layout, and tests in
  seconds.
- **SDK Documentation & Guides**:
  comprehensive `brick-sdk` API docs, `brick.toml` capability reference, HTMX +
  Alpine.js UI slot recipes, and Tier 1/2/3 walkthroughs including the streaming
  notification and async-command protocols introduced in spec 006.
- **Hot-Reload Workflow**:
  editing `ui/index.html` or rebuilding `plugin.wasm` automatically refreshes the target
  UI slot without restarting BrickIDE.
- **Community Onboarding**:
  curated "Good First Issue" Brick bounties seeding community panels, themes, linters,
  and sidecar integrations.

Depends on: Phase 2B hardening (007) so community bricks load against a versioned,
sanitized contract.
