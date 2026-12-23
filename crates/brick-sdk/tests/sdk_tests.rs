use brick_sdk::{
    BrickContext, BrickError, BrickExtension, BrickManifest, BrickTier, BufferId, BufferSnapshot,
    Capability, HtmlFragment, SubscriptionId, TextEdit, UiSlot,
};

#[test]
fn parse_valid_brick_manifest() {
    let toml_str = r#"
[brick]
id = "@official/file-explorer"
name = "File Explorer"
version = "0.1.0"
tier = "wasm"

[ui]
slot = "LeftSidebar"
priority = 10

[permissions]
capabilities = ["fs:read", "events:subscribe", "ui:slot"]
"#;

    let manifest = BrickManifest::from_toml(toml_str).expect("valid manifest should parse");
    assert_eq!(manifest.brick.id, "@official/file-explorer");
    assert_eq!(manifest.brick.tier, BrickTier::Wasm);
    assert_eq!(manifest.ui.as_ref().unwrap().slot, UiSlot::LeftSidebar);
    assert_eq!(manifest.ui.as_ref().unwrap().priority, 10);
    assert!(manifest.has_capability(&Capability::FsRead));
    assert!(manifest.has_capability(&Capability::EventsSubscribe));
    assert!(manifest.has_capability(&Capability::UiSlot));
    assert!(!manifest.has_capability(&Capability::FsWrite));
}

#[test]
fn reject_unknown_capability_in_manifest() {
    let toml_str = r#"
[brick]
id = "@community/bad"
name = "Bad"
version = "0.1.0"
tier = "ui"

[permissions]
capabilities = ["kernel:root"]
"#;

    let err = BrickManifest::from_toml(toml_str).unwrap_err();
    assert!(matches!(err, BrickError::InvalidManifest(_)));
}

#[test]
fn reject_invalid_tier_in_manifest() {
    let toml_str = r#"
[brick]
id = "@community/bad-tier"
name = "Bad Tier"
version = "0.1.0"
tier = "electron"

[permissions]
capabilities = []
"#;

    let err = BrickManifest::from_toml(toml_str).unwrap_err();
    assert!(matches!(err, BrickError::InvalidManifest(_)));
}

#[test]
fn html_fragment_wraps_content() {
    let frag = HtmlFragment::new("<div x-data=\"{ open: true }\">Hello</div>");
    assert_eq!(frag.html(), "<div x-data=\"{ open: true }\">Hello</div>");
}


#[test]
fn reject_privileged_capabilities_on_ui_tier() {
    for cap in ["sidecar:spawn", "terminal:exec"] {
        let toml_str = format!(
            r#"
[brick]
id = "@community/ui-only"
version = "0.1.0"
tier = "ui"

[permissions]
capabilities = ["{cap}"]
"#
        );

        let err = BrickManifest::from_toml(&toml_str).unwrap_err();
        assert!(matches!(err, BrickError::InvalidManifest(_)));
    }
}

#[test]
fn capability_strings_roundtrip_and_slot_names_are_valid() {
    let caps = [
        (Capability::FsRead, "fs:read"),
        (Capability::FsWrite, "fs:write"),
        (Capability::BufferRead, "buffer:read"),
        (Capability::BufferWrite, "buffer:write"),
        (Capability::EventsSubscribe, "events:subscribe"),
        (Capability::EventsPublish, "events:publish"),
        (Capability::CommandsRegister, "commands:register"),
        (Capability::CommandsExecute, "commands:execute"),
        (Capability::UiSlot, "ui:slot"),
        (Capability::NetFetch, "net:fetch"),
        (Capability::TerminalExec, "terminal:exec"),
        (Capability::SidecarSpawn, "sidecar:spawn"),
    ];
    for (cap, s) in caps {
        assert_eq!(cap.as_str(), s);
        assert_eq!(s.parse::<Capability>().unwrap(), cap);
    }

    assert_eq!(UiSlot::LeftSidebar.slot_name(), "left-sidebar");
    assert_eq!(UiSlot::CommandPalette.slot_name(), "command-palette");
}

struct DummyCtx {
    id: &'static str,
    caps: Vec<Capability>,
}

impl BrickContext for DummyCtx {
    fn brick_id(&self) -> &str {
        self.id
    }

    fn has_capability(&self, cap: Capability) -> bool {
        self.caps.contains(&cap)
    }

    fn subscribe(&self, _topic_pattern: &str) -> Result<SubscriptionId, BrickError> {
        self.require_capability(Capability::EventsSubscribe)?;
        Ok(SubscriptionId::new(1))
    }

    fn emit_event(&self, _topic: &str, _payload: serde_json::Value) -> Result<(), BrickError> {
        self.require_capability(Capability::EventsPublish)
    }

    fn register_command(&self, _command: &str) -> Result<(), BrickError> {
        self.require_capability(Capability::CommandsRegister)
    }

    fn dispatch_command(
        &self,
        _command: &str,
        _payload: serde_json::Value,
    ) -> Result<serde_json::Value, BrickError> {
        self.require_capability(Capability::CommandsExecute)?;
        Ok(serde_json::Value::Null)
    }

    fn read_active_buffer(&self) -> Result<Option<BufferSnapshot>, BrickError> {
        self.require_capability(Capability::BufferRead)?;
        Ok(None)
    }

    fn read_buffer(&self, _id: BufferId) -> Result<BufferSnapshot, BrickError> {
        self.require_capability(Capability::BufferRead)?;
        Err(BrickError::NotFound("no buffer".into()))
    }

    fn apply_buffer_edit(&self, _id: BufferId, _edit: TextEdit) -> Result<u64, BrickError> {
        self.require_capability(Capability::BufferWrite)?;
        Ok(1)
    }

    fn request_slot_refresh(&self, _slot: UiSlot) -> Result<(), BrickError> {
        self.require_capability(Capability::UiSlot)
    }
}

struct MinimalExtension;

impl BrickExtension for MinimalExtension {
    fn id(&self) -> &str {
        "@test/minimal"
    }

    fn on_load(&self, _ctx: &dyn BrickContext) -> Result<(), BrickError> {
        Ok(())
    }
}

#[test]
fn brick_context_require_capability_enforces_permissions() {
    let ctx = DummyCtx {
        id: "@test/limited",
        caps: vec![Capability::BufferRead],
    };

    assert!(ctx.read_active_buffer().is_ok());
    assert_eq!(
        ctx.apply_buffer_edit(
            BufferId::new(1),
            TextEdit::Insert {
                offset: 0,
                text: "x".into(),
            }
        ),
        Err(BrickError::PermissionDenied {
            brick_id: "@test/limited".into(),
            capability: Capability::BufferWrite,
        })
    );
    assert_eq!(
        ctx.subscribe("buffer:*"),
        Err(BrickError::PermissionDenied {
            brick_id: "@test/limited".into(),
            capability: Capability::EventsSubscribe,
        })
    );

    let ext = MinimalExtension;
    assert!(ext.on_load(&ctx).is_ok());
    assert!(ext.on_unload(&ctx).is_ok());
    assert!(ext.render_slot(UiSlot::LeftSidebar, &ctx).unwrap().is_none());
}

#[test]
fn reject_reserved_core_brick_ids_in_manifest() {
    for reserved_id in ["core", "core:file-saved-hook", "core:anything", " core "] {
        let toml_str = format!(
            r#"
[brick]
id = "{reserved_id}"
version = "0.1.0"
tier = "ui"
"#
        );

        let err = BrickManifest::from_toml(&toml_str).unwrap_err();
        assert!(
            matches!(err, BrickError::InvalidManifest(_)),
            "expected InvalidManifest for '{reserved_id}', got {err:?}"
        );
    }
}
