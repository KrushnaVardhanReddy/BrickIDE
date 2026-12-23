use crate::bus::EventCommandBus;
use brick_sdk::{BrickError, HtmlFragment, UiSlot};
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// Callback invoked by [`SlotManager`] to render a Brick's HTML fragment for a slot.
pub type SlotRenderer =
    Arc<dyn Fn(UiSlot) -> Result<Option<HtmlFragment>, BrickError> + Send + Sync>;

/// Metadata describing a Brick mounted in a UI slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotInfo {
    pub brick_id: String,
    pub slot: UiSlot,
    pub priority: i32,
    pub title: Option<String>,
}

#[derive(Clone)]
struct SlotEntry {
    info: SlotInfo,
    renderer: SlotRenderer,
}

#[derive(Default)]
struct SlotState {
    entries: Vec<SlotEntry>,
    active_brick_id: Option<String>,
}

/// Manages UI layout slots where Bricks mount and render HTMX + Alpine.js fragments.
pub struct SlotManager {
    slots: RwLock<HashMap<UiSlot, SlotState>>,
    bus: Option<Arc<EventCommandBus>>,
}

impl Default for SlotManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SlotManager {
    /// Creates a standalone `SlotManager` without an attached Event Bus.
    pub fn new() -> Self {
        Self {
            slots: RwLock::new(HashMap::new()),
            bus: None,
        }
    }

    /// Creates a `SlotManager` wired to emit slot lifecycle events onto `bus`.
    pub fn with_bus(bus: Arc<EventCommandBus>) -> Self {
        Self {
            slots: RwLock::new(HashMap::new()),
            bus: Some(bus),
        }
    }

    /// Mounts a Brick into `slot`, sorting entries by `(priority, brick_id)`.
    pub fn mount(
        &self,
        brick_id: &str,
        slot: UiSlot,
        priority: i32,
        title: Option<String>,
        renderer: SlotRenderer,
    ) -> Result<(), BrickError> {
        let mut slots = self.slots.write().expect("slots lock poisoned");
        let state = slots.entry(slot).or_default();

        if state.entries.iter().any(|e| e.info.brick_id == brick_id) {
            return Err(BrickError::AlreadyExists(format!(
                "brick '{brick_id}' is already mounted in slot {slot:?}"
            )));
        }

        state.entries.push(SlotEntry {
            info: SlotInfo {
                brick_id: brick_id.to_string(),
                slot,
                priority,
                title,
            },
            renderer,
        });

        state.entries.sort_by(|a, b| {
            a.info
                .priority
                .cmp(&b.info.priority)
                .then_with(|| a.info.brick_id.cmp(&b.info.brick_id))
        });

        if state.active_brick_id.is_none() {
            state.active_brick_id = Some(brick_id.to_string());
        }

        Ok(())
    }

    /// Returns ordered slot entry metadata for `slot`.
    pub fn entries(&self, slot: UiSlot) -> Vec<SlotInfo> {
        let slots = self.slots.read().expect("slots lock poisoned");
        slots
            .get(&slot)
            .map(|s| s.entries.iter().map(|e| e.info.clone()).collect())
            .unwrap_or_default()
    }

    /// Returns the currently active Brick ID for `slot`, if any.
    pub fn active_brick(&self, slot: UiSlot) -> Option<String> {
        self.slots
            .read()
            .expect("slots lock poisoned")
            .get(&slot)
            .and_then(|s| s.active_brick_id.clone())
    }

    /// Sets the active Brick for `slot` and emits `ui:slot_activated`.
    pub fn set_active(&self, slot: UiSlot, brick_id: &str) -> Result<(), BrickError> {
        {
            let mut slots = self.slots.write().expect("slots lock poisoned");
            let state = slots.get_mut(&slot).ok_or_else(|| {
                BrickError::NotFound(format!("brick '{brick_id}' is not mounted in {slot:?}"))
            })?;
            if !state.entries.iter().any(|e| e.info.brick_id == brick_id) {
                return Err(BrickError::NotFound(format!(
                    "brick '{brick_id}' is not mounted in {slot:?}"
                )));
            }
            state.active_brick_id = Some(brick_id.to_string());
        }

        if let Some(bus) = &self.bus {
            bus.publish(
                "core",
                "ui:slot_activated",
                json!({
                    "slot": slot,
                    "brick_id": brick_id,
                }),
            )?;
        }
        Ok(())
    }

    /// Renders a single Brick's fragment for `slot` wrapped in its isolated `#brick-<id>` container.
    pub fn render_brick(
        &self,
        slot: UiSlot,
        brick_id: &str,
    ) -> Result<Option<HtmlFragment>, BrickError> {
        let renderer = {
            let slots = self.slots.read().expect("slots lock poisoned");
            slots
                .get(&slot)
                .and_then(|s| s.entries.iter().find(|e| e.info.brick_id == brick_id))
                .map(|e| Arc::clone(&e.renderer))
        }
        .ok_or_else(|| {
            BrickError::NotFound(format!("brick '{brick_id}' is not mounted in {slot:?}"))
        })?;

        match (renderer)(slot) {
            Ok(Some(frag)) => Ok(Some(wrap_brick_fragment(brick_id, frag.html()))),
            Ok(None) => Ok(None),
            Err(err) => {
                self.emit_render_error(brick_id, slot, &err);
                Err(err)
            }
        }
    }

    /// Renders all mounted Bricks in `slot` inside `<div id="slot-<slot_name>">...</div>`.
    pub fn render_slot(&self, slot: UiSlot) -> Result<HtmlFragment, BrickError> {
        let entries: Vec<(String, SlotRenderer)> = {
            let slots = self.slots.read().expect("slots lock poisoned");
            slots
                .get(&slot)
                .map(|s| {
                    s.entries
                        .iter()
                        .map(|e| (e.info.brick_id.clone(), Arc::clone(&e.renderer)))
                        .collect()
                })
                .unwrap_or_default()
        };

        let mut body = String::new();
        for (brick_id, renderer) in entries {
            match (renderer)(slot) {
                Ok(Some(frag)) => {
                    body.push_str(wrap_brick_fragment(&brick_id, frag.html()).html());
                }
                Ok(None) => {}
                Err(err) => {
                    self.emit_render_error(&brick_id, slot, &err);
                }
            }
        }

        Ok(HtmlFragment::new(format!(
            "<div id=\"slot-{}\">{body}</div>",
            slot.slot_name()
        )))
    }

    /// Emits `ui:slot_refresh` so the UI host re-renders the targeted slot or Brick.
    pub fn request_refresh(&self, slot: UiSlot, brick_id: Option<&str>) -> Result<(), BrickError> {
        if let Some(bus) = &self.bus {
            bus.publish(
                brick_id.unwrap_or("core"),
                "ui:slot_refresh",
                json!({
                    "slot": slot,
                    "brick_id": brick_id,
                }),
            )?;
        }
        Ok(())
    }

    /// Unmounts `brick_id` from all slots and updates `active_brick_id` if needed.
    pub fn unmount_brick(&self, brick_id: &str) {
        let mut slots = self.slots.write().expect("slots lock poisoned");
        for state in slots.values_mut() {
            state.entries.retain(|e| e.info.brick_id != brick_id);
            if state.active_brick_id.as_deref() == Some(brick_id) {
                state.active_brick_id = state.entries.first().map(|e| e.info.brick_id.clone());
            }
        }
    }

    fn emit_render_error(&self, brick_id: &str, slot: UiSlot, err: &BrickError) {
        if let Some(bus) = &self.bus {
            let _ = bus.publish(
                "core",
                "brick:error",
                json!({
                    "brick_id": brick_id,
                    "slot": slot,
                    "error": err.to_string(),
                }),
            );
        }
    }
}

/// Converts a Brick ID (e.g. `"@official/file-explorer"`) into a DOM-safe `id` suffix.
pub fn sanitize_brick_id(brick_id: &str) -> String {
    let mut out = String::with_capacity(brick_id.len());
    let mut prev_dash = false;
    for ch in brick_id.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !out.is_empty() && !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "unknown".to_string()
    } else {
        out
    }
}

fn wrap_brick_fragment(brick_id: &str, html: &str) -> HtmlFragment {
    HtmlFragment::new(format!(
        "<div id=\"brick-{}\">{html}</div>",
        sanitize_brick_id(brick_id)
    ))
}
