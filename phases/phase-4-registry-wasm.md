# Phase 4 — Community Registry & WASM Sandboxing

**Goal:** Enable decentralized Brick and Distro sharing alongside production-grade WebAssembly sandboxing.

## Key Deliverables
- **Git-Backed JSON Brick & Distro Registry**:
  - Launch a lightweight, Git-backed JSON registry indexing community Bricks and curated `pack.toml` Distros (e.g., `@rust-distro/pack`, `@ai-swarm/pack`).
  - Support version resolution, discovery, and installation via `brick install` / `brick remove`.
- **WebAssembly (`wasmtime`) Runtime Sandboxing**:
  - Execute Tier 2 `.wasm` Bricks inside an isolated `wasmtime` sandbox with host functions bound to `brick-sdk` contracts.
  - Enforce `brick.toml` `[permissions]` capabilities (`fs:read`, `net:fetch`, `events:subscribe`, etc.) at the host-function boundary so untrusted Bricks cannot access undeclared resources.
- **Cross-Platform Distribution**:
  - Ensure compiled `.wasm` Bricks run identically across Linux, macOS, and Windows without platform-specific native builds.
