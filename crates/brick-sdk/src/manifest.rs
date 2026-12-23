use crate::BrickError;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

/// Capabilities a Brick may request in `brick.toml` under `[permissions]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Capability {
    FsRead,
    FsWrite,
    BufferRead,
    BufferWrite,
    EventsSubscribe,
    EventsPublish,
    CommandsRegister,
    CommandsExecute,
    UiSlot,
    NetFetch,
    TerminalExec,
    SidecarSpawn,
}

impl Capability {
    /// Returns the canonical `brick.toml` capability string.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::FsRead => "fs:read",
            Self::FsWrite => "fs:write",
            Self::BufferRead => "buffer:read",
            Self::BufferWrite => "buffer:write",
            Self::EventsSubscribe => "events:subscribe",
            Self::EventsPublish => "events:publish",
            Self::CommandsRegister => "commands:register",
            Self::CommandsExecute => "commands:execute",
            Self::UiSlot => "ui:slot",
            Self::NetFetch => "net:fetch",
            Self::TerminalExec => "terminal:exec",
            Self::SidecarSpawn => "sidecar:spawn",
        }
    }
}

impl fmt::Display for Capability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Capability {
    type Err = BrickError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "fs:read" => Ok(Self::FsRead),
            "fs:write" => Ok(Self::FsWrite),
            "buffer:read" => Ok(Self::BufferRead),
            "buffer:write" => Ok(Self::BufferWrite),
            "events:subscribe" => Ok(Self::EventsSubscribe),
            "events:publish" => Ok(Self::EventsPublish),
            "commands:register" => Ok(Self::CommandsRegister),
            "commands:execute" => Ok(Self::CommandsExecute),
            "ui:slot" => Ok(Self::UiSlot),
            "net:fetch" => Ok(Self::NetFetch),
            "terminal:exec" => Ok(Self::TerminalExec),
            "sidecar:spawn" => Ok(Self::SidecarSpawn),
            other => Err(BrickError::InvalidManifest(format!(
                "unknown capability '{other}'"
            ))),
        }
    }
}

impl Serialize for Capability {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Capability {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        raw.parse::<Self>().map_err(serde::de::Error::custom)
    }
}

/// Extension runtime tier declared in `[brick].tier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrickTier {
    Ui,
    Wasm,
    Sidecar,
}

/// Standard UI layout slots managed by `brick-core`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum UiSlot {
    LeftSidebar,
    RightSidebar,
    BottomPanel,
    StatusBar,
    MainEditor,
    CommandPalette,
    Modal,
}

impl UiSlot {
    /// Returns the DOM-safe slug used in `id="slot-<slot_name>"`.
    pub const fn slot_name(&self) -> &'static str {
        match self {
            Self::LeftSidebar => "left-sidebar",
            Self::RightSidebar => "right-sidebar",
            Self::BottomPanel => "bottom-panel",
            Self::StatusBar => "status-bar",
            Self::MainEditor => "main-editor",
            Self::CommandPalette => "command-palette",
            Self::Modal => "modal",
        }
    }
}

/// Metadata table `[brick]` inside `brick.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrickMetadata {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    pub version: String,
    pub tier: BrickTier,
}

/// Optional UI contribution table `[ui]` inside `brick.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiConfig {
    pub slot: UiSlot,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub priority: i32,
}

/// Permissions table `[permissions]` inside `brick.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionsConfig {
    #[serde(default)]
    pub capabilities: Vec<Capability>,
}

/// Parsed and validated `brick.toml` manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrickManifest {
    pub brick: BrickMetadata,
    #[serde(default)]
    pub ui: Option<UiConfig>,
    #[serde(default)]
    pub permissions: PermissionsConfig,
}

impl BrickManifest {
    /// Parses a `brick.toml` string and validates all manifest and permission constraints.
    pub fn from_toml(input: &str) -> Result<Self, BrickError> {
        let manifest: Self = toml::from_str(input)
            .map_err(|err| BrickError::InvalidManifest(err.to_string()))?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Validates manifest fields and tier/capability constraints.
    pub fn validate(&self) -> Result<(), BrickError> {
        let id = self.brick.id.trim();
        if id.is_empty() {
            return Err(BrickError::InvalidManifest(
                "brick.id must not be empty".to_string(),
            ));
        }
        if id == "core" || id.starts_with("core:") {
            return Err(BrickError::InvalidManifest(format!(
                "brick.id '{}' is reserved for core",
                self.brick.id
            )));
        }
        if self.brick.version.trim().is_empty() {
            return Err(BrickError::InvalidManifest(
                "brick.version must not be empty".to_string(),
            ));
        }

        if self.brick.tier == BrickTier::Ui {
            for cap in &self.permissions.capabilities {
                if matches!(cap, Capability::SidecarSpawn | Capability::TerminalExec) {
                    return Err(BrickError::InvalidManifest(format!(
                        "tier 'ui' brick '{}' cannot request capability '{cap}'",
                        self.brick.id
                    )));
                }
            }
        }

        Ok(())
    }

    /// Returns `true` if the manifest grants the requested capability.
    pub fn has_capability(&self, cap: &Capability) -> bool {
        self.permissions.capabilities.contains(cap)
    }
}
