//! Microkernel core for BrickIDE: Text Buffer Engine, UI Slot Manager, Event & Command Bus, and Brick Host.

pub mod buffer;
pub mod bus;
pub mod host;
pub mod slots;

pub use buffer::{BufferManager, TextBuffer};
pub use bus::{CommandCallback, EventCallback, EventCommandBus, DEFAULT_MAX_EVENT_DEPTH};
pub use host::BrickHost;
pub use slots::{sanitize_brick_id, SlotInfo, SlotManager, SlotRenderer};
