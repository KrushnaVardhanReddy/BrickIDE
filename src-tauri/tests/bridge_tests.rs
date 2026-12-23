use brick_ide_lib::{configure_builder, AppState};
use brick_sdk::{BufferId, BufferSnapshot, TextEdit, UiSlot};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::webview::InvokeRequest;
use tauri::Manager;

struct TempWorkspace {
    path: PathBuf,
}

impl TempWorkspace {
    fn new(prefix: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "brickide-bridge-{prefix}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("failed to create temp workspace");
        Self { path }
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn write_ui_brick(
    workspace_root: &Path,
    dir_name: &str,
    brick_id: &str,
    slot: &str,
    html: &str,
) -> PathBuf {
    let brick_dir = workspace_root.join("bricks").join(dir_name);
    fs::create_dir_all(brick_dir.join("ui")).unwrap();
    fs::write(
        brick_dir.join("brick.toml"),
        format!(
            r#"
[brick]
id = "{brick_id}"
name = "{dir_name}"
version = "0.1.0"
tier = "ui"

[ui]
slot = "{slot}"
title = "{dir_name}"
priority = 5

[permissions]
capabilities = ["ui:slot"]
"#
        ),
    )
    .unwrap();
    fs::write(brick_dir.join("ui/index.html"), html).unwrap();
    brick_dir
}

#[test]
fn app_state_boots_pure_with_initial_buffer_and_no_loaded_bricks() {
    let state = AppState::new();

    let buf = state
        .active_buffer()
        .expect("active_buffer failed")
        .expect("expected initial active buffer");
    assert!(!buf.content.is_empty());
    assert!(!buf.is_dirty);

    let report = state.load_report();
    assert!(report.loaded.is_empty(), "expected 0 loaded bricks, got {:?}", report.loaded);
    assert!(report.skipped.is_empty(), "expected 0 skipped bricks, got {:?}", report.skipped);
    assert!(report.failed.is_empty(), "expected 0 failed bricks, got {:?}", report.failed);

    let loaded = state.host().loaded_bricks();
    assert!(
        loaded.is_empty(),
        "expected AppState::new() to start pure with 0 Bricks loaded, got {loaded:?}"
    );

    let left_html = state.render_slot(UiSlot::LeftSidebar).unwrap();
    assert!(left_html.contains("id=\"slot-left-sidebar\""));
    assert!(!left_html.contains("brick-official-word-counter"));

    let right_html = state.render_slot(UiSlot::RightSidebar).unwrap();
    assert!(right_html.contains("id=\"slot-right-sidebar\""));
    assert!(!right_html.contains("brick-official-welcome-panel"));
}

#[test]
fn app_state_with_workspace_loads_bricks_dynamically_without_hardcoding() {
    let ws = TempWorkspace::new("custom-bricks");
    write_ui_brick(
        &ws.path,
        "hello-brick",
        "@test/hello-brick",
        "LeftSidebar",
        r#"<div class="brick-panel">Hello from disk</div>"#,
    );

    let state = AppState::with_workspace(&ws.path);
    let loaded = state.host().loaded_bricks();
    assert!(
        loaded.iter().any(|id| id == "@test/hello-brick"),
        "expected @test/hello-brick to be loaded, got {loaded:?}"
    );
    assert!(
        !loaded.iter().any(|id| id == "@official/word-counter"),
        "did not expect hardcoded @official/word-counter in isolated workspace: {loaded:?}"
    );

    let html = state.render_slot(UiSlot::LeftSidebar).unwrap();
    assert!(html.contains("id=\"brick-test-hello-brick\""));
    assert!(html.contains("Hello from disk"));
}

#[test]
fn app_state_load_brick_from_path_loads_single_brick_explicitly() {
    let ws = TempWorkspace::new("explicit-path");
    let brick_dir = write_ui_brick(
        &ws.path,
        "explicit-brick",
        "@test/explicit-brick",
        "RightSidebar",
        r#"<div class="brick-panel">Loaded explicitly</div>"#,
    );

    let state = AppState::new();
    assert!(state.host().loaded_bricks().is_empty());

    let loaded_id = state.load_brick_from_path(&brick_dir).unwrap();
    assert_eq!(loaded_id, "@test/explicit-brick");

    let loaded = state.host().loaded_bricks();
    assert_eq!(loaded, vec!["@test/explicit-brick".to_string()]);
    assert_eq!(state.load_report().loaded, vec!["@test/explicit-brick".to_string()]);

    let right_html = state.render_slot(UiSlot::RightSidebar).unwrap();
    assert!(right_html.contains("id=\"brick-test-explicit-brick\""));
    assert!(right_html.contains("Loaded explicitly"));

    let events = state.recent_events();
    assert!(
        events.iter().any(|e| e.topic == "brick:loaded"),
        "expected brick:loaded event after explicit load, got {events:?}"
    );

    let missing_err = state.load_brick_from_path(ws.path.join("bricks/does-not-exist"));
    assert!(missing_err.is_err());
}

#[test]
fn typing_updates_buffer_emits_events_and_updates_active_buffer_endpoint() {
    let state = AppState::new();
    let initial = state.active_buffer().unwrap().unwrap();

    // No-op content update should not increment version or mark dirty.
    let unchanged = state
        .set_buffer_content(initial.id, initial.content.clone())
        .unwrap();
    assert_eq!(unchanged.version, initial.version);
    assert!(!unchanged.is_dirty);

    let observed_topics = Arc::new(Mutex::new(Vec::new()));
    let observed_c = Arc::clone(&observed_topics);
    state.set_event_sink(Arc::new(move |ev| {
        observed_c.lock().unwrap().push(ev.topic.clone());
    }));

    let updated = state
        .set_buffer_content(initial.id, "alpha beta gamma\ndelta".to_string())
        .unwrap();
    assert_eq!(updated.content, "alpha beta gamma\ndelta");
    assert!(updated.version > initial.version);
    assert!(updated.is_dirty);

    let sink_topics = observed_topics.lock().unwrap().clone();
    assert!(sink_topics.contains(&"buffer:changed".to_string()));

    let events = state.recent_events();
    assert!(
        events.iter().any(|e| e.topic == "buffer:changed"),
        "expected buffer:changed event, got {events:?}"
    );

    let active_json = state.handle_htmx_request("GET", "/buffers/active").unwrap();
    let parsed: BufferSnapshot = serde_json::from_str(&active_json).unwrap();
    assert_eq!(parsed.id, initial.id);
    assert_eq!(parsed.content, "alpha beta gamma\ndelta");
    assert!(parsed.is_dirty);
}

#[test]
fn undo_redo_save_and_create_buffer_update_active_buffer_and_emit_refresh() {
    let state = AppState::new();
    let initial = state.active_buffer().unwrap().unwrap();

    let edited = state
        .set_buffer_content(initial.id, "one two three four five".to_string())
        .unwrap();
    assert!(edited.is_dirty);

    let undone = state.undo_buffer(initial.id).unwrap();
    assert_eq!(undone.content, initial.content);
    assert!(!undone.is_dirty);

    let redone = state.redo_buffer(initial.id).unwrap();
    assert_eq!(redone.content, "one two three four five");
    assert!(redone.is_dirty);

    let saved = state
        .save_buffer(initial.id, Some("/tmp/brick_test.txt".to_string()))
        .unwrap();
    assert!(!saved.is_dirty);
    assert_eq!(saved.path.unwrap().to_string_lossy(), "/tmp/brick_test.txt");

    let created = state.create_buffer("fresh buffer".to_string()).unwrap();
    assert_ne!(created.id, initial.id);
    assert_eq!(created.content, "fresh buffer");

    let events = state.recent_events();
    assert!(events.iter().any(|e| e.topic == "ui:slot_refresh"));

    let active_json = state.handle_htmx_request("GET", "/buffers/active").unwrap();
    let parsed: BufferSnapshot = serde_json::from_str(&active_json).unwrap();
    assert_eq!(parsed.id, created.id);
    assert_eq!(parsed.content, "fresh buffer");
}

#[test]
fn dispatch_command_and_htmx_bridge_return_expected_fragments() {
    let ws = TempWorkspace::new("htmx-bridge");
    let left_dir = write_ui_brick(
        &ws.path,
        "left-panel",
        "@test/left-panel",
        "LeftSidebar",
        r#"<div class="brick-panel">Left Panel</div>"#,
    );
    let right_dir = write_ui_brick(
        &ws.path,
        "right-panel",
        "@test/right-panel",
        "RightSidebar",
        r#"<div class="brick-panel">Right Panel</div>"#,
    );

    let state = AppState::new();
    state.load_brick_from_path(&left_dir).unwrap();
    state.load_brick_from_path(&right_dir).unwrap();

    let buf = state.active_buffer().unwrap().unwrap();
    state
        .set_buffer_content(buf.id, "brick one two".to_string())
        .unwrap();

    state
        .host()
        .bus()
        .register_command(
            "test-caller",
            "test.echo",
            Arc::new(|_, payload| Ok(json!({ "ok": true, "payload": payload }))),
        )
        .unwrap();

    let res = state
        .dispatch_command("test.echo", json!({ "count": 3 }))
        .unwrap();
    assert_eq!(res["ok"], true);
    assert_eq!(res["payload"]["count"], 3);

    let left_slot_html = state
        .handle_htmx_request("GET", "/slots/left-sidebar")
        .unwrap();
    assert!(left_slot_html.contains("id=\"slot-left-sidebar\""));
    assert!(left_slot_html.contains("id=\"brick-test-left-panel\""));

    let right_slot_html = state
        .handle_htmx_request("GET", "/slots/right-sidebar")
        .unwrap();
    assert!(right_slot_html.contains("id=\"slot-right-sidebar\""));
    assert!(right_slot_html.contains("id=\"brick-test-right-panel\""));

    let active_json = state.handle_htmx_request("GET", "/buffers/active").unwrap();
    let active: BufferSnapshot = serde_json::from_str(&active_json).unwrap();
    assert_eq!(active.content, "brick one two");

    let cmd_html = state
        .handle_htmx_request("POST", "/commands/test.echo")
        .unwrap();
    assert!(cmd_html.contains("id=\"slot-left-sidebar\""));

    let events_html = state.handle_htmx_request("GET", "/events").unwrap();
    assert!(events_html.contains("id=\"event-feed-list\""));
    assert!(events_html.contains("buffer:changed"));

    let err = state
        .handle_htmx_request("GET", "/slots/unknown-slot")
        .unwrap_err();
    assert!(err.contains("unknown"));

    let missing_buf = state.set_buffer_content(BufferId::new(9999), "nope".to_string());
    assert!(missing_buf.is_err());
}

fn ipc_call<T: serde::de::DeserializeOwned>(
    webview: &tauri::WebviewWindow<tauri::test::MockRuntime>,
    cmd: &str,
    payload: serde_json::Value,
) -> T {
    let body = tauri::test::get_ipc_response(
        webview,
        InvokeRequest {
            cmd: cmd.into(),
            callback: tauri::ipc::CallbackFn(0),
            error: tauri::ipc::CallbackFn(1),
            url: "tauri://localhost".parse().unwrap(),
            body: tauri::ipc::InvokeBody::Json(payload),
            headers: Default::default(),
            invoke_key: tauri::test::INVOKE_KEY.to_string(),
        },
    )
    .unwrap_or_else(|err| panic!("IPC '{cmd}' failed: {err:?}"));

    match body {
        tauri::ipc::InvokeResponseBody::Json(raw) => serde_json::from_str(&raw)
            .unwrap_or_else(|e| panic!("failed to decode JSON response for '{cmd}': {e}: {raw}")),
        tauri::ipc::InvokeResponseBody::Raw(bytes) => {
            panic!("unexpected raw IPC response for '{cmd}': {} bytes", bytes.len())
        }
    }
}

#[test]
fn tauri_mock_ipc_commands_bridge_buffer_edits_and_htmx_swaps() {
    let ws = TempWorkspace::new("mock-ipc");
    let left_dir = write_ui_brick(
        &ws.path,
        "left-panel",
        "@test/left-panel",
        "LeftSidebar",
        r#"<div class="brick-panel">Left Panel</div>"#,
    );
    let right_dir = write_ui_brick(
        &ws.path,
        "right-panel",
        "@test/right-panel",
        "RightSidebar",
        r#"<div class="brick-panel">Right Panel</div>"#,
    );

    let state = AppState::new();
    state.load_brick_from_path(&left_dir).unwrap();
    state.load_brick_from_path(&right_dir).unwrap();

    let app = configure_builder(tauri::test::mock_builder(), state)
        .build(tauri::generate_context!())
        .expect("failed to build mock tauri app");
    let webview = match app.get_webview_window("main") {
        Some(existing) => existing,
        None => {
            let data_dir = std::env::temp_dir().join(format!(
                "brickide-mock-{}",
                std::process::id()
            ));
            let _ = std::fs::create_dir_all(&data_dir);
            tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
                .data_directory(data_dir)
                .build()
                .expect("failed to build mock webview window")
        }
    };

    let active: BufferSnapshot = ipc_call(&webview, "get_active_buffer", json!({}));

    let edited: BufferSnapshot = ipc_call(
        &webview,
        "apply_buffer_edit",
        json!({
            "bufferId": active.id.as_u64(),
            "edit": TextEdit::Replace {
                start: 0,
                end: active.content.len(),
                text: "hello tauri htmx alpine".to_string(),
            }
        }),
    );
    assert_eq!(edited.content, "hello tauri htmx alpine");
    assert!(edited.is_dirty);

    let left_html: String = ipc_call(
        &webview,
        "htmx_request",
        json!({
            "method": "GET",
            "path": "/slots/left-sidebar"
        }),
    );
    assert!(left_html.contains("id=\"slot-left-sidebar\""));
    assert!(left_html.contains("id=\"brick-test-left-panel\""));

    let right_html: String = ipc_call(
        &webview,
        "htmx_request",
        json!({
            "method": "GET",
            "path": "/slots/right-sidebar"
        }),
    );
    assert!(right_html.contains("id=\"slot-right-sidebar\""));
    assert!(right_html.contains("id=\"brick-test-right-panel\""));

    let active_json: String = ipc_call(
        &webview,
        "htmx_request",
        json!({
            "method": "GET",
            "path": "/buffers/active"
        }),
    );
    let active_snap: BufferSnapshot = serde_json::from_str(&active_json).unwrap();
    assert_eq!(active_snap.content, "hello tauri htmx alpine");
    assert!(active_snap.is_dirty);

    // Ensure AppState managed inside Tauri recorded lifecycle and buffer events.
    let managed = app.state::<AppState>();
    let events = managed.recent_events();
    assert!(events.iter().any(|e| e.topic == "brick:loaded"));
    assert!(events.iter().any(|e| e.topic == "buffer:changed"));
}

#[test]
fn ui_index_html_uses_htmx_and_alpine_without_node_pipeline() {
    let html = include_str!("../ui/index.html");
    assert!(html.contains("htmx"), "index.html must reference HTMX");
    assert!(
        html.contains("alpine") || html.contains("Alpine"),
        "index.html must reference Alpine.js"
    );
    assert!(html.contains("hx-get="));
    assert!(html.contains("hx-target="));
    assert!(html.contains("x-data="));
    assert!(html.contains("slot-left-sidebar"));
    assert!(html.contains("slot-right-sidebar"));
    assert!(html.contains("/buffers/active"));
}
