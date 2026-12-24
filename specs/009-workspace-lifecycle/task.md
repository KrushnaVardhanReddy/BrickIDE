# Tasks 009: Workspace Lifecycle and File Watching

**Spec:** [`specs/009-workspace-lifecycle/spec.md`](./spec.md)

## 1. Core commands + watcher (TDD)
- [ ] **Red**: `crates/brick-core/tests/host_tests.rs` — `core.set_workspace` /
      `core.workspace_info` / `core.open_workspace_folder` semantics (invalid targets,
      same-path no-op, out-of-root buffer closing, event payloads); watcher fixture
      writes create/modify/delete files and asserts `workspace:file_created|changed|deleted`
      and `buffer:stale` within a bounded wait; noise-dir events suppressed.
- [ ] **Green**: implement host watcher (`notify` dependency), root swap with watcher
      restart, and buffer staleness emission.

## 2. Shell routes + chrome (TDD)
- [ ] **Red**: bridge tests — `/workspace/open` modal fragment + POST route dispatches
      `core.open_workspace_folder`; status bar fragment contains the workspace path.
- [ ] **Green**: implement routes, modal, File menu "Open Folder…" entry, status bar path
      in `src-tauri`.

## 3. Real E2E, Review, Ship
- [ ] `make check` green; IPC-level check that explorer brick (already
      `workspace:*`-subscribed) re-renders after a watcher-driven change event.
- [ ] Read-only AI review on the diff; fix critical/high findings.
- [ ] Update this checklist, commit, and push.
