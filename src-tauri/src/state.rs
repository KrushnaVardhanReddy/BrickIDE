use brick_core::loader::{BrickLoader, DiscoveryConfig, LoadReport};
use brick_core::BrickHost;
use brick_sdk::{BrickEvent, BufferId, BufferSnapshot, TextEdit, UiSlot};
use serde_json::json;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

const MAX_RECENT_EVENTS: usize = 100;
const INITIAL_BUFFER_TEXT: &str =
    "Welcome to BrickIDE!\nType here to test live Buffer -> EventBus -> HTMX LeftSidebar updates.\n";

/// Callback invoked whenever a [`BrickEvent`] is published on the core bus.
pub type EventSink = Arc<dyn Fn(&BrickEvent) + Send + Sync>;

struct AppStateInner {
    host: Arc<BrickHost>,
    events: Mutex<VecDeque<BrickEvent>>,
    event_sink: RwLock<Option<EventSink>>,
    load_report: RwLock<LoadReport>,
}

/// Shared Tauri application state bridging the webview UI to [`BrickHost`].
#[derive(Clone)]
pub struct AppState {
    inner: Arc<AppStateInner>,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl AppState {
    /// Boots a pure `BrickHost` with no Bricks loaded and opens an initial untitled buffer.
    pub fn new() -> Self {
        let state = Self::init_with_host(BrickHost::new());
        state
            .inner
            .host
            .buffers()
            .create_untitled(INITIAL_BUFFER_TEXT)
            .expect("failed to create initial untitled buffer");
        state
    }

    /// Boots `BrickHost` rooted at `workspace_root`, loads discovered Bricks via [`BrickLoader`], and opens an initial buffer.
    pub fn with_workspace(workspace_root: impl Into<PathBuf>) -> Self {
        let workspace_root = workspace_root.into();
        let state = Self::init_with_host(BrickHost::with_workspace(&workspace_root));

        let config = DiscoveryConfig::with_workspace(&workspace_root);
        let report = BrickLoader::load_all(&state.inner.host, &config);
        *state
            .inner
            .load_report
            .write()
            .expect("load_report lock poisoned") = report;

        state
            .inner
            .host
            .buffers()
            .create_untitled(INITIAL_BUFFER_TEXT)
            .expect("failed to create initial untitled buffer");

        state
    }

    fn init_with_host(host: Arc<BrickHost>) -> Self {
        let inner = Arc::new(AppStateInner {
            host,
            events: Mutex::new(VecDeque::with_capacity(MAX_RECENT_EVENTS)),
            event_sink: RwLock::new(None),
            load_report: RwLock::new(LoadReport::default()),
        });

        let weak_inner = Arc::downgrade(&inner);
        inner
            .host
            .bus()
            .subscribe(
                "tauri-ui-bridge",
                "*",
                Arc::new(move |event| {
                    if let Some(state) = weak_inner.upgrade() {
                        {
                            let mut log = state.events.lock().expect("events lock poisoned");
                            if log.len() >= MAX_RECENT_EVENTS {
                                log.pop_front();
                            }
                            log.push_back(event.clone());
                        }
                        if let Some(sink) = state
                            .event_sink
                            .read()
                            .expect("event_sink lock poisoned")
                            .as_ref()
                        {
                            sink(event);
                        }
                    }
                    Ok(())
                }),
            )
            .expect("failed to subscribe tauri-ui-bridge");

        Self { inner }
    }

    /// Explicitly loads a single Brick package directory into the host, returning its Brick ID.
    pub fn load_brick_from_path(&self, brick_dir: impl AsRef<Path>) -> Result<String, String> {
        let brick_id = BrickLoader::load_from_dir(&self.inner.host, brick_dir.as_ref())
            .map_err(|err| err.to_string())?;
        self.inner
            .load_report
            .write()
            .expect("load_report lock poisoned")
            .loaded
            .push(brick_id.clone());
        Ok(brick_id)
    }

    /// Returns the [`LoadReport`] tracking Bricks loaded into this state.
    pub fn load_report(&self) -> LoadReport {
        self.inner
            .load_report
            .read()
            .expect("load_report lock poisoned")
            .clone()
    }

    /// Registers a callback invoked whenever an Event Bus event is published.
    pub fn set_event_sink(&self, sink: EventSink) {
        *self
            .inner
            .event_sink
            .write()
            .expect("event_sink lock poisoned") = Some(sink);
    }

    /// Returns the underlying [`BrickHost`].
    pub fn host(&self) -> &Arc<BrickHost> {
        &self.inner.host
    }

    /// Returns a snapshot of the currently active buffer, if any.
    pub fn active_buffer(&self) -> Result<Option<BufferSnapshot>, String> {
        self.inner
            .host
            .buffers()
            .active_buffer()
            .map_err(|err| err.to_string())
    }

    /// Creates a new untitled buffer and returns its snapshot.
    pub fn create_buffer(&self, initial_content: String) -> Result<BufferSnapshot, String> {
        let id = self
            .inner
            .host
            .buffers()
            .create_untitled(initial_content)
            .map_err(|err| err.to_string())?;
        self.inner
            .host
            .buffers()
            .set_active_buffer(id)
            .map_err(|err| err.to_string())?;
        self.inner
            .host
            .slots()
            .request_refresh(UiSlot::LeftSidebar, None)
            .map_err(|err| err.to_string())?;
        self.inner
            .host
            .buffers()
            .get(id)
            .map_err(|err| err.to_string())
    }

    /// Replaces the full text of `buffer_id` if changed, returning the updated snapshot.
    pub fn set_buffer_content(
        &self,
        buffer_id: BufferId,
        content: String,
    ) -> Result<BufferSnapshot, String> {
        let current = self
            .inner
            .host
            .buffers()
            .get(buffer_id)
            .map_err(|err| err.to_string())?;
        if current.content == content {
            return Ok(current);
        }

        self.inner
            .host
            .buffers()
            .apply_edit(
                buffer_id,
                TextEdit::Replace {
                    start: 0,
                    end: current.content.len(),
                    text: content,
                },
            )
            .map_err(|err| err.to_string())?;

        self.inner
            .host
            .buffers()
            .get(buffer_id)
            .map_err(|err| err.to_string())
    }

    /// Applies an arbitrary [`TextEdit`] to `buffer_id` and returns the updated snapshot.
    pub fn apply_buffer_edit(
        &self,
        buffer_id: BufferId,
        edit: TextEdit,
    ) -> Result<BufferSnapshot, String> {
        self.inner
            .host
            .buffers()
            .apply_edit(buffer_id, edit)
            .map_err(|err| err.to_string())?;
        self.inner
            .host
            .buffers()
            .get(buffer_id)
            .map_err(|err| err.to_string())
    }

    /// Undoes the last edit on `buffer_id` and returns the current snapshot.
    pub fn undo_buffer(&self, buffer_id: BufferId) -> Result<BufferSnapshot, String> {
        self.inner
            .host
            .buffers()
            .undo(buffer_id)
            .map_err(|err| err.to_string())?;
        self.inner
            .host
            .buffers()
            .get(buffer_id)
            .map_err(|err| err.to_string())
    }

    /// Redoes the last undone edit on `buffer_id` and returns the current snapshot.
    pub fn redo_buffer(&self, buffer_id: BufferId) -> Result<BufferSnapshot, String> {
        self.inner
            .host
            .buffers()
            .redo(buffer_id)
            .map_err(|err| err.to_string())?;
        self.inner
            .host
            .buffers()
            .get(buffer_id)
            .map_err(|err| err.to_string())
    }

    /// Marks `buffer_id` as saved (optionally updating its path) and returns the updated snapshot.
    pub fn save_buffer(
        &self,
        buffer_id: BufferId,
        path: Option<String>,
    ) -> Result<BufferSnapshot, String> {
        self.inner
            .host
            .buffers()
            .save(buffer_id, path.map(PathBuf::from))
            .map_err(|err| err.to_string())?;
        self.inner
            .host
            .buffers()
            .get(buffer_id)
            .map_err(|err| err.to_string())
    }

    /// Renders all mounted Bricks for `slot` as an HTML fragment string.
    pub fn render_slot(&self, slot: UiSlot) -> Result<String, String> {
        self.inner
            .host
            .slots()
            .render_slot(slot)
            .map(|frag| frag.into_inner())
            .map_err(|err| err.to_string())
    }

    /// Dispatches a named command on the Event & Command Bus.
    pub fn dispatch_command(
        &self,
        command: &str,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        self.inner
            .host
            .bus()
            .dispatch_command(command, payload)
            .map_err(|err| err.to_string())
    }

    /// Routes an HTMX HTTP-style request (`GET /slots/...`, `GET /buffers/active`, `POST /commands/...`, `GET /events`) to HTML fragments or JSON.
    pub fn handle_htmx_request(&self, method: &str, path: &str) -> Result<String, String> {
        let method = method.trim().to_ascii_uppercase();
        let clean_path = path.split('?').next().unwrap_or(path).trim();

        if method == "GET" {
            if let Some(slot_slug) = clean_path.strip_prefix("/slots/") {
                let slot = parse_slot_slug(slot_slug)?;
                return self.render_slot(slot);
            }
            if clean_path == "/events" {
                return Ok(self.render_events_fragment());
            }
            if clean_path == "/buffers/active" {
                let snap = self.active_buffer()?;
                return serde_json::to_string(&snap).map_err(|err| err.to_string());
            }
        }

        if method == "POST" {
            if let Some(command) = clean_path.strip_prefix("/commands/") {
                let _ = self.dispatch_command(command, json!({}))?;
                return self.render_slot(UiSlot::LeftSidebar);
            }
        }

        Err(format!("unknown HTMX route: {method} {clean_path}"))
    }

    /// Returns a snapshot of recent Event Bus events in chronological order.
    pub fn recent_events(&self) -> Vec<BrickEvent> {
        self.inner
            .events
            .lock()
            .expect("events lock poisoned")
            .iter()
            .cloned()
            .collect()
    }

    fn render_events_fragment(&self) -> String {
        let events = self.recent_events();
        let mut items = String::new();
        for ev in events.iter().rev().take(8) {
            items.push_str(&format!(
                "<li><code>#{}</code> <strong>{}</strong> <span>({})</span></li>",
                ev.sequence,
                escape_html(&ev.topic),
                escape_html(&ev.source)
            ));
        }
        if items.is_empty() {
            items.push_str("<li>No events yet</li>");
        }
        format!(r#"<ul id="event-feed-list" class="event-list">{items}</ul>"#)
    }
}

fn parse_slot_slug(slug: &str) -> Result<UiSlot, String> {
    match slug {
        "left-sidebar" | "LeftSidebar" => Ok(UiSlot::LeftSidebar),
        "right-sidebar" | "RightSidebar" => Ok(UiSlot::RightSidebar),
        "bottom-panel" | "BottomPanel" => Ok(UiSlot::BottomPanel),
        "status-bar" | "StatusBar" => Ok(UiSlot::StatusBar),
        "main-editor" | "MainEditor" => Ok(UiSlot::MainEditor),
        "command-palette" | "CommandPalette" => Ok(UiSlot::CommandPalette),
        "modal" | "Modal" => Ok(UiSlot::Modal),
        other => Err(format!("unknown UI slot '{other}'")),
    }
}

fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
