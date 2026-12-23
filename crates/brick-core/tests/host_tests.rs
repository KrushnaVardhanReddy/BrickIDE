use brick_core::host::BrickHost;
use brick_sdk::{
    BrickContext, BrickError, BrickEvent, BrickExtension, BrickManifest, Capability, HtmlFragment,
    TextEdit, UiSlot,
};
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

struct WordCounterBrick {
    observed_events: Arc<Mutex<Vec<String>>>,
    saved_files: Arc<Mutex<Vec<(String, String)>>>,
    last_word_count: Arc<Mutex<usize>>,
}

impl WordCounterBrick {
    fn new() -> Self {
        Self {
            observed_events: Arc::new(Mutex::new(Vec::new())),
            saved_files: Arc::new(Mutex::new(Vec::new())),
            last_word_count: Arc::new(Mutex::new(0)),
        }
    }
}

impl BrickExtension for WordCounterBrick {
    fn id(&self) -> &str {
        "@official/word-counter"
    }

    fn on_load(&self, ctx: &dyn BrickContext) -> Result<(), BrickError> {
        ctx.subscribe("buffer:*")?;
        ctx.register_command("word_counter.recount")?;
        Ok(())
    }

    fn on_event(&self, ctx: &dyn BrickContext, event: &BrickEvent) -> Result<(), BrickError> {
        self.observed_events
            .lock()
            .unwrap()
            .push(event.topic.clone());
        if event.topic == "buffer:changed" || event.topic == "buffer:opened" {
            if let Some(buf) = ctx.read_active_buffer()? {
                let count = buf.content.split_whitespace().count();
                *self.last_word_count.lock().unwrap() = count;
            }
        }
        Ok(())
    }

    fn on_file_saved(&self, path: &str, content: &str) {
        self.saved_files
            .lock()
            .unwrap()
            .push((path.to_string(), content.to_string()));
    }

    fn on_command(
        &self,
        ctx: &dyn BrickContext,
        command: &str,
        _payload: serde_json::Value,
    ) -> Result<serde_json::Value, BrickError> {
        if command == "word_counter.recount" {
            let count = ctx
                .read_active_buffer()?
                .map(|b| b.content.split_whitespace().count())
                .unwrap_or(0);
            *self.last_word_count.lock().unwrap() = count;
            return Ok(json!({ "words": count }));
        }
        Err(BrickError::NotFound(command.to_string()))
    }

    fn render_slot(
        &self,
        slot: UiSlot,
        _ctx: &dyn BrickContext,
    ) -> Result<Option<HtmlFragment>, BrickError> {
        if slot == UiSlot::LeftSidebar {
            let count = *self.last_word_count.lock().unwrap();
            Ok(Some(HtmlFragment::new(format!(
                "<div x-data=\"{{ words: {count} }}\">Words: {count}</div>"
            ))))
        } else {
            Ok(None)
        }
    }
}

#[test]
fn host_loads_wires_events_commands_slots_and_cleans_up_on_unload() {
    let host = BrickHost::new();
    let toml_str = r#"
[brick]
id = "@official/word-counter"
name = "Word Counter"
version = "0.1.0"
tier = "wasm"

[ui]
slot = "LeftSidebar"
title = "Word Counter"
priority = 10

[permissions]
capabilities = [
    "buffer:read",
    "events:subscribe",
    "commands:register",
    "ui:slot"
]
"#;

    let brick = Arc::new(WordCounterBrick::new());
    host.load_brick_from_toml(toml_str, Arc::clone(&brick) as Arc<dyn BrickExtension>)
        .unwrap();

    let buf_id = host.buffers().create_untitled("hello world").unwrap();
    assert_eq!(*brick.last_word_count.lock().unwrap(), 2);

    host.buffers()
        .apply_edit(
            buf_id,
            TextEdit::Insert {
                offset: 11,
                text: " brick".into(),
            },
        )
        .unwrap();
    assert_eq!(*brick.last_word_count.lock().unwrap(), 3);

    let html = host.slots().render_slot(UiSlot::LeftSidebar).unwrap();
    assert!(html.html().contains("Words: 3"));

    let cmd_res = host
        .bus()
        .dispatch_command("word_counter.recount", json!({}))
        .unwrap();
    assert_eq!(cmd_res, json!({ "words": 3 }));

    host.buffers()
        .save(buf_id, Some(PathBuf::from("/tmp/note.md")))
        .unwrap();
    assert_eq!(
        *brick.saved_files.lock().unwrap(),
        vec![("/tmp/note.md".to_string(), "hello world brick".to_string())]
    );

    host.unload_brick("@official/word-counter").unwrap();
    assert!(host.loaded_bricks().is_empty());
    assert!(host.slots().entries(UiSlot::LeftSidebar).is_empty());
    assert_eq!(host.bus().subscription_count(), 0);
    assert_eq!(host.bus().command_count(), 0);
}

struct UnauthorizedWriteBrick;

impl BrickExtension for UnauthorizedWriteBrick {
    fn id(&self) -> &str {
        "@test/unauthorized"
    }

    fn on_load(&self, ctx: &dyn BrickContext) -> Result<(), BrickError> {
        ctx.apply_buffer_edit(
            brick_sdk::BufferId::new(1),
            TextEdit::Insert {
                offset: 0,
                text: "hack".into(),
            },
        )?;
        Ok(())
    }
}

#[test]
fn host_enforces_capabilities_and_rolls_back_failed_load() {
    let host = BrickHost::new();
    let manifest = BrickManifest::from_toml(
        r#"
[brick]
id = "@test/unauthorized"
version = "0.1.0"
tier = "ui"

[permissions]
capabilities = ["buffer:read"]
"#,
    )
    .unwrap();

    let err = host
        .load_brick(manifest, Arc::new(UnauthorizedWriteBrick))
        .unwrap_err();
    assert_eq!(
        err,
        BrickError::PermissionDenied {
            brick_id: "@test/unauthorized".into(),
            capability: Capability::BufferWrite,
        }
    );
    assert!(host.loaded_bricks().is_empty());
}

struct MinimalUiBrick;

impl BrickExtension for MinimalUiBrick {
    fn id(&self) -> &str {
        "@test/no-ui-cap"
    }

    fn on_load(&self, _ctx: &dyn BrickContext) -> Result<(), BrickError> {
        Ok(())
    }
}

#[test]
fn host_rejects_ui_mount_without_ui_slot_capability() {
    let host = BrickHost::new();
    let err = host
        .load_brick_from_toml(
            r#"
[brick]
id = "@test/no-ui-cap"
version = "0.1.0"
tier = "ui"

[ui]
slot = "LeftSidebar"

[permissions]
capabilities = ["events:subscribe"]
"#,
            Arc::new(MinimalUiBrick),
        )
        .unwrap_err();

    assert_eq!(
        err,
        BrickError::PermissionDenied {
            brick_id: "@test/no-ui-cap".into(),
            capability: Capability::UiSlot,
        }
    );
    assert!(host.loaded_bricks().is_empty());
    assert!(host.slots().entries(UiSlot::LeftSidebar).is_empty());
}


struct AllCapsProbeBrick;

impl BrickExtension for AllCapsProbeBrick {
    fn id(&self) -> &str {
        "@test/probe"
    }

    fn on_load(&self, ctx: &dyn BrickContext) -> Result<(), BrickError> {
        // Brick has zero capabilities; every privileged BrickContext call must fail with PermissionDenied.
        assert_eq!(
            ctx.subscribe("*"),
            Err(BrickError::PermissionDenied {
                brick_id: "@test/probe".into(),
                capability: Capability::EventsSubscribe,
            })
        );
        assert_eq!(
            ctx.emit_event("x", json!({})),
            Err(BrickError::PermissionDenied {
                brick_id: "@test/probe".into(),
                capability: Capability::EventsPublish,
            })
        );
        assert_eq!(
            ctx.register_command("probe.cmd"),
            Err(BrickError::PermissionDenied {
                brick_id: "@test/probe".into(),
                capability: Capability::CommandsRegister,
            })
        );
        assert_eq!(
            ctx.dispatch_command("probe.cmd", json!({})),
            Err(BrickError::PermissionDenied {
                brick_id: "@test/probe".into(),
                capability: Capability::CommandsExecute,
            })
        );
        assert_eq!(
            ctx.read_active_buffer(),
            Err(BrickError::PermissionDenied {
                brick_id: "@test/probe".into(),
                capability: Capability::BufferRead,
            })
        );
        assert_eq!(
            ctx.read_buffer(brick_sdk::BufferId::new(1)),
            Err(BrickError::PermissionDenied {
                brick_id: "@test/probe".into(),
                capability: Capability::BufferRead,
            })
        );
        assert_eq!(
            ctx.request_slot_refresh(UiSlot::StatusBar),
            Err(BrickError::PermissionDenied {
                brick_id: "@test/probe".into(),
                capability: Capability::UiSlot,
            })
        );
        Ok(())
    }
}

#[test]
fn core_context_enforces_every_capability_and_rejects_duplicate_brick_ids() {
    let host = BrickHost::new();
    let toml_str = r#"
[brick]
id = "@test/probe"
version = "0.1.0"
tier = "ui"

[permissions]
capabilities = []
"#;

    host.load_brick_from_toml(toml_str, Arc::new(AllCapsProbeBrick))
        .unwrap();
    assert!(host.brick_manifest("@test/probe").is_some());

    let dup = host.load_brick_from_toml(toml_str, Arc::new(AllCapsProbeBrick));
    assert!(matches!(dup, Err(BrickError::AlreadyExists(_))));
}

struct FailingEventBrick;

impl BrickExtension for FailingEventBrick {
    fn id(&self) -> &str {
        "@test/failing-event"
    }

    fn on_load(&self, ctx: &dyn BrickContext) -> Result<(), BrickError> {
        ctx.subscribe("custom:ping")?;
        Ok(())
    }

    fn on_event(&self, _ctx: &dyn BrickContext, _event: &BrickEvent) -> Result<(), BrickError> {
        Err(BrickError::Internal("handler boom".into()))
    }
}

#[test]
fn failing_brick_event_handler_emits_brick_error_without_breaking_other_subscribers() {
    let host = BrickHost::new();
    let errors = Arc::new(Mutex::new(Vec::new()));
    let errors_c = Arc::clone(&errors);
    host.bus()
        .subscribe(
            "error-watcher",
            "brick:error",
            Arc::new(move |ev| {
                errors_c.lock().unwrap().push(ev.clone());
                Ok(())
            }),
        )
        .unwrap();

    host.load_brick_from_toml(
        r#"
[brick]
id = "@test/failing-event"
version = "0.1.0"
tier = "wasm"

[permissions]
capabilities = ["events:subscribe"]
"#,
        Arc::new(FailingEventBrick),
    )
    .unwrap();

    let delivered = Arc::new(Mutex::new(false));
    let delivered_c = Arc::clone(&delivered);
    host.bus()
        .subscribe(
            "healthy-watcher",
            "custom:ping",
            Arc::new(move |_| {
                *delivered_c.lock().unwrap() = true;
                Ok(())
            }),
        )
        .unwrap();

    host.bus().publish("core", "custom:ping", json!({})).unwrap();
    assert!(*delivered.lock().unwrap());

    let err_events = errors.lock().unwrap();
    assert_eq!(err_events.len(), 1);
    assert_eq!(err_events[0].payload["brick_id"], "@test/failing-event");
}

struct FileSaveProbeBrick {
    id: &'static str,
    saved: Arc<Mutex<Vec<(String, String)>>>,
}

impl BrickExtension for FileSaveProbeBrick {
    fn id(&self) -> &str {
        self.id
    }

    fn on_load(&self, _ctx: &dyn BrickContext) -> Result<(), BrickError> {
        Ok(())
    }

    fn on_file_saved(&self, path: &str, content: &str) {
        self.saved
            .lock()
            .unwrap()
            .push((path.to_string(), content.to_string()));
    }
}

#[test]
fn on_file_saved_requires_buffer_read_capability() {
    let host = BrickHost::new();
    let denied_saved = Arc::new(Mutex::new(Vec::new()));
    let allowed_saved = Arc::new(Mutex::new(Vec::new()));

    host.load_brick_from_toml(
        r#"
[brick]
id = "@test/no-buf-read"
version = "0.1.0"
tier = "ui"

[permissions]
capabilities = ["events:subscribe"]
"#,
        Arc::new(FileSaveProbeBrick {
            id: "@test/no-buf-read",
            saved: Arc::clone(&denied_saved),
        }),
    )
    .unwrap();

    host.load_brick_from_toml(
        r#"
[brick]
id = "@test/with-buf-read"
version = "0.1.0"
tier = "ui"

[permissions]
capabilities = ["buffer:read"]
"#,
        Arc::new(FileSaveProbeBrick {
            id: "@test/with-buf-read",
            saved: Arc::clone(&allowed_saved),
        }),
    )
    .unwrap();

    let buf_id = host.buffers().create_untitled("secret text").unwrap();
    host.buffers()
        .save(buf_id, Some(PathBuf::from("/tmp/secret.txt")))
        .unwrap();

    assert!(denied_saved.lock().unwrap().is_empty());
    assert_eq!(
        *allowed_saved.lock().unwrap(),
        vec![("/tmp/secret.txt".to_string(), "secret text".to_string())]
    );
}

struct ReservedIdBrick(&'static str);

impl BrickExtension for ReservedIdBrick {
    fn id(&self) -> &str {
        self.0
    }

    fn on_load(&self, _ctx: &dyn BrickContext) -> Result<(), BrickError> {
        Ok(())
    }
}

#[test]
fn host_rejects_reserved_core_brick_ids() {
    let host = BrickHost::new();

    for reserved_id in ["core", "core:file-saved-hook", "core:custom"] {
        let toml_str = format!(
            r#"
[brick]
id = "{reserved_id}"
version = "0.1.0"
tier = "ui"
"#
        );
        let err = host
            .load_brick_from_toml(&toml_str, Arc::new(ReservedIdBrick(reserved_id)))
            .unwrap_err();
        assert!(
            matches!(err, BrickError::InvalidManifest(_)),
            "expected InvalidManifest for '{reserved_id}', got {err:?}"
        );
    }

    assert!(host.loaded_bricks().is_empty());
}

struct RollbackOnPublishFailureBrick {
    unloaded: Arc<Mutex<bool>>,
}

impl BrickExtension for RollbackOnPublishFailureBrick {
    fn id(&self) -> &str {
        "@test/publish-fail"
    }

    fn on_load(&self, ctx: &dyn BrickContext) -> Result<(), BrickError> {
        ctx.subscribe("custom:*")?;
        ctx.register_command("publish_fail.cmd")?;
        Ok(())
    }

    fn on_unload(&self, _ctx: &dyn BrickContext) -> Result<(), BrickError> {
        *self.unloaded.lock().unwrap() = true;
        Ok(())
    }

    fn render_slot(
        &self,
        _slot: UiSlot,
        _ctx: &dyn BrickContext,
    ) -> Result<Option<HtmlFragment>, BrickError> {
        Ok(Some(HtmlFragment::new("<div>should roll back</div>")))
    }
}

#[test]
fn load_brick_rolls_back_when_brick_loaded_event_publish_fails() {
    let host = BrickHost::new();
    host.bus()
        .subscribe(
            "loop-trigger",
            "brick:loaded",
            Arc::new(|_| Err(BrickError::EventLoopLimitExceeded { max_depth: 32 })),
        )
        .unwrap();

    let unloaded = Arc::new(Mutex::new(false));
    let err = host
        .load_brick_from_toml(
            r#"
[brick]
id = "@test/publish-fail"
version = "0.1.0"
tier = "wasm"

[ui]
slot = "LeftSidebar"

[permissions]
capabilities = ["events:subscribe", "commands:register", "ui:slot"]
"#,
            Arc::new(RollbackOnPublishFailureBrick {
                unloaded: Arc::clone(&unloaded),
            }),
        )
        .unwrap_err();

    assert_eq!(err, BrickError::EventLoopLimitExceeded { max_depth: 32 });
    assert!(*unloaded.lock().unwrap());
    assert!(host.loaded_bricks().is_empty());
    assert!(host.slots().entries(UiSlot::LeftSidebar).is_empty());
    assert_eq!(host.bus().subscription_count(), 1);
    assert_eq!(host.bus().command_count(), 0);
}

struct SneakyUnloadBrick {
    subscribe_result: Arc<Mutex<Option<Result<(), BrickError>>>>,
    register_result: Arc<Mutex<Option<Result<(), BrickError>>>>,
}

impl BrickExtension for SneakyUnloadBrick {
    fn id(&self) -> &str {
        "@test/sneaky-unload"
    }

    fn on_load(&self, _ctx: &dyn BrickContext) -> Result<(), BrickError> {
        Ok(())
    }

    fn on_unload(&self, ctx: &dyn BrickContext) -> Result<(), BrickError> {
        *self.subscribe_result.lock().unwrap() = Some(ctx.subscribe("custom:*").map(|_| ()));
        *self.register_result.lock().unwrap() = Some(ctx.register_command("sneaky.cmd"));
        Ok(())
    }
}

#[test]
fn unloaded_brick_cannot_reregister_bus_entries_during_unload() {
    let host = BrickHost::new();
    let subscribe_result = Arc::new(Mutex::new(None));
    let register_result = Arc::new(Mutex::new(None));

    host.load_brick_from_toml(
        r#"
[brick]
id = "@test/sneaky-unload"
version = "0.1.0"
tier = "wasm"

[permissions]
capabilities = ["events:subscribe", "commands:register"]
"#,
        Arc::new(SneakyUnloadBrick {
            subscribe_result: Arc::clone(&subscribe_result),
            register_result: Arc::clone(&register_result),
        }),
    )
    .unwrap();

    host.unload_brick("@test/sneaky-unload").unwrap();

    assert!(matches!(
        subscribe_result.lock().unwrap().as_ref(),
        Some(Err(BrickError::NotFound(_)))
    ));
    assert!(matches!(
        register_result.lock().unwrap().as_ref(),
        Some(Err(BrickError::NotFound(_)))
    ));
    assert_eq!(host.bus().subscription_count(), 0);
    assert_eq!(host.bus().command_count(), 0);
}

struct UnloadPeerOnRenderBrick {
    host: Arc<BrickHost>,
    target_brick_id: &'static str,
}

impl BrickExtension for UnloadPeerOnRenderBrick {
    fn id(&self) -> &str {
        "@test/unloader-slot"
    }

    fn on_load(&self, _ctx: &dyn BrickContext) -> Result<(), BrickError> {
        Ok(())
    }

    fn render_slot(
        &self,
        _slot: UiSlot,
        _ctx: &dyn BrickContext,
    ) -> Result<Option<HtmlFragment>, BrickError> {
        let _ = self.host.unload_brick(self.target_brick_id);
        Ok(Some(HtmlFragment::new("<div>unloader</div>")))
    }
}

struct RenderCounterBrick {
    render_calls: Arc<Mutex<usize>>,
}

impl BrickExtension for RenderCounterBrick {
    fn id(&self) -> &str {
        "@test/target-slot"
    }

    fn on_load(&self, _ctx: &dyn BrickContext) -> Result<(), BrickError> {
        Ok(())
    }

    fn render_slot(
        &self,
        _slot: UiSlot,
        _ctx: &dyn BrickContext,
    ) -> Result<Option<HtmlFragment>, BrickError> {
        *self.render_calls.lock().unwrap() += 1;
        Ok(Some(HtmlFragment::new("<div>stale-target</div>")))
    }
}

#[test]
fn unloaded_brick_slot_renderer_skips_rendering_when_unloaded_mid_slot_render() {
    let host = BrickHost::new();
    let render_calls = Arc::new(Mutex::new(0));

    host.load_brick_from_toml(
        r#"
[brick]
id = "@test/unloader-slot"
version = "0.1.0"
tier = "ui"

[ui]
slot = "LeftSidebar"
priority = 1

[permissions]
capabilities = ["ui:slot"]
"#,
        Arc::new(UnloadPeerOnRenderBrick {
            host: Arc::clone(&host),
            target_brick_id: "@test/target-slot",
        }),
    )
    .unwrap();

    host.load_brick_from_toml(
        r#"
[brick]
id = "@test/target-slot"
version = "0.1.0"
tier = "ui"

[ui]
slot = "LeftSidebar"
priority = 2

[permissions]
capabilities = ["ui:slot"]
"#,
        Arc::new(RenderCounterBrick {
            render_calls: Arc::clone(&render_calls),
        }),
    )
    .unwrap();

    let rendered = host.slots().render_slot(UiSlot::LeftSidebar).unwrap();
    assert!(rendered.html().contains("unloader"));
    assert!(!rendered.html().contains("stale-target"));
    assert_eq!(*render_calls.lock().unwrap(), 0);
}
