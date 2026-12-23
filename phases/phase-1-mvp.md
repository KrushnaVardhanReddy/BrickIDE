# Phase 1 — Microkernel & SDK Proof-of-Concept (2-Week MVP)

**Goal:** Validate the BrickIDE microkernel architecture (`brick-core` + `brick-sdk`) with a fast, working vertical slice before building out full IDE features.

## 2-Week MVP Vertical Slice Plan

### Week 1: Bare Microkernel Shell
- **Tauri Desktop Window**: Minimal native shell hosting the editor workspace without Node.js/Webpack/Vite build pipelines.
- **Text Buffer Engine**: Basic text editing, state management, and undo/redo in `brick-core`.
- **Rust Event & Command Bus**: Decoupled pub/sub messaging layer (`EventBus`) for core and Brick communication.
- **First Dynamic UI Slot**: One `LeftSidebar` slot powered by **HTMX + Alpine.js** HTML fragments served from Rust.

### Week 2: Validate All 3 Extension Tiers
Prove that all three extension models plug cleanly into the same UI Slot Manager, Event Bus, and `brick.toml` permission system:
1. **Tier 1 — UI-Only Bricks** (HTML + HTMX + Alpine.js, zero compilation):
   - `@official/welcome-panel`
   - `@official/word-counter`
2. **Tier 2 — WASM Bricks** (`brick-sdk` → `.wasm`):
   - `@official/file-explorer`
   - `@official/todo-finder`
3. **Tier 3 — Sidecar Bricks** (JSON-RPC over stdio):
   - `@official/git-status-sidecar`
   - `@official/mini-terminal`

### Integration & Demo
- Wire up `brick install` to install Bricks into `~/.brick/plugins/` and snap them into UI slots.
- Record a 30-second vertical slice demo showing the microkernel and all three Brick tiers working together.

## Key Deliverables
- [x] `brick-core` (Text Buffer Engine, UI Slot Manager, Event & Command Bus, BrickHost)
- [x] `brick-sdk` trait contracts and `brick.toml` manifest/permission validation
- [ ] `src-tauri` minimal desktop shell + HTMX/Alpine.js vertical slice
- [ ] Minimal example Bricks across Tiers 1, 2, and 3
- Reference specification: [`specs/001-microkernel-core/spec.md`](../specs/001-microkernel-core/spec.md)
