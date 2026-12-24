# Tasks 008: Official Editor Island Brick

**Spec:** [`specs/008-editor-island-brick/spec.md`](./spec.md)

## 1. Brick scaffold
- [ ] Create `bricks/editor-codemirror/` package (Tier 1, island flag, `sdk` field,
      `MainEditor` slot) with vendored CodeMirror bundle and mode set.
- [ ] Document the island contract in `docs/EXTENDING.md` (island = trusted asset,
      sanitization exemption, buffer sync rules).

## 2. Island runtime (TDD where testable)
- [ ] **Red**: bridge tests — brick loads into `MainEditor`, fragment contains the island
      bootstrap + bundle reference; unload restores the textarea fallback flag (assert
      via `/slots/main-editor` render and AppState fallback visibility state).
- [ ] **Green**: implement fragment, island bootstrap, typing/apply loop, activation
      sync, fallback toggle in `src-tauri/ui/index.html`.

## 3. Shell fallback semantics
- [ ] Textarea hidden iff `MainEditor` slot non-empty; state survives load/unload of the
      island brick (bridge test asserts buffer content preserved).

## 4. Real E2E, Review, Ship
- [ ] `make check` green; `cargo build -p brick-ide` includes the vendored bundle.
- [ ] Read-only AI review on the diff; fix critical/high findings.
- [ ] Update this checklist, commit, and push.
