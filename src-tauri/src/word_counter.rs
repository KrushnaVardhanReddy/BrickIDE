use brick_sdk::{
    BrickContext, BrickError, BrickEvent, BrickExtension, HtmlFragment, UiSlot,
};
use serde_json::json;
use std::sync::RwLock;

/// Manifest for the built-in vertical-slice Word Counter Brick.
pub const WORD_COUNTER_MANIFEST: &str = r#"
[brick]
id = "@official/word-counter"
name = "Word Counter"
version = "0.1.0"
tier = "ui"

[ui]
slot = "LeftSidebar"
title = "Word Counter"
priority = 10

[permissions]
capabilities = [
    "buffer:read",
    "events:subscribe",
    "commands:register",
    "ui:slot",
]
"#;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct BufferStats {
    buffer_id: Option<u64>,
    words: usize,
    lines: usize,
    chars: usize,
    version: u64,
    is_dirty: bool,
}

impl BufferStats {
    fn from_content(buffer_id: u64, content: &str, version: u64, is_dirty: bool) -> Self {
        let words = content.split_whitespace().count();
        let lines = if content.is_empty() {
            1
        } else {
            content.split('\n').count()
        };
        let chars = content.chars().count();
        Self {
            buffer_id: Some(buffer_id),
            words,
            lines,
            chars,
            version,
            is_dirty,
        }
    }

    fn to_json(&self) -> serde_json::Value {
        json!({
            "buffer_id": self.buffer_id,
            "words": self.words,
            "lines": self.lines,
            "chars": self.chars,
            "version": self.version,
            "is_dirty": self.is_dirty,
        })
    }
}

/// Vertical-slice Brick demonstrating `brick-sdk` integration in `LeftSidebar`.
#[derive(Default)]
pub struct WordCounterBrick {
    stats: RwLock<BufferStats>,
}

impl WordCounterBrick {
    pub fn new() -> Self {
        Self::default()
    }

    fn sync_from_active_buffer(&self, ctx: &dyn BrickContext) -> Result<BufferStats, BrickError> {
        let next = match ctx.read_active_buffer()? {
            Some(buf) => BufferStats::from_content(
                buf.id.as_u64(),
                &buf.content,
                buf.version,
                buf.is_dirty,
            ),
            None => BufferStats::default(),
        };
        *self.stats.write().expect("stats lock poisoned") = next.clone();
        Ok(next)
    }
}

impl BrickExtension for WordCounterBrick {
    fn id(&self) -> &str {
        "@official/word-counter"
    }

    fn on_load(&self, ctx: &dyn BrickContext) -> Result<(), BrickError> {
        ctx.subscribe("buffer:*")?;
        ctx.register_command("word_counter.recount")?;
        let _ = self.sync_from_active_buffer(ctx)?;
        Ok(())
    }

    fn on_event(&self, ctx: &dyn BrickContext, event: &BrickEvent) -> Result<(), BrickError> {
        if matches!(
            event.topic.as_str(),
            "buffer:opened" | "buffer:changed" | "buffer:saved" | "buffer:closed"
        ) {
            self.sync_from_active_buffer(ctx)?;
            ctx.request_slot_refresh(UiSlot::LeftSidebar)?;
        }
        Ok(())
    }

    fn on_command(
        &self,
        ctx: &dyn BrickContext,
        command: &str,
        _payload: serde_json::Value,
    ) -> Result<serde_json::Value, BrickError> {
        if command == "word_counter.recount" {
            let stats = self.sync_from_active_buffer(ctx)?;
            ctx.request_slot_refresh(UiSlot::LeftSidebar)?;
            return Ok(stats.to_json());
        }
        Err(BrickError::NotFound(format!("unknown command '{command}'")))
    }

    fn render_slot(
        &self,
        slot: UiSlot,
        ctx: &dyn BrickContext,
    ) -> Result<Option<HtmlFragment>, BrickError> {
        if slot != UiSlot::LeftSidebar {
            return Ok(None);
        }

        let stats = self.sync_from_active_buffer(ctx)?;
        let buffer_label = stats
            .buffer_id
            .map(|id| format!("#{id}"))
            .unwrap_or_else(|| "None".to_string());
        let status_badge = if stats.is_dirty {
            r#"<span class="badge badge-dirty">Modified</span>"#
        } else {
            r#"<span class="badge badge-clean">Saved</span>"#
        };

        let html = format!(
            r##"<section class="brick-panel" x-data="{{ showDetails: true }}">
  <header class="brick-header">
    <div>
      <h3>Word Counter</h3>
      <span class="brick-id">@official/word-counter</span>
    </div>
    <button type="button" class="btn-ghost" x-on:click="showDetails = !showDetails" x-text="showDetails ? 'Hide' : 'Show'">Hide</button>
  </header>
  <div class="brick-metrics" x-show="showDetails">
    <div class="metric">
      <span class="metric-label">Words</span>
      <strong class="metric-value">{}</strong>
    </div>
    <div class="metric">
      <span class="metric-label">Lines</span>
      <strong class="metric-value">{}</strong>
    </div>
    <div class="metric">
      <span class="metric-label">Chars</span>
      <strong class="metric-value">{}</strong>
    </div>
  </div>
  <div class="brick-meta" x-show="showDetails">
    <span>Buffer {} · v{}</span>
    {}
  </div>
  <div class="brick-actions">
    <button
      type="button"
      class="btn-primary"
      hx-post="/commands/word_counter.recount"
      hx-target="#slot-left-sidebar"
      hx-swap="outerHTML"
    >
      Recount via HTMX
    </button>
  </div>
</section>"##,
            stats.words, stats.lines, stats.chars, buffer_label, stats.version, status_badge
        );

        Ok(Some(HtmlFragment::new(html)))
    }
}
