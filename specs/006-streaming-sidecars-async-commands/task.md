# Tasks 006: Sidecar Notifications and Async Command Completion

**Spec:** [`specs/006-streaming-sidecars-async-commands/spec.md`](./spec.md)

## 1. Sidecar notifications (TDD)
- [ ] **Red**: `crates/brick-core/tests/sidecar_tests.rs` — real sidecar fixture sends
      `brick/event` + `brick/log` notifications; assert bus events appear with the brick
      id as source; capability denial emits `brick:error`; malformed lines are ignored;
      overflow of the notification queue emits `brick:error` and keeps responses flowing.
- [ ] **Green**: implement notification parsing on the reader thread + bounded queue.

## 2. Async command completion (TDD)
- [ ] **Red**: `bus_tests.rs` + `host_tests.rs` — `dispatch_command_async` returns a
      request id, publishes `command:accepted`; completion/progress publishes resolve
      pending entries; duplicate completion ignored; timeout expiry publishes the
      timeout completion.
- [ ] **Green**: implement pending-request registry + events on the bus/host.

## 3. Sidecar async bridge (TDD)
- [ ] **Red**: sidecar fixture accepts `brick/on_command` for a long command, then calls
      host `command/progress` + `command/complete`; assert progress/completed events and
      pending registry cleanup.
- [ ] **Green**: implement `command/progress` / `command/complete` host-call handlers
      in the sidecar transport.

## 4. Shell route + example brick (TDD + E2E)
- [ ] **Red**: bridge tests — `POST /commands-async/<cmd>` returns accepted fragment;
      mini-terminal fragment contains the `terminal:output` subscription wiring.
- [ ] **Green**: implement route; update `bricks/mini-terminal/server.py` streaming demo
      and rebuild its assets (no `.wasm` involved; Tier 3 only).

## 5. Real E2E, Review, Ship
- [ ] `make check` green (incl. sidecar process lifecycle cleanup).
- [ ] Read-only AI review on the diff; fix critical/high findings.
- [ ] Update this checklist, commit, and push.
