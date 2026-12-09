//! The Horizon glue: `render_hand` (the moment the original mixin hooks),
//! the mod's config file and its Mods-page toggle.
//!
//! The original injects into `ItemInHandRenderer.tick`, just before the
//! game asks `LocalPlayer.isHandsBusy()`, and while the hands are busy it
//! writes the held stack and the equip height 1.4 back into the renderer. On
//! Horizon the equip height is the game's own (`first_person::HandHeights`)
//! and a mod cannot set it, but `render_hand` runs once per hand just before
//! that hand is drawn and carries the pose the game is about to draw with.
//! Lifting that pose by the game's own displacement puts the hand, its item
//! and its bare arm exactly where a fully-equipped hand is drawn — the state
//! the original forces by clamping the height to 1.0.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use mod_api::{
    self, ClientHost, Config, ConfigFile, ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent,
    Flow, Hooks, HostSide, RegisterConfigsEvent, Registrar, RegistrationContext, RenderHandEvent,
    SettingSpec,
};

use crate::config::{self, ClientConfig};
use crate::logic;

/// The mod id the manifest and the config file use.
const MOD_ID: &str = "boatiview";

/// The Mods-page toggle: the original's `show_hands`, under the original's
/// own translation keys.
const SHOW_HANDS_SETTING: &str = "show_hands";
const SHOW_HANDS_LABEL: &str = "boatiview.configuration.show_hands";
const SHOW_HANDS_TOOLTIP: &str = "boatiview.configuration.show_hands.tooltip";

/// The vanilla gameplay mappings `LocalPlayer.isHandsBusy` reads: a
/// movement key held while paddling.
const MOVEMENT_KEYS: [&str; 4] = ["key.forward", "key.back", "key.left", "key.right"];

/// Every vanilla boat and raft id ends in one of these.
const BOAT_SUFFIXES: [&str; 2] = ["_boat", "_raft"];

/// The mod.
pub struct Mod {
    /// The original's client config, as `config/boatiview/client.toml` reads.
    config: Mutex<ClientConfig>,
    /// Whether the hand is being held up: set while the player paddles, and
    /// kept until the game's equip height has come back to 0, so releasing a
    /// key does not drop the hand for the ticks the game needs to raise it.
    lifting: AtomicBool,
    /// Whether the Mods-page toggle has been started from the config file in
    /// this session. The file is the original's only switch, so the toggle
    /// must not keep a stale value that contradicts it.
    seeded: AtomicBool,
}

impl Default for Mod {
    fn default() -> Self {
        Self {
            config: Mutex::new(ClientConfig::default()),
            lifting: AtomicBool::new(false),
            seeded: AtomicBool::new(false),
        }
    }
}

impl Mod {
    fn config(&self) -> ClientConfig {
        self.config
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Starts the Mods-page toggle from the original's file, once per session,
    /// and answers whether the feature is on.
    ///
    /// The original has one switch: `BConfig.BClientConfig.show_hands`, read
    /// from `config/boatiview/client.toml`. The Mods-page toggle is this port's
    /// own way of flipping the same option, and Horizon keeps the player's
    /// choice in `horizon-mod-data/<mod id>/show_hands`; a value left there by
    /// an older build would otherwise decide against the file. So on the first
    /// hand drawn with the hands busy, a choice that differs from the file is
    /// replaced by it — the file's value, `true` by default, is what the
    /// runtime starts from. After that the toggle is the player's again.
    fn show_hands(&self, host: &dyn ClientHost, config: &ClientConfig) -> bool {
        if !self.seeded.swap(true, Ordering::Relaxed)
            && host.setting_bool(SHOW_HANDS_SETTING) != Some(config.show_hands)
        {
            let value = if config.show_hands { "true" } else { "false" };
            host.set_setting(MOD_ID, SHOW_HANDS_SETTING, value);
        }
        config.show_hands
            && host
                .setting_bool(SHOW_HANDS_SETTING)
                .unwrap_or(logic::DEFAULT_SHOW_HANDS)
    }

    /// Reads a registered config of this mod's. Every mod hears every config,
    /// so the id and the file are checked first.
    fn read_config(&self, file: &ConfigFile) {
        if file.mod_id != MOD_ID || file.file != config::CONFIG_FILE {
            return;
        }
        let parsed = config::parse(&file.text);
        *self
            .config
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = parsed;
    }
}

/// `LocalPlayer.isHandsBusy`: paddling a boat this player controls. Horizon
/// reads it as riding a boat plus a movement key held, so this does too.
fn rowing(host: &dyn ClientHost) -> bool {
    let moving = MOVEMENT_KEYS.iter().any(|key| {
        host.mapping(key)
            .ok()
            .flatten()
            .is_some_and(|mapping| mapping.down)
    });
    if !moving {
        return false;
    }
    // The view follows the local player in first person; a camera on another
    // entity is not the player's own hands.
    let Some(player) = host.camera_entity() else {
        return false;
    };
    let Some(vehicle) = player.vehicle(host) else {
        return false;
    };
    vehicle
        .kind(host)
        .is_some_and(|kind| is_boat(&kind.id(host)))
}

fn is_boat(id: &str) -> bool {
    BOAT_SUFFIXES.iter().any(|suffix| id.ends_with(suffix))
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let spec = SettingSpec::toggle(
            SHOW_HANDS_SETTING,
            SHOW_HANDS_LABEL,
            logic::DEFAULT_SHOW_HANDS,
        )
        .tooltip(SHOW_HANDS_TOOLTIP);
        let _ = r.register_setting(spec);
    }

    fn register_configs(&self, _: HostSide<'_>, event: &mut RegisterConfigsEvent<'_>) {
        event.configs.push(
            Config::new(MOD_ID, ConfigKind::Client, config::DEFAULT_TEXT)
                .file(config::CONFIG_FILE),
        );
    }

    fn config_loading(&self, _: HostSide<'_>, event: &mut ConfigLoadingEvent<'_>) {
        self.read_config(&event.config);
    }

    fn config_reloading(&self, _: HostSide<'_>, event: &mut ConfigReloadingEvent<'_>) {
        self.read_config(&event.config);
    }

    fn render_hand(&self, host: &dyn ClientHost, event: &mut RenderHandEvent<'_, '_>) -> Flow {
        let equip = event.render.equip;
        if !(equip > 0.0) {
            // Fully equipped: the game is not dropping this hand, so nothing
            // is being held up any more.
            self.lifting.store(false, Ordering::Relaxed);
            return Flow::Continue;
        }
        if rowing(host) {
            self.lifting.store(true, Ordering::Relaxed);
        }
        if !self.lifting.load(Ordering::Relaxed) {
            return Flow::Continue;
        }
        let config = self.config();
        // The original's `Services.CONFIG_HELPER.showHands()`.
        if !self.show_hands(host, &config) {
            return Flow::Continue;
        }
        // `BuiltInRegistries.ITEM.getKey` of the stack the hand shows: the
        // original reads the held stack, and the game shows that one once the
        // hand is down.
        let item = match event.render.stack {
            Some(stack) => stack.item().id(host),
            None => logic::EMPTY_ITEM.to_owned(),
        };
        // Every case goes through the same decision: `whitelist_only` off lifts
        // whatever the hand holds, an empty hand included; on, the list is the
        // original's filter.
        if let Some(lift) = logic::lift(
            config.whitelist_only,
            &config.whitelisted_items,
            &item,
            equip,
        ) {
            event.render.translation[1] += lift;
        }
        Flow::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boats_and_rafts_are_the_vehicles_the_original_counts() {
        for id in [
            "minecraft:oak_boat",
            "minecraft:spruce_chest_boat",
            "minecraft:bamboo_raft",
            "minecraft:bamboo_chest_raft",
            "modid:custom_boat",
        ] {
            assert!(is_boat(id), "{id}");
        }
        for id in [
            "minecraft:minecart",
            "minecraft:item",
            "minecraft:boatman",
            "minecraft:pig",
        ] {
            assert!(!is_boat(id), "{id}");
        }
    }

    #[test]
    fn the_config_file_is_the_one_the_original_writes() {
        let registered = Config::new(MOD_ID, ConfigKind::Client, config::DEFAULT_TEXT)
            .file(config::CONFIG_FILE);
        assert_eq!(registered.mod_id, "boatiview");
        assert_eq!(registered.file, "boatiview/client.toml");
        assert_eq!(config::parse(&registered.default), ClientConfig::default());
    }
}
