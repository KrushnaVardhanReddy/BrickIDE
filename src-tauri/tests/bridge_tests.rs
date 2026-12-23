use brick_ide_lib::{configure_builder, AppState};
use brick_sdk::{BufferId, BufferSnapshot, TextEdit, UiSlot};
use serde_json::json;
use std::sync::{Arc, Mutex};
use tauri::webview::InvokeRequest;
use tauri::Manager;

#[test]
fn app_state_boots_with_initial_buffer_and_mounted_left_sidebar_brick() {
    let state = AppState::new();

    let buf = state
        .active_buffer()
        .expect("active_buffer failed")
        .expect("expected initial active buffer");
    assert!(!buf.content.is_empty());
    assert!(!buf.is_dirty);

    let loaded = state.host().loaded_bricks();
    assert!(
        loaded.iter().any(|id| id == "@official/word-counter"),
        "expected @official/word-counter to be loaded, got {loaded:?}"
    );

    let html = state.render_slot(UiSlot::LeftSidebar).unwrap();
    assert!(html.contains("id=\"slot-left-sidebar\""));
    assert!(html.contains("id=\"brick-official-word-counter\""));
    assert!(html.contains("hx-post="));
    assert!(html.contains("x-data="));
}

#[test]
fn typing_updates_buffer_emits_events_and_refreshes_left_sidebar_html() {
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
    assert!(sink_topics.contains(&"ui:slot_refresh".to_string()));

    let events = state.recent_events();
    assert!(
        events.iter().any(|e| e.topic == "buffer:changed"),
        "expected buffer:changed event, got {events:?}"
    );
    assert!(
        events.iter().any(|e| e.topic == "ui:slot_refresh"),
        "expected ui:slot_refresh event, got {events:?}"
    );

    let html = state.render_slot(UiSlot::LeftSidebar).unwrap();
    assert!(
        html.contains(">4<"),
        "expected word count 4 in LeftSidebar html: {html}"
    );
    assert!(
        html.contains(">2<"),
        "expected line count 2 in LeftSidebar html: {html}"
    );
}

#[test]
fn undo_redo_save_and_create_buffer_update_left_sidebar() {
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

    let html = state.render_slot(UiSlot::LeftSidebar).unwrap();
    assert!(
        html.contains(">2<"),
        "expected word count 2 for new active buffer in LeftSidebar html: {html}"
    );
}

#[test]
fn dispatch_command_and_htmx_bridge_return_expected_fragments() {
    let state = AppState::new();
    let buf = state.active_buffer().unwrap().unwrap();
    state
        .set_buffer_content(buf.id, "brick one two".to_string())
        .unwrap();

    let res = state
        .dispatch_command("word_counter.recount", json!({}))
        .unwrap();
    assert_eq!(res["words"], 3);
    assert_eq!(res["lines"], 1);

    let slot_html = state
        .handle_htmx_request("GET", "/slots/left-sidebar")
        .unwrap();
    assert!(slot_html.contains("id=\"slot-left-sidebar\""));
    assert!(slot_html.contains(">3<"));

    let cmd_html = state
        .handle_htmx_request("POST", "/commands/word_counter.recount")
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
    let app = configure_builder(tauri::test::mock_builder(), AppState::new())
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

    let html: String = ipc_call(
        &webview,
        "htmx_request",
        json!({
            "method": "GET",
            "path": "/slots/left-sidebar"
        }),
    );
    assert!(html.contains("id=\"slot-left-sidebar\""));
    assert!(html.contains(">4<"), "expected 4 words in IPC slot html: {html}");

    // Ensure AppState managed inside Tauri recorded the event sequence.
    let managed = app.state::<AppState>();
    assert!(managed
        .recent_events()
        .iter()
        .any(|e| e.topic == "ui:slot_refresh"));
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
}
