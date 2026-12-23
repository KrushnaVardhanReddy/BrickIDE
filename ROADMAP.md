# BrickIDE Roadmap

## 2-Week MVP ("Vertical Slice") Plan

Validate the microkernel architecture with a fast, working vertical slice before building out full features:

- **Week 1**: Bare Tauri window + text editor + Rust `EventBus` + 1 dynamic `LeftSidebar` UI slot (powered by HTMX + Alpine.js).
- **Week 2**: Validate all **3 extension tiers** with minimal examples:
  - **Tier 1 (UI-Only)**: `@official/welcome-panel`, `@official/word-counter`
  - **Tier 2 (WASM)**: `@official/file-explorer`, `@official/todo-finder`
  - **Tier 3 (Sidecar)**: `@official/git-status-sidecar`, `@official/mini-terminal`
  - Wire up `brick install` to snap them into UI slots and record a 30-second demo.

---

## Long-Term Open-Source Phases

1. **Phase 1 — Microkernel & SDK Proof-of-Concept**: Validate `brick-sdk`, `brick-core`, and the first dynamic UI slot.
2. **Phase 2 — `@official/essentials` Pack**: Ship File Explorer, Terminal, LSP client, and Starter AI Chat as removable Bricks.
3. **Phase 3 — Contributor DX**: Release a `cargo-generate` Brick template, SDK documentation, and "Good First Issue" Brick bounties.
4. **Phase 4 — Community Registry & WASM**: Launch a Git-backed JSON Brick/Distro registry and WebAssembly (`wasmtime`) runtime sandboxing.
