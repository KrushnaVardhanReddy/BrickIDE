//! Public traits, manifest schema, and context interfaces for BrickIDE.

pub mod error;
pub mod manifest;
pub mod traits;
pub mod types;

pub use error::BrickError;
pub use manifest::{
    BrickManifest, BrickMetadata, BrickTier, Capability, PermissionsConfig, UiConfig, UiSlot,
};
pub use traits::{BrickContext, BrickExtension};
pub use types::{
    BrickEvent, BufferId, BufferSnapshot, HtmlFragment, Position, SubscriptionId, TextEdit,
};
