# Phase 3 — Contributor DX

**Goal:** Make building, testing, and iterating on community Bricks effortless for contributors across all three extension tiers.

## Key Deliverables
- **Brick Scaffolding (`brick new <name>` / `cargo-generate` Template)**:
  - Release an official `cargo-generate` Brick template and CLI scaffolding (`brick new <name>`) to generate a working `brick.toml`, starter `brick-sdk` Rust/WASM or UI-only layout, and tests in seconds.
- **SDK Documentation & Guides**:
  - Publish comprehensive `brick-sdk` API documentation, `brick.toml` capability reference, HTMX + Alpine.js UI slot recipes, and Tier 1/2/3 walkthroughs.
- **Hot-Reload Workflow**:
  - Editing `ui/index.html` or rebuilding `plugin.wasm` automatically refreshes the target UI slot without restarting BrickIDE.
- **Community Onboarding**:
  - Curate and launch "Good First Issue" Brick bounties to seed community-built panels, themes, linters, and sidecar integrations.
