# Phase 2 — `@official/essentials` Pack

**Goal:** Ship the standard suite of core IDE features as completely optional, removable, and swappable Bricks built exclusively against the public `brick-sdk`.

## Scope & Bricks Included
Every feature in `@official/essentials` runs with the exact same privileges and interfaces as community Bricks:
- **File Explorer** (`@official/file-explorer`): Workspace file tree rendered in `LeftSidebar`, reacting to `workspace:*` events on the Event Bus.
- **Terminal** (`@official/terminal`): Sidecar-backed PTY bridged via JSON-RPC over stdio and mounted in `BottomPanel` (e.g., via self-contained `xterm.js` JS island).
- **Search**: Workspace search / finder integrated with buffer and workspace navigation commands.
- **LSP Client**: Sidecar Language Server Protocol bridge emitting diagnostics, hover, and completion updates over the Event & Command Bus.
- **Starter AI Chat**: AI coding assistant Brick communicating with workspace buffers and files solely via `brick-sdk` commands and Event Bus messages (e.g., emitting `"workspace:file_created"`).

## Key Goals & Constraints
- **One-Command Onboarding**: Users starting with the pure `brick` core can install the full starter pack via `brick install @official/essentials` (or via the welcome prompt) into `~/.brick/plugins/`.
- **Total Swap Freedom**: Any official Brick can be removed and replaced (`brick remove @official/file-explorer` → `brick install @community/vim-tree`) with zero leftover bloat or special-cased core hooks.
- **Strict Decoupling**: Essentials Bricks communicate only through the Event & Command Bus and declare explicit capabilities in `brick.toml`.
