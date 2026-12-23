mod commands;
pub mod state;
pub mod word_counter;

pub use state::{AppState, EventSink};
use std::sync::Arc;
use tauri::{Builder, Emitter, Runtime};

/// Configures any Tauri [`Builder`] (Wry or MockRuntime) with `state`, event forwarding, and IPC commands.
pub fn configure_builder<R: Runtime>(builder: Builder<R>, state: AppState) -> Builder<R> {
    let setup_state = state.clone();
    builder
        .manage(state)
        .setup(move |app| {
            let handle = app.handle().clone();
            setup_state.set_event_sink(Arc::new(move |event| {
                let _ = handle.emit("brick:event", event);
                if event.topic == "ui:slot_refresh" {
                    let _ = handle.emit("ui:slot_refresh", &event.payload);
                }
            }));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_active_buffer,
            commands::create_buffer,
            commands::set_buffer_content,
            commands::apply_buffer_edit,
            commands::undo_buffer,
            commands::redo_buffer,
            commands::save_buffer,
            commands::render_slot,
            commands::dispatch_command,
            commands::htmx_request,
            commands::get_recent_events,
        ])
}

/// Builds the Tauri application wired to `state`.
pub fn build_app(state: AppState) -> Builder<tauri::Wry> {
    configure_builder(Builder::default(), state)
}

/// Launches the BrickIDE Tauri desktop shell.
pub fn run() {
    build_app(AppState::new())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
