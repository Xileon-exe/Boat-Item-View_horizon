//! The Horizon glue: `render_hand` (the moment the original mixin hooks),
//! the mod's config file, its Mods-page toggle and its diagnostic file.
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
    self, ClientHost, Config, ConfigFile, ConfigKind, ConfigLoadingEvent, ConfigPath,
    ConfigReloadingEvent, Flow, Hand, Hooks, HostSide, ItemKey, ItemStack, ModelPart,
    RegisterConfigsEvent, Registrar, RegistrationContext, RenderArmEvent, RenderHandEvent,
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

/// Every vanilla boat and raft id ends in one of these.
const BOAT_SUFFIXES: [&str; 2] = ["_boat", "_raft"];

/// The player's first-person arm layers, by arm width: the wide arm first, the
/// slim one second, as `ClientHost::local_player_arm_skin` reports the width.
/// Baked once each: the game reads a vanilla layer no mob has from the
/// resources on every call.
const ARM_LAYERS: [&str; 2] = ["minecraft:player#main", "minecraft:player_slim#main"];

/// The arm parts of those layers, by hand side: the left arm's part is
/// `left_arm`, the right `right_arm`, as `PlayerModel` names them.
const ARM_PARTS: [&str; 2] = ["right_arm", "left_arm"];

/// The arm's own share of a first-person pose's turn outwards
/// (`first_person_arm`: 0.1 radians, the sign the side's own).
const ARM_TURN: f32 = 0.1;

/// The diagnostic file, in the mod's own `horizon-mod-data/boatiview/`.
const DIAG_FILE: &str = "render_hand.txt";

/// The lines kept in the diagnostic file, oldest first.
const DIAG_LINES: usize = 24;

/// How often a steady state is written again, in seconds.
const DIAG_EVERY: u64 = 10;

/// How long one decision stands, in milliseconds: about two ticks. The reads behind it — the
/// player's ride, its vehicle's kind, the config and the held item — cost more than the hook's
/// 100 ms epoch budget can spare when they run for both hands of every frame, and the ride and
/// the held item change far slower than a frame.
const DECISION_MILLIS: u64 = 100;

/// One hand's `render_hand` decision, reused until it is `DECISION_MILLIS` old.
#[derive(Clone, Copy)]
struct Decision {
    /// When it was made, in `ClientHost::millis`.
    at: u64,
    /// The share of the frame's own equip displacement the hand is lifted by, none for no lift.
    /// The share, not the lift: the game interpolates `equip` for every frame, so the lift itself
    /// stays smooth while this decision is reused.
    factor: Option<f32>,
    /// Whether this hand shows a map held **one-handed**: the map's pose drops by the map's own
    /// 1.2, but the arm under it drops by 0.6, so that arm has to come back down after the hand's
    /// lift (`logic::map_arm_move`). False for a two-handed map, whose arms sit under the map's
    /// own pose.
    one_handed_map: bool,
}

/// The stack each hand shows: an item change drops the hand's cached decision, so the lift reads
/// the new item at once.
///
/// The stack's `ItemKey` is a number, not a name, so reading it every frame costs no host call.
#[derive(Clone, Copy, Default)]
struct Held {
    item: [Option<ItemKey>; 2],
    seen: [bool; 2],
}

/// The map hand's own equip displacement and swing, for the arm drawn under a one-handed map:
/// `logic::map_arm_offset` turns the arm by both.
#[derive(Clone, Copy, Default)]
struct ArmDrop {
    /// The hand's own equip displacement, the very value the map's pose is dropped by.
    equip: f32,
    /// The hand's swing, as `render_hand` read it for the map's own hand.
    swing: f32,
}

/// A hand's place in `Held`'s two entries.
fn hand_index(hand: Hand) -> usize {
    if hand == Hand::Main { 0 } else { 1 }
}

impl Held {
    /// Records `item` as the stack `hand` shows now; true when the hand already showed another
    /// one. A hand seen for the first time records its stack without answering a change.
    fn note(&mut self, hand: Hand, item: Option<ItemKey>) -> bool {
        let index = hand_index(hand);
        if self.seen[index] && self.item[index] == item {
            return false;
        }
        let first = !self.seen[index];
        self.seen[index] = true;
        self.item[index] = item;
        !first
    }
}

/// The player's ride, as `render_hand`'s guard reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Ride {
    /// No local player answered: not in a client world, or both reads failed.
    NoPlayer,
    /// On foot.
    OnFoot,
    /// In a vehicle, with its entity kind's id when that read answers.
    Vehicle { id: Option<String> },
}

impl Ride {
    /// Whether this is a boat or a raft: the vehicle the original's
    /// `isHandsBusy` needs, and the one guard the lift keeps.
    ///
    /// A vehicle whose kind this build cannot name counts too: while riding, the
    /// hand is the game's dropped one, and leaving it down is the bug this mod
    /// exists to fix. The diagnostic names the ride (`vehicle:unknown`), so a
    /// wrong guess is visible.
    fn is_boat(&self) -> bool {
        match self {
            Ride::Vehicle { id } => id.as_deref().is_none_or(is_boat),
            _ => false,
        }
    }

    /// A number for the diagnostic's change test: a line is written when this
    /// or `equip` differs from the last one.
    fn code(&self) -> u64 {
        match self {
            Ride::NoPlayer => 0,
            Ride::OnFoot => 1,
            // An unknown ride lifts now, so it shares the boat's code.
            Ride::Vehicle { id: None } => 3,
            Ride::Vehicle { id: Some(id) } if is_boat(id) => 3,
            Ride::Vehicle { id: Some(_) } => 4,
        }
    }

    /// The diagnostic's word for it.
    fn describe(&self) -> String {
        match self {
            Ride::NoPlayer => "no_local_player".to_owned(),
            Ride::OnFoot => "on_foot".to_owned(),
            Ride::Vehicle { id: None } => "vehicle:unknown".to_owned(),
            Ride::Vehicle { id: Some(id) } => format!("vehicle:{id}"),
        }
    }
}

/// The diagnostic file's state: the last line written and the lines kept.
#[derive(Default)]
struct Diagnostics {
    /// The second of the last line, and the state it described.
    written: Option<(u64, u64)>,
    /// The lines written, oldest first, at most `DIAG_LINES` of them.
    lines: Vec<String>,
}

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
    /// The diagnostic file's last lines: which conditions `render_hand` saw.
    diagnostics: Mutex<Diagnostics>,
    /// Each hand's last decision, so the heavy reads run a few times a second, not every hand of
    /// every frame. One per hand: a map is lifted by 1.2 and everything else by 0.6, and the two
    /// hands can hold different things.
    decisions: Mutex<[Option<Decision>; 2]>,
    /// The stack each hand shows: an item change drops its cached decision.
    held: Mutex<Held>,
    /// When each hand last got a new stack, in `ClientHost::millis`: the game's
    /// item-change dip is played from there while the hand is held up.
    swaps: Mutex<[Option<u64>; 2]>,
    /// The equip displacement and swing of the arms drawn after this hand's
    /// `render_hand`, when it holds a one-handed map (`logic::map_arm_offset`),
    /// nothing for every other hand. The game draws a held map's arms right
    /// after the hand whose pose covers them, through `render_arm`.
    arm_drop: Mutex<ArmDrop>,
    /// The player's arm models, baked once each: wide first, then slim. The
    /// arms under a one-handed map are drawn from these when the hand's lift is
    /// undone for them, so the hand holds the map where vanilla draws it.
    arm_models: Mutex<[Option<ModelPart>; 2]>,
}

impl Default for Mod {
    fn default() -> Self {
        Self {
            config: Mutex::new(ClientConfig::default()),
            lifting: AtomicBool::new(false),
            seeded: AtomicBool::new(false),
            diagnostics: Mutex::new(Diagnostics::default()),
            decisions: Mutex::new([None, None]),
            held: Mutex::new(Held::default()),
            swaps: Mutex::new([None, None]),
            arm_drop: Mutex::new(ArmDrop::default()),
            arm_models: Mutex::new([None, None]),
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

impl Mod {
    /// Writes the last `render_hand` states to
    /// `horizon-mod-data/boatiview/render_hand.txt`: what `equip` was, what the
    /// player rides and the lift that was applied. It says whether the hook
    /// runs and which of its conditions breaks.
    ///
    /// It writes at most one line a second, and then only when `equip` or the
    /// ride changed, or ten seconds have passed since the last line, so a
    /// steady world does not make the file grow.
    fn diagnose(&self, host: &dyn ClientHost, equip: f32, ride: &Ride, lift: Option<f32>) {
        let second = host.millis() / 1_000;
        let Ok(path) = ConfigPath::new(DIAG_FILE) else {
            return;
        };
        let mut diagnostics = self
            .diagnostics
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((last, last_state)) = diagnostics.written {
            if second <= last {
                return;
            }
            if last_state == state_of(equip, ride) && second - last < DIAG_EVERY {
                return;
            }
        }
        let lift = match lift {
            Some(lift) => format!("{lift:.2}"),
            None => "none".to_owned(),
        };
        diagnostics.lines.push(format!(
            "{second}s equip={equip:.2} ride={} lift={lift}",
            ride.describe()
        ));
        let extra = diagnostics.lines.len().saturating_sub(DIAG_LINES);
        diagnostics.lines.drain(..extra);
        let mut text = diagnostics.lines.join("\n");
        text.push('\n');
        // The lines stay in memory: writing the file from a render hook costs more than the
        // 100 ms epoch budget can spare on a slow disk, and that write stopped the mod's group.
        // `render_hand.txt` from an older build is left as it was.
        let _ = (path, text);
        diagnostics.written = Some((second, state_of(equip, ride)));
    }
}

/// The diagnostic's state: `equip` in hundredths and the ride, so a line is
/// written when either changes.
fn state_of(equip: f32, ride: &Ride) -> u64 {
    let equip = (equip.max(0.0) * 100.0).round() as u64;
    equip | ride.code() << 32
}

/// What the local player rides. The original's `isHandsBusy` is "paddling a
/// boat this player controls"; Horizon answers that with the player's vehicle,
/// so this does too, and only the boat or raft test is left.
///
/// It reads the local player first, then the camera entity, which is that same
/// player in first person; a movement key is not read, since Horizon's own
/// `hands_busy` does not need one and a mapping that answers nothing must not
/// stop the lift.
fn ride(host: &dyn ClientHost) -> Ride {
    // Both views of the player are asked, not only the first that answers: the
    // local player has no vehicle while its camera entity, the same player in
    // first person, is the boat's passenger. A ride found on either wins.
    let mut player_seen = false;
    for player in [
        host.local_player().map(|player| player.entity()),
        host.camera_entity(),
    ]
    .into_iter()
    .flatten()
    {
        player_seen = true;
        if let Some(vehicle) = player.vehicle(host) {
            return Ride::Vehicle {
                id: vehicle.kind(host).map(|kind| kind.id(host)),
            };
        }
    }
    if player_seen {
        Ride::OnFoot
    } else {
        Ride::NoPlayer
    }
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
        let now = host.millis();
        let hand = event.render.hand;
        let index = hand_index(hand);
        let equip = event.render.equip;

        // The arms drawn after this hand start with nothing to undo; a one-handed map sets the
        // drop below, once the lift it belongs to is known.
        self.set_arm_drop(ArmDrop::default());

        // A new stack in this hand makes the decision below read the new item at once instead of
        // holding the old one's share.
        let swapped = self
            .held
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .note(hand, event.render.stack.map(|stack| stack.item()));

        // Fully equipped: the game is not dropping this hand, so there is nothing to lift.
        // The cached decision is dropped here, so the first frame that drops the hand (the
        // first tick of rowing, or a swap) decides at once instead of reusing a stale `None`
        // for up to `DECISION_MILLIS`. That stale `None` was the step at the start of the
        // rowing: the game lowered the hands for two ticks before the mod lifted them back.
        if !(equip > 0.0) {
            self.lifting.store(false, Ordering::Relaxed);
            self.decisions.lock().unwrap_or_else(|e| e.into_inner())[index] = None;
            return Flow::Continue;
        }

        let held = self.decisions.lock().unwrap_or_else(|e| e.into_inner())[index];
        let (factor, one_handed_map) = match held {
            Some(decision) if !swapped && now.saturating_sub(decision.at) < DECISION_MILLIS => {
                (decision.factor, decision.one_handed_map)
            }
            _ => {
                let (factor, one_handed_map) = self.decide(host, equip, event.render.stack, hand);
                self.decisions.lock().unwrap_or_else(|e| e.into_inner())[index] = Some(Decision {
                    at: now,
                    factor,
                    one_handed_map,
                });
                (factor, one_handed_map)
            }
        };

        // A new stack in this hand plays the game's own item change at once: the hand gives up
        // a share of the lift for a few ticks, so the new item drops and rises as a fully
        // equipped hand does. Nothing is delayed or held back, and the dip ends on its own.
        let dip = self.swap_dip(index, swapped, now);
        if let Some(factor) = factor {
            // The game's displacement for this frame, undone: the hand sits where a fully
            // equipped one does, and follows the game's own interpolation while it moves.
            event.render.translation[1] += equip * factor * (1.0 - dip);
            if one_handed_map {
                // The arms under a one-handed map drop by 0.6 where the map drops by 1.2, so the
                // map's own lift leaves them too high. They are drawn by `render_arm` right after
                // this hand: tell it how far they come back down, and with which swing, since the
                // arm's own frame turns the move (the swing is the same value the game draws the
                // arm with).
                self.set_arm_drop(ArmDrop {
                    equip,
                    swing: event.render.swing,
                });
            }
        }
        Flow::Continue
    }

    /// The arms under a one-handed held map, drawn by the game just after that hand's pose is
    /// applied.
    ///
    /// The hand's lift is the map's own displacement, but an arm under a one-handed map drops by
    /// half of that, so vanilla's arm lands too high — the arm comes up over
    /// the map instead of staying behind it. The game draws that arm from its own origin and lets
    /// a mod move what it draws, so this draws the player's arm there, moved back down by that
    /// share, and leaves vanilla's out. The map, its update and its item change are untouched: this
    /// only moves the arm under it.
    ///
    /// That move is `logic::map_arm_move` — back by the map's 1.2 lift and by the arm's own 0.6
    /// drop, which happens inside the arm's 10° turn — written in the hand's frame, then turned
    /// into the arm's own frame by `logic::map_arm_offset`, since the draw hook translates after
    /// that turn. `logic::tests::the_map_keeps_its_vanilla_place_under_the_arm` builds both vanilla
    /// poses and holds the map's place over the arm at every `equip`.
    ///
    /// Every read and bake is checked, and vanilla's arm stays whenever one answers nothing: an
    /// arm at the wrong height is the bug being fixed, but no arm at all would be worse.
    fn render_arm(&self, host: &dyn ClientHost, event: &mut RenderArmEvent<'_>) -> Flow {
        let ArmDrop { equip, swing } = *self
            .arm_drop
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !(equip > 0.0) {
            return Flow::Continue;
        }
        let Some((sprite, slim)) = host.local_player_arm_skin() else {
            return Flow::Continue;
        };
        let Some(arm) = self.arm_model(host, slim, event.left) else {
            return Flow::Continue;
        };
        event.draw.translate(logic::map_arm_offset(event.left, swing, equip));
        if event.draw.model_part(&arm, sprite, 0xFFFFFF) {
            // The arm is drawn where vanilla draws it; leave vanilla's own arm out.
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}

impl Mod {
    /// The player's arm part for `slim` or wide, its widths baked once per session.
    fn arm_model(&self, host: &dyn ClientHost, slim: bool, left: bool) -> Option<ModelPart> {
        let slot = usize::from(slim);
        let mut models = self
            .arm_models
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let model = match models[slot].as_ref() {
            Some(model) => model,
            None => {
                let baked = host.bake_layer(ARM_LAYERS[slot])?;
                models[slot].insert(baked)
            }
        };
        let mut arm = model.get_child(ARM_PARTS[usize::from(left)])?.clone();
        // `first_person_arm`'s own pose: no pitch or yaw, and the arm turned outwards on its own
        // side by 0.1 radians.
        arm.x_rot = 0.0;
        arm.y_rot = 0.0;
        arm.z_rot = if left { -ARM_TURN } else { ARM_TURN };
        Some(arm)
    }

    /// Records how far the arms drawn after this hand come back down, and with which swing.
    fn set_arm_drop(&self, drop: ArmDrop) {
        *self
            .arm_drop
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = drop;
    }

    /// Starts the item-change dip for `hand` on a stack change, and answers the share of the
    /// lift the hand gives up on this frame.
    ///
    /// The game's own change is the dip: it is not a delay, nothing is frozen, and the curve is
    /// the renderer's. Only a real stack change starts it, so the first and the last frame of
    /// the rowing are untouched.
    fn swap_dip(&self, index: usize, swapped: bool, now: u64) -> f32 {
        let mut swaps = self
            .swaps
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if swapped {
            swaps[index] = Some(now);
        }
        match swaps[index].map(|at| logic::swap_dip(now.saturating_sub(at))) {
            Some(dip) if dip > 0.0 => dip,
            Some(_) => {
                swaps[index] = None;
                0.0
            }
            None => 0.0,
        }
    }

    /// The whole decision: the ride, the config, the held item and the share of the equip
    /// displacement to undo, whether that item is a map held one-handed, plus the diagnostic
    /// line. Only `render_hand`'s slow path, at most once every `DECISION_MILLIS`.
    fn decide(
        &self,
        host: &dyn ClientHost,
        equip: f32,
        stack: Option<&ItemStack>,
        hand: Hand,
    ) -> (Option<f32>, bool) {
        let ride = ride(host);
        let mut one_handed_map = false;
        let factor = 'lift: {
            if !(equip > 0.0) {
                // Fully equipped: the game is not dropping this hand, so
                // nothing is being held up any more.
                self.lifting.store(false, Ordering::Relaxed);
                break 'lift None;
            }
            if ride.is_boat() {
                self.lifting.store(true, Ordering::Relaxed);
            } else if !self.lifting.load(Ordering::Relaxed) {
                break 'lift None;
            }
            let config = self.config();
            // The original's `Services.CONFIG_HELPER.showHands()`.
            if !self.show_hands(host, &config) {
                break 'lift None;
            }
            // `BuiltInRegistries.ITEM.getKey` of the stack the hand shows: the
            // original reads the held stack, and the game shows that one once
            // the hand is down.
            let item = match stack {
                Some(stack) => stack.item().id(host),
                None => logic::EMPTY_ITEM.to_owned(),
            };
            // Every case goes through the same decision: `whitelist_only` off
            // lifts whatever the hand holds, an empty hand included; on, the
            // list is the original's filter.
            let factor = logic::lift_factor(
                config.whitelist_only,
                &config.whitelisted_items,
                &item,
            );
            // `first_person::MapHold::of`: a map in the **main hand with an empty off hand** is
            // held with both hands; every other map — the off hand's, or the main hand's with
            // something in the off hand — with one. The two poses differ exactly here: a
            // two-handed map's arms sit under `two_handed_map_base`, which carries the map's own
            // 1.2, so they need nothing; a one-handed map's arms drop 0.6 and come back down by
            // their own share. Reading this the other way round pushed a two-handed map's arms
            // below the map, and the map floated over the hand (the 2026-12-15 report).
            let off_hand_empty = host.local_held_stack(Hand::Off).is_none();
            one_handed_map =
                item == logic::MAP_ITEM && !(hand == Hand::Main && off_hand_empty);
            break 'lift factor;
        };
        self.diagnose(host, equip, &ride, factor.map(|share| share * equip));
        (factor, one_handed_map)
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
    fn a_boat_or_a_raft_is_the_only_ride_that_lifts_the_hand() {
        let boat = Ride::Vehicle {
            id: Some("minecraft:oak_boat".to_owned()),
        };
        let raft = Ride::Vehicle {
            id: Some("minecraft:bamboo_chest_raft".to_owned()),
        };
        let cart = Ride::Vehicle {
            id: Some("minecraft:minecart".to_owned()),
        };
        let unknown = Ride::Vehicle { id: None };
        let on_foot = Ride::OnFoot;
        let no_player = Ride::NoPlayer;
        assert!(boat.is_boat());
        assert!(raft.is_boat());
        assert!(unknown.is_boat(), "an unreadable ride keeps the hand up");
        for other in [&cart, &on_foot, &no_player] {
            assert!(!other.is_boat(), "{}", other.describe());
        }
        // A ride change is a change of code, so the diagnostic writes a line.
        let codes = [
            no_player.code(),
            on_foot.code(),
            boat.code(),
            cart.code(),
        ];
        for (i, a) in codes.iter().enumerate() {
            for b in &codes[i + 1..] {
                assert_ne!(a, b);
            }
        }
        assert_eq!(boat.describe(), "vehicle:minecraft:oak_boat");
        assert_eq!(Ride::OnFoot.describe(), "on_foot");
        assert_eq!(unknown.describe(), "vehicle:unknown");
    }

    #[test]
    fn the_diagnostic_writes_one_line_a_ride_and_an_equip_value() {
        let boat = Ride::Vehicle {
            id: Some("minecraft:oak_boat".to_owned()),
        };
        assert_eq!(state_of(1.0, &boat), 100 | 3 << 32);
        assert_eq!(state_of(1.004, &boat), state_of(1.0, &boat));
        assert_ne!(state_of(1.0, &boat), state_of(0.0, &boat));
        assert_ne!(state_of(1.0, &boat), state_of(1.0, &Ride::OnFoot));
        assert_eq!(state_of(f32::NAN, &boat), state_of(0.0, &boat));
        assert_eq!(state_of(f32::INFINITY, &boat), u64::MAX | 3 << 32);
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
