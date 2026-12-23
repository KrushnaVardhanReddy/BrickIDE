# BrickIDE Local Wiki

Welcome to the BrickIDE architecture & developer wiki.

## Core Architecture
- **Microkernel (`crates/brick-core`)**:
  - **Text Buffer Engine (`buffer.rs`)**: UTF-8 safe text editing, undo/redo, dirty tracking, and buffer lifecycle events.
  - **Event & Command Bus (`bus.rs`)**: Pub/sub messaging (`"prefix:*"`, `"*"`), command dispatch, capability enforcement, and re-entrant depth guard.
  - **UI Slot Manager (`slots.rs`)**: Priority-ordered slot mounting, active Brick switching, and HTMX + Alpine.js `HtmlFragment` rendering.
  - **Brick Host (`host.rs`)**: Manifest validation, `on_load` / `on_unload` lifecycle, and rollback on failure.
- **SDK (`crates/brick-sdk`)**:
  - `BrickExtension` & `BrickContext` traits, `BrickManifest` (`brick.toml`), `Capability`, `UiSlot`, and `BrickError`.

## Documentation & Specs
- [README.md](../README.md) — Vision, philosophy, and onboarding
- [ROADMAP.md](../ROADMAP.md) — 2-week MVP and long-term phases
- [docs/EXTENDING.md](../docs/EXTENDING.md) — 3-tier extension model (UI-only, WASM, Sidecar)
- [AGENTS.md](../AGENTS.md) — Spec-TDD-LocalAIReview workflow
- [specs/001-microkernel-core/spec.md](../specs/001-microkernel-core/spec.md) — Microkernel & SDK specification
