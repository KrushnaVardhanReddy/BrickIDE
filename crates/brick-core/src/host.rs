use crate::buffer::BufferManager;
use crate::bus::EventCommandBus;
use crate::slots::SlotManager;
use brick_sdk::{
    BrickContext, BrickError, BrickExtension, BrickManifest, BufferId, BufferSnapshot, Capability,
    SubscriptionId, TextEdit, UiSlot,
};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock, Weak};

struct LoadedBrick {
    manifest: BrickManifest,
    extension: Arc<dyn BrickExtension>,
    context: Arc<CoreBrickContext>,
}

/// Capability-scoped [`BrickContext`] implementation backed by [`BrickHost`].
struct CoreBrickContext {
    brick_id: String,
    capabilities: HashSet<Capability>,
    host: Weak<BrickHost>,
    extension: Weak<dyn BrickExtension>,
}

impl BrickContext for CoreBrickContext {
    fn brick_id(&self) -> &str {
        &self.brick_id
    }

    fn has_capability(&self, cap: Capability) -> bool {
        self.capabilities.contains(&cap)
    }

    fn subscribe(&self, topic_pattern: &str) -> Result<SubscriptionId, BrickError> {
        self.require_capability(Capability::EventsSubscribe)?;
        let host = self.upgrade_host()?;
        self.ensure_loaded(&host)?;
        let ext = self.extension.clone();
        let host_weak = self.host.clone();
        let brick_id = self.brick_id.clone();

        let sub_id = host.bus.subscribe(
            &self.brick_id,
            topic_pattern,
            Arc::new(move |event| {
                let (Some(host), Some(ext)) = (host_weak.upgrade(), ext.upgrade()) else {
                    return Ok(());
                };
                let Some(ctx) = host.context_for(&brick_id) else {
                    return Ok(());
                };
                ext.on_event(&*ctx, event)
            }),
        )?;

        if let Err(err) = self.ensure_loaded(&host) {
            host.bus.unsubscribe(sub_id);
            return Err(err);
        }

        Ok(sub_id)
    }

    fn emit_event(&self, topic: &str, payload: serde_json::Value) -> Result<(), BrickError> {
        self.require_capability(Capability::EventsPublish)?;
        let host = self.upgrade_host()?;
        host.bus.publish(&self.brick_id, topic, payload)?;
        Ok(())
    }

    fn register_command(&self, command: &str) -> Result<(), BrickError> {
        self.require_capability(Capability::CommandsRegister)?;
        let host = self.upgrade_host()?;
        self.ensure_loaded(&host)?;
        let ext = self.extension.clone();
        let host_weak = self.host.clone();
        let brick_id = self.brick_id.clone();

        host.bus.register_command(
            &self.brick_id,
            command,
            Arc::new(move |cmd, payload| {
                let host = host_weak
                    .upgrade()
                    .ok_or_else(|| BrickError::Internal("brick host shut down".into()))?;
                let ext = ext
                    .upgrade()
                    .ok_or_else(|| BrickError::NotFound(format!("brick '{brick_id}' unloaded")))?;
                let ctx = host
                    .context_for(&brick_id)
                    .ok_or_else(|| BrickError::NotFound(format!("brick '{brick_id}' unloaded")))?;
                ext.on_command(&*ctx, cmd, payload)
            }),
        )?;

        if let Err(err) = self.ensure_loaded(&host) {
            host.bus.remove_brick(&self.brick_id);
            return Err(err);
        }

        Ok(())
    }

    fn dispatch_command(
        &self,
        command: &str,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value, BrickError> {
        self.require_capability(Capability::CommandsExecute)?;
        let host = self.upgrade_host()?;
        host.bus.dispatch_command(command, payload)
    }

    fn read_active_buffer(&self) -> Result<Option<BufferSnapshot>, BrickError> {
        self.require_capability(Capability::BufferRead)?;
        let host = self.upgrade_host()?;
        host.buffers.active_buffer()
    }

    fn read_buffer(&self, id: BufferId) -> Result<BufferSnapshot, BrickError> {
        self.require_capability(Capability::BufferRead)?;
        let host = self.upgrade_host()?;
        host.buffers.get(id)
    }

    fn apply_buffer_edit(&self, id: BufferId, edit: TextEdit) -> Result<u64, BrickError> {
        self.require_capability(Capability::BufferWrite)?;
        let host = self.upgrade_host()?;
        host.buffers.apply_edit(id, edit)
    }

    fn request_slot_refresh(&self, slot: UiSlot) -> Result<(), BrickError> {
        self.require_capability(Capability::UiSlot)?;
        let host = self.upgrade_host()?;
        host.slots.request_refresh(slot, Some(&self.brick_id))
    }
}

impl CoreBrickContext {
    fn upgrade_host(&self) -> Result<Arc<BrickHost>, BrickError> {
        self.host
            .upgrade()
            .ok_or_else(|| BrickError::Internal("brick host shut down".into()))
    }

    fn ensure_loaded(&self, host: &BrickHost) -> Result<(), BrickError> {
        if host.context_for(&self.brick_id).is_none() {
            return Err(BrickError::NotFound(format!(
                "brick '{}' is not loaded",
                self.brick_id
            )));
        }
        Ok(())
    }
}

/// Coordinates the three core subsystems and manages Brick lifecycles.
pub struct BrickHost {
    buffers: Arc<BufferManager>,
    bus: Arc<EventCommandBus>,
    slots: Arc<SlotManager>,
    bricks: RwLock<HashMap<String, LoadedBrick>>,
}

impl BrickHost {
    /// Creates a new `BrickHost` with wired [`BufferManager`], [`EventCommandBus`], and [`SlotManager`].
    pub fn new() -> Arc<Self> {
        let bus = Arc::new(EventCommandBus::new());
        let buffers = Arc::new(BufferManager::with_bus(Arc::clone(&bus)));
        let slots = Arc::new(SlotManager::with_bus(Arc::clone(&bus)));

        let host = Arc::new(Self {
            buffers,
            bus,
            slots,
            bricks: RwLock::new(HashMap::new()),
        });

        let host_weak = Arc::downgrade(&host);
        let _ = host.bus.subscribe_internal(
            "core:file-saved-hook",
            "buffer:saved",
            Arc::new(move |event| {
                let Some(host) = host_weak.upgrade() else {
                    return Ok(());
                };
                let Some(path) = event.payload["path"].as_str() else {
                    return Ok(());
                };
                let Some(buf_id) = event.payload["buffer_id"].as_u64() else {
                    return Ok(());
                };
                let Ok(snap) = host.buffers.get(BufferId::new(buf_id)) else {
                    return Ok(());
                };
                let extensions: Vec<Arc<dyn BrickExtension>> = {
                    let bricks = host.bricks.read().expect("bricks lock poisoned");
                    bricks
                        .values()
                        .filter(|b| b.context.has_capability(Capability::BufferRead))
                        .map(|b| Arc::clone(&b.extension))
                        .collect()
                };
                for ext in extensions {
                    ext.on_file_saved(path, &snap.content);
                }
                Ok(())
            }),
        );

        host
    }

    pub fn buffers(&self) -> &Arc<BufferManager> {
        &self.buffers
    }

    pub fn bus(&self) -> &Arc<EventCommandBus> {
        &self.bus
    }

    pub fn slots(&self) -> &Arc<SlotManager> {
        &self.slots
    }

    /// Parses `toml_str` as a [`BrickManifest`] and loads `extension`.
    pub fn load_brick_from_toml(
        self: &Arc<Self>,
        toml_str: &str,
        extension: Arc<dyn BrickExtension>,
    ) -> Result<(), BrickError> {
        let manifest = BrickManifest::from_toml(toml_str)?;
        self.load_brick(manifest, extension)
    }

    /// Validates `manifest`, enforces permissions, calls `on_load`, and mounts UI slots.
    pub fn load_brick(
        self: &Arc<Self>,
        manifest: BrickManifest,
        extension: Arc<dyn BrickExtension>,
    ) -> Result<(), BrickError> {
        manifest.validate()?;
        let brick_id = manifest.brick.id.clone();

        if extension.id() != brick_id {
            return Err(BrickError::InvalidManifest(format!(
                "manifest id '{brick_id}' does not match extension id '{}'",
                extension.id()
            )));
        }

        if let Some(_ui) = &manifest.ui {
            if !manifest.has_capability(&Capability::UiSlot) {
                return Err(BrickError::PermissionDenied {
                    brick_id,
                    capability: Capability::UiSlot,
                });
            }
        }

        let capabilities: HashSet<Capability> =
            manifest.permissions.capabilities.iter().copied().collect();

        let context = Arc::new(CoreBrickContext {
            brick_id: brick_id.clone(),
            capabilities,
            host: Arc::downgrade(self),
            extension: Arc::downgrade(&extension),
        });

        {
            let mut bricks = self.bricks.write().expect("bricks lock poisoned");
            if bricks.contains_key(&brick_id) {
                return Err(BrickError::AlreadyExists(format!(
                    "brick '{brick_id}' is already loaded"
                )));
            }
            bricks.insert(
                brick_id.clone(),
                LoadedBrick {
                    manifest: manifest.clone(),
                    extension: Arc::clone(&extension),
                    context: Arc::clone(&context),
                },
            );
        }

        if let Err(err) = extension.on_load(&*context) {
            self.rollback_brick(&brick_id);
            return Err(err);
        }

        if let Some(ui) = &manifest.ui {
            let host_weak = Arc::downgrade(self);
            let ext_weak = Arc::downgrade(&extension);
            let slot_brick_id = brick_id.clone();
            if let Err(err) = self.slots.mount(
                &brick_id,
                ui.slot,
                ui.priority,
                ui.title.clone(),
                Arc::new(move |slot| {
                    let (Some(host), Some(ext)) = (host_weak.upgrade(), ext_weak.upgrade()) else {
                        return Ok(None);
                    };
                    let Some(ctx) = host.context_for(&slot_brick_id) else {
                        return Ok(None);
                    };
                    ext.render_slot(slot, &*ctx)
                }),
            ) {
                if self.rollback_brick(&brick_id) {
                    let _ = extension.on_unload(&*context);
                }
                return Err(err);
            }
        }

        if let Err(err) = self.bus.publish(
            "core",
            "brick:loaded",
            json!({
                "brick_id": brick_id,
                "version": manifest.brick.version,
                "tier": manifest.brick.tier,
            }),
        ) {
            if self.rollback_brick(&brick_id) {
                let _ = extension.on_unload(&*context);
            }
            return Err(err);
        }

        Ok(())
    }

    /// Calls `on_unload` and atomically removes the Brick's slots, subscriptions, and commands.
    pub fn unload_brick(&self, brick_id: &str) -> Result<(), BrickError> {
        let loaded = {
            let mut bricks = self.bricks.write().expect("bricks lock poisoned");
            bricks
                .remove(brick_id)
                .ok_or_else(|| BrickError::NotFound(format!("brick '{brick_id}' is not loaded")))?
        };

        let unload_result = loaded.extension.on_unload(&*loaded.context);
        self.slots.unmount_brick(brick_id);
        self.bus.remove_brick(brick_id);

        self.bus.publish(
            "core",
            "brick:unloaded",
            json!({
                "brick_id": brick_id,
            }),
        )?;

        unload_result
    }

    /// Returns the IDs of all currently loaded Bricks, sorted deterministically.
    pub fn loaded_bricks(&self) -> Vec<String> {
        let mut ids: Vec<String> = self
            .bricks
            .read()
            .expect("bricks lock poisoned")
            .keys()
            .cloned()
            .collect();
        ids.sort();
        ids
    }

    /// Returns the manifest of a loaded Brick, if present.
    pub fn brick_manifest(&self, brick_id: &str) -> Option<BrickManifest> {
        self.bricks
            .read()
            .expect("bricks lock poisoned")
            .get(brick_id)
            .map(|b| b.manifest.clone())
    }

    fn context_for(&self, brick_id: &str) -> Option<Arc<CoreBrickContext>> {
        self.bricks
            .read()
            .expect("bricks lock poisoned")
            .get(brick_id)
            .map(|b| Arc::clone(&b.context))
    }

    fn rollback_brick(&self, brick_id: &str) -> bool {
        let removed = self
            .bricks
            .write()
            .expect("bricks lock poisoned")
            .remove(brick_id)
            .is_some();
        self.slots.unmount_brick(brick_id);
        self.bus.remove_brick(brick_id);
        removed
    }
}
