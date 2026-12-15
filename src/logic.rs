//! The original's decisions, one for one from
//! `me.soapsuds.boatiview.client.ClientHandler` (`modifyHandRender`,
//! `showHandItem`) and `fabric.config.BConfig`.
//!
//! The original works on the game's first-person renderer: while
//! `LocalPlayer.isHandsBusy()` is true — the player paddles a boat it controls
//! — it puts the held stack back into the renderer's hand and raises that
//! hand's equip height to `EXTRA_HAND_HEIGHT`, which the renderer clamps to
//! 1.0 (fully equipped) on its next tick. The hand therefore keeps its normal
//! place and draws its item instead of dropping out of view.
//!
//! Horizon computes the same equip height itself and drops the hand by
//! `equip` blocks; a mod cannot set that height, but `render_hand` carries the
//! dropped hand's pose. Lifting the pose back by the same amount puts the hand
//! exactly where the game draws a fully-equipped one, which is what the
//! original achieves by clamping the height to 1.0.

/// `BConstants.EXTRA_HAND_HEIGHT`: the equip height the original sets, 1.4,
/// which the game clamps to 1.0 in its own tick.
pub const EXTRA_HAND_HEIGHT: f32 = 1.4;

/// `BConfig.BClientConfig.whitelisted_items`' default.
pub const DEFAULT_WHITELISTED_ITEMS: [&str; 1] = ["minecraft:filled_map"];

/// `BConfig.BClientConfig.show_hands`' default.
pub const DEFAULT_SHOW_HANDS: bool = true;

/// `whitelist_only`'s default: off, so every hand is shown while rowing — the
/// held item, an item of another mod, or the bare arm of an empty hand.
///
/// This is the port's own switch, not one of the original's options: the
/// original keeps only the items of `whitelisted_items`, which by default is
/// `minecraft:filled_map` alone. Switching this on restores that behaviour
/// exactly; leaving it off is what "the item in your hand stays visible"
/// means for every item.
pub const DEFAULT_WHITELIST_ONLY: bool = false;

/// The item an empty hand shows, as `BuiltInRegistries.ITEM.getKey` names it
/// (`Items.AIR`), so a list entry of `minecraft:air` (or `*`, or
/// `minecraft:*`) matches an empty hand exactly as in the original.
pub const EMPTY_ITEM: &str = "minecraft:air";

/// The vanilla item whose first-person geometry is a map.
pub const MAP_ITEM: &str = "minecraft:filled_map";

/// How far one block of `equip` drops a hand's item or bare arm:
/// `first_person::item_pose` translates by `-0.52 - equip * 0.6` and
/// `player_arm_pose` by `... - 0.6 + equip * -0.6`.
pub const ITEM_EQUIP_LIFT: f32 = 0.6;

/// How far one block of `equip` drops a held map: `one_handed_map_pose` and
/// `two_handed_map_base` translate by `equip * -1.2`.
pub const MAP_EQUIP_LIFT: f32 = 1.2;

/// The dip of the game's own item change, as a share of the hand's equip
/// displacement. A fully equipped hand whose stack changes drops to 0.6 of its
/// height on that tick, then rises by a 0.4 lerp a tick, so the share it is
/// missing is `0.4 * 0.6^ticks`.
pub const SWAP_DIP: f32 = 0.4;

/// One tick of the game's hand-height interpolation, in milliseconds.
pub const SWAP_TICK_MILLIS: f32 = 50.0;

/// A dip under this share cannot be seen: the item change is over.
pub const SWAP_DIP_MIN: f32 = 0.01;

/// The move that puts the arm under a **one-handed** held map back where
/// vanilla holds that map, in the hand's own frame (the frame the map and the
/// hand are drawn in).
///
/// Two things move the arm away from the map, and both are exact:
///
/// * the hand's lift, `MAP_EQUIP_LIFT * equip` up, which the map needs and the
///   arm has to give back;
/// * the arm's own drop, `ITEM_EQUIP_LIFT * equip`, which happens **inside**
///   the 10° the map arm is turned outwards (`map_arm_poses`), so it is neither
///   the map's length nor straight down: `0.6 * equip` down the hand's frame
///   would leave `0.6 * equip * sin(10°)` of it sideways, `0.104 * equip`.
///
/// So the move is the negative of both, and `equip = 1` gives
/// `(-0.104, -0.609, 0)` for the right arm — not `(0, -0.6, 0)`. A two-handed
/// map needs none of this: its arms sit under `two_handed_map_base`, which
/// carries the map's own 1.2. The item-change dip moves the hand and both of
/// its parts together, so it does not enter here.
pub fn map_arm_move(equip: f32, left: bool) -> [f32; 3] {
    let side = if left { -1.0 } else { 1.0 };
    let (turn_sin, turn_cos) = (side * (10.0f32).to_radians()).sin_cos();
    let dropped = ITEM_EQUIP_LIFT * equip;
    // `Rz(side * 10°) * (0, -dropped, 0)`: the arm's own drop, turned with it.
    let drop_x = turn_sin * dropped;
    let drop_y = -turn_cos * dropped;
    [-drop_x, -(MAP_EQUIP_LIFT * equip + drop_y), 0.0]
}

/// A turn of the arm's own draw frame, as three rows.
#[derive(Clone, Copy, Debug)]
pub struct Rot([[f32; 3]; 3]);

impl Rot {
    /// No turn at all.
    pub const IDENTITY: Self = Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    /// `Mat4::from_rotation_x`: a turn about +X, in radians.
    pub fn x(rad: f32) -> Self {
        let (s, c) = rad.sin_cos();
        Self([[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]])
    }

    /// `Mat4::from_rotation_y`: a turn about +Y, in radians.
    pub fn y(rad: f32) -> Self {
        let (s, c) = rad.sin_cos();
        Self([[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]])
    }

    /// `Mat4::from_rotation_z`: a turn about +Z, in radians.
    pub fn z(rad: f32) -> Self {
        let (s, c) = rad.sin_cos();
        Self([[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]])
    }

    /// This turn, then `next`: the matrix product `self * next`, as
    /// `first_person` chains its `Mat4`s.
    pub fn then(self, next: Self) -> Self {
        let mut out = [[0.0; 3]; 3];
        for (row, out_row) in out.iter_mut().enumerate() {
            for (column, out_cell) in out_row.iter_mut().enumerate() {
                *out_cell = (0..3).map(|k| self.0[row][k] * next.0[k][column]).sum();
            }
        }
        Self(out)
    }

    /// `self * v`.
    pub fn apply(self, v: [f32; 3]) -> [f32; 3] {
        let mut out = [0.0; 3];
        for (row, cell) in out.iter_mut().enumerate() {
            *cell = (0..3).map(|k| self.0[row][k] * v[k]).sum();
        }
        out
    }

    /// `self` turned the other way, for a turn (`self`'s columns are an
    /// orthonormal basis, so its transpose undoes it).
    pub fn apply_inverse(self, v: [f32; 3]) -> [f32; 3] {
        let mut out = [0.0; 3];
        for (row, cell) in out.iter_mut().enumerate() {
            *cell = (0..3).map(|k| self.0[k][row] * v[k]).sum();
        }
        out
    }
}

/// The turn the arm's own frame carries when it holds a one-handed map, with
/// the hand's pose taken out: `first_person::map_arm_poses` turns the arm by
/// `Rz(side * 10°)` before `player_arm_pose`, which turns it by
/// `Ry(side * 45°)`, `Ry(side * swing * 70°)`, `Rz(side * twist * -20°)`,
/// `Rz(side * 120°)`, `Rx(200°)` and `Ry(side * -135°)`, the two middle ones
/// from the swing: `swing = sin(sqrt(attack) * pi)`, `twist = sin(attack^2 *
/// pi)`. `left` is the arm's side, the game's own `left`.
pub fn map_arm_rotation(left: bool, attack: f32) -> Rot {
    use std::f32::consts::PI;
    let side = if left { -1.0 } else { 1.0 };
    let root = attack.max(0.0).sqrt();
    let swing = (root * PI).sin();
    let twist = (attack * attack * PI).sin();
    Rot::z(side * (10.0f32).to_radians())
        .then(Rot::y(side * (45.0f32).to_radians()))
        .then(Rot::y(side * swing * 70.0f32.to_radians()))
        .then(Rot::z(side * twist * -20.0f32.to_radians()))
        .then(Rot::z(side * (120.0f32).to_radians()))
        .then(Rot::x((200.0f32).to_radians()))
        .then(Rot::y(side * -135.0f32.to_radians()))
}

/// [`map_arm_move`], turned into the arm's own frame — the frame the draw
/// hook's `translate` works in.
///
/// The hook's pose stack starts at the arm's own pose, which turns the arm by
/// 120° and more, so a move written in the hand's frame would run along the
/// arm's tilted axis. This hands back the vector the arm's own turn sends to
/// `map_arm_move`, so `translate` moves the arm exactly where the map is drawn.
pub fn map_arm_offset(left: bool, attack: f32, equip: f32) -> [f32; 3] {
    map_arm_rotation(left, attack).apply_inverse(map_arm_move(equip, left))
}

/// The share of the lift a hand gives up `millis` after its stack changed: the
/// game's own dip and rise, played while the hand is held up in a boat.
///
/// The curve is the game's: `ItemInHandRenderer` starts the hand at 0.6 of its
/// height on the change and raises it by 0.4 a tick. Here the same numbers run
/// on the frame clock instead of the tick clock, so the dip stays smooth at any
/// frame rate and ends on its own inside eight ticks.
pub fn swap_dip(millis: u64) -> f32 {
    let dip = SWAP_DIP * 0.6_f32.powf(millis as f32 / SWAP_TICK_MILLIS);
    if dip < SWAP_DIP_MIN { 0.0 } else { dip }
}

/// The vanilla poses this port leans on, for the tests only: `Pose` is a turn and a place composed
/// the way `first_person` composes its `Mat4`s, so a test can put the map and the arm where the
/// game puts them, with no game.
#[cfg(test)]
pub mod reference {
    use super::*;

    /// A turn and a place, as a `Mat4`'s top three rows read.
    #[derive(Clone, Copy, Debug)]
    pub struct Pose {
        pub rot: Rot,
        pub at: [f32; 3],
    }

    impl Pose {
        /// A move alone.
        pub fn moved(by: [f32; 3]) -> Self {
            Self {
                rot: Rot::IDENTITY,
                at: by,
            }
        }

        /// A turn alone.
        pub fn turned(rot: Rot) -> Self {
            Self {
                rot,
                at: [0.0; 3],
            }
        }

        /// This pose, then `next`: the matrix product `self * next`.
        pub fn then(self, next: Self) -> Self {
            let rotated = self.rot.apply(next.at);
            Self {
                rot: self.rot.then(next.rot),
                at: [
                    self.at[0] + rotated[0],
                    self.at[1] + rotated[1],
                    self.at[2] + rotated[2],
                ],
            }
        }

        /// Where the pose's own origin lands.
        pub fn origin(self) -> [f32; 3] {
            self.at
        }
    }

    /// `first_person::player_arm_pose`: the bare arm.
    pub fn player_arm_pose(left: bool, equip: f32, attack: f32) -> Pose {
        use std::f32::consts::{PI, TAU};
        let f = if left { -1.0 } else { 1.0 };
        let deg = |d: f32| d.to_radians();
        let root = attack.sqrt();
        let x = -0.3 * (root * PI).sin();
        let y = 0.4 * (root * TAU).sin();
        let z = -0.4 * (attack * PI).sin();
        let z_rot = (attack * attack * PI).sin();
        let y_rot = (root * PI).sin();
        Pose::moved([
            f * (x + 0.640_000_05),
            y - 0.6 + equip * -0.6,
            z + -0.719_999_97,
        ])
        .then(Pose::turned(Rot::y(deg(f * 45.0))))
        .then(Pose::turned(Rot::y(deg(f * y_rot * 70.0))))
        .then(Pose::turned(Rot::z(deg(f * z_rot * -20.0))))
        .then(Pose::moved([-f, 3.6, 3.5]))
        .then(Pose::turned(Rot::z(deg(f * 120.0))))
        .then(Pose::turned(Rot::x(deg(200.0))))
        .then(Pose::turned(Rot::y(deg(f * -135.0))))
        .then(Pose::moved([f * 5.6, 0.0, 0.0]))
    }

    /// `first_person::map_arm_poses(MapHold::OneHanded)`: the arm under a one-handed map.
    pub fn one_handed_arm_pose(left: bool, equip: f32, attack: f32) -> Pose {
        let f = if left { -1.0 } else { 1.0 };
        Pose::moved([f * 0.125, -0.125, 0.0])
            .then(Pose::turned(Rot::z((f * 10.0f32).to_radians())))
            .then(player_arm_pose(left, equip, attack))
    }

    /// `first_person::one_handed_map_pose`: the map in that arm.
    pub fn one_handed_map_pose(left: bool, equip: f32, attack: f32) -> Pose {
        use std::f32::consts::{PI, TAU};
        let invert = if left { -1.0 } else { 1.0 };
        let root = attack.sqrt();
        let x_swing = (root * PI).sin();
        Pose::moved([invert * 0.125, -0.125, 0.0])
            .then(Pose::moved([
                invert * 0.51,
                -0.08 + equip * -1.2,
                -0.75,
            ]))
            .then(Pose::moved([
                invert * -0.5 * x_swing,
                0.4 * (root * TAU).sin() - 0.3 * x_swing,
                -0.3 * (attack * PI).sin(),
            ]))
            .then(Pose::turned(Rot::x((x_swing * -45.0f32).to_radians())))
            .then(Pose::turned(Rot::y(
                (invert * x_swing * -30.0f32).to_radians(),
            )))
    }

    /// The hand's own lift, as `render_hand` applies it.
    pub fn lift(equip: f32) -> Pose {
        Pose::moved([0.0, MAP_EQUIP_LIFT * equip, 0.0])
    }
}

/// `ClientHandler.modifyHandRender`'s list test: whether `item` is one the
/// settings keep in hand.
///
/// The entries are tried in order, duplicates removed first, exactly as the
/// original streams `entries.stream().distinct()`:
///
/// * `*` matches every item, and the original `break`s out of its loop there;
/// * an entry ending in `*` that has a `:` matches every item of that
///   namespace (`modid:*`);
/// * every other entry is parsed as an identifier and matches that item
///   exactly, a bare path meaning `minecraft:`.
///
/// An entry `modid*` with no `:` makes the original throw
/// (`substring(0, -1)`); here it matches nothing, since a crash is not a
/// behaviour worth reproducing.
pub fn whitelisted<S: AsRef<str>>(entries: &[S], item: &str) -> bool {
    let mut seen: Vec<&str> = Vec::with_capacity(entries.len());
    for entry in entries {
        let entry = entry.as_ref();
        if seen.contains(&entry) {
            continue;
        }
        seen.push(entry);
        if entry == "*" {
            return true;
        }
        if let Some(prefix) = entry.strip_suffix('*') {
            if let Some((namespace, _)) = prefix.split_once(':') {
                if namespace_of(item) == namespace {
                    return true;
                }
            }
        }
        if parse_identifier(entry).is_some_and(|id| id == item) {
            return true;
        }
    }
    false
}

/// How far a hand is lifted, as a share of the renderer's own equip
/// displacement (`HandRender::equip`), or `None` when the hand stays dropped.
///
/// `item` is the stack the hand shows (`EMPTY_ITEM` for an empty hand).
///
/// The share, not the lift itself, is the answer: `equip` is interpolated by
/// the game for every frame (`HandHeights::interpolated`), so multiplying the
/// share by the frame's own `equip` follows the hand while the game raises or
/// lowers it, with no step of its own. Reading `equip` a few times a second
/// instead — the earlier shape of this port — held a stale lift for up to
/// 100 ms and made the hand jump at the start and the end of the rowing.
///
/// `whitelist_only` is the port's own switch on top of the original's
/// `whitelisted_items`. Off — the default — the list is not a filter at all:
/// every hand is lifted, the item, an item of another mod, or the bare arm of
/// an empty hand. On, the list decides exactly as the original's
/// `ClientHandler.modifyHandRender` does, so only its entries are lifted.
///
/// The list is tested here, in the decision, and never in the drawing path:
/// every case — a listed item, an unlisted one, an item from a mod, an empty
/// hand — leaves through this one function.
pub fn lift_factor<S: AsRef<str>>(
    whitelist_only: bool,
    entries: &[S],
    item: &str,
) -> Option<f32> {
    if whitelist_only && (entries.is_empty() || !whitelisted(entries, item)) {
        return None;
    }
    Some(if item == MAP_ITEM {
        MAP_EQUIP_LIFT
    } else {
        ITEM_EQUIP_LIFT
    })
}

/// The namespace of an identifier, `minecraft` for a bare path.
pub fn namespace_of(item: &str) -> &str {
    item.split_once(':').map_or("minecraft", |(namespace, _)| namespace)
}

/// `Identifier.parse` for the entries the original accepts: `None` where it
/// would answer null (a `*`, an upper-case letter, an empty part, a second
/// `:`), the canonical `namespace:path` otherwise.
pub fn parse_identifier(entry: &str) -> Option<String> {
    let (namespace, path) = match entry.split_once(':') {
        Some((namespace, path)) => (namespace, path),
        None => ("minecraft", entry),
    };
    let namespace_ok = !namespace.is_empty()
        && namespace
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-.".contains(&b));
    let path_ok = !path.is_empty()
        && path
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-./".contains(&b));
    (namespace_ok && path_ok).then(|| format!("{namespace}:{path}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The original's default list keeps a filled map and drops everything
    /// else, an empty hand included.
    /// The item-change dip starts at the game's own 0.6 height, falls a 0.6
    /// share a tick and ends inside eight ticks.
    #[test]
    fn the_item_change_dips_the_hand_like_the_game() {
        assert!((swap_dip(0) - 0.4).abs() < 1e-6);
        assert!((swap_dip(50) - 0.24).abs() < 1e-6);
        assert!((swap_dip(100) - 0.144).abs() < 1e-5);
        assert!((swap_dip(150) - 0.0864).abs() < 1e-5);
        let mut last = swap_dip(0);
        for step in 1..=7 {
            let dip = swap_dip(step * 50);
            assert!(dip < last, "the dip rises at tick {step}");
            last = dip;
        }
        assert!(swap_dip(350) < 0.02, "seven ticks is nearly the end");
        assert_eq!(swap_dip(400), 0.0, "eight ticks is the end of the change");
        assert_eq!(swap_dip(10_000), 0.0);
    }

    /// The arm's own move gives back the map's 1.2 lift and the arm's 0.6 drop
    /// **as the arm's 10° turn leaves it**: 0.104 sideways and 0.609 down, not
    /// 0.6 straight down.
    #[test]
    fn the_map_arm_move_gives_back_the_lift_and_the_turned_drop() {
        let sin = (10.0f32).to_radians().sin();
        let cos = (10.0f32).to_radians().cos();
        let right = map_arm_move(1.0, false);
        assert!((right[0] + 0.6 * sin).abs() < 1e-6, "{right:?}");
        assert!((right[1] + (1.2 - 0.6 * cos)).abs() < 1e-6, "{right:?}");
        assert!(right[2].abs() < 1e-6);
        assert!(right[0].abs() > 0.1, "the move leans aside: {right:?}");
        assert!((right[1] + 0.609).abs() < 0.001, "{right:?}");
        // The left arm leans the other way, and half the equip is half the move.
        let left = map_arm_move(1.0, true);
        assert!((left[0] - 0.6 * sin).abs() < 1e-6, "{left:?}");
        assert!((left[1] - right[1]).abs() < 1e-6);
        for k in 0..3 {
            assert!((map_arm_move(0.5, false)[k] - right[k] / 2.0).abs() < 1e-6);
        }
        // Fully equipped: nothing was lifted, nothing moves.
        assert_eq!(map_arm_move(0.0, false), [0.0, 0.0, 0.0]);
    }

    /// The move is written in the hand's frame; the draw hook translates in the
    /// arm's own, so the arm's turn is undone first and must come back exactly.
    #[test]
    fn the_map_arm_offset_turns_the_move_into_the_arms_own_frame() {
        for left in [false, true] {
            for attack in [0.0, 0.25, 0.5, 1.0] {
                for equip in [0.0, 0.25, 0.5, 1.0] {
                    let offset = map_arm_offset(left, attack, equip);
                    let moved = map_arm_rotation(left, attack).apply(offset);
                    let wanted = map_arm_move(equip, left);
                    for k in 0..3 {
                        assert!(
                            (moved[k] - wanted[k]).abs() < 1e-4,
                            "{left} {attack} {equip}: {moved:?} vs {wanted:?}"
                        );
                    }
                }
            }
        }
        // The turn is a real one: the frame's own Y is not the hand's.
        let own = map_arm_rotation(false, 0.0).apply([0.0, -0.6, 0.0]);
        assert!(own[0].abs() > 0.1, "the arm's own down leans aside: {own:?}");
        // Nothing to move, nothing moved, and a turn undoes its own inverse.
        assert_eq!(map_arm_offset(false, 0.0, 0.0), [0.0, 0.0, 0.0]);
        for v in [[1.0, 0.0, 0.0], [0.3, -0.7, 1.2]] {
            let there = map_arm_rotation(true, 0.5).apply_inverse(v);
            let back = map_arm_rotation(true, 0.5).apply(there);
            for (a, b) in back.iter().zip(v.iter()) {
                assert!((a - b).abs() < 1e-5, "{v:?} came back as {back:?}");
            }
        }
        assert_eq!(Rot::IDENTITY.apply([1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]);
    }

    /// Where the map's attach point sits from the arm's own origin, under the hand's lift and the
    /// arm's drop. `dropped` off is the port's state before the drop.
    fn map_to_arm(left: bool, attack: f32, equip: f32, dropped: bool) -> [f32; 3] {
        use reference::{lift, one_handed_arm_pose, one_handed_map_pose, Pose};
        let lifted = lift(equip);
        let map = lifted.then(one_handed_map_pose(left, equip, attack)).origin();
        let mut arm = lifted.then(one_handed_arm_pose(left, equip, attack));
        if dropped {
            arm = arm.then(Pose::moved(map_arm_offset(left, attack, equip)));
        }
        let arm = arm.origin();
        [map[0] - arm[0], map[1] - arm[1], map[2] - arm[2]]
    }

    /// The map keeps exactly the vanilla held relation to the arm under it, at every `equip` and
    /// every swing: the drop, in the arm's turned frame, is what stops the two drifting apart.
    #[test]
    fn the_map_keeps_its_vanilla_place_under_the_arm() {
        for left in [false, true] {
            for attack in [0.0, 0.3, 1.0] {
                let held = map_to_arm(left, attack, 0.0, true);
                assert!(held != [0.0; 3]);
                for equip in [0.0, 0.25, 0.5, 1.0] {
                    let got = map_to_arm(left, attack, equip, true);
                    for k in 0..3 {
                        assert!(
                            (got[k] - held[k]).abs() < 1e-4,
                            "{left} {attack} {equip}: {got:?} vs the vanilla {held:?}"
                        );
                    }
                    // Without the move the arm leaves the map by exactly that move.
                    let loose = map_to_arm(left, attack, equip, false);
                    let move_ = map_arm_move(equip, left);
                    for k in 0..3 {
                        assert!(
                            (loose[k] - held[k] - move_[k]).abs() < 1e-4,
                            "{left} {attack} {equip}: the arm left the map at {loose:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_default_list_keeps_only_the_filled_map() {
        let entries = DEFAULT_WHITELISTED_ITEMS;
        assert!(whitelisted(&entries, "minecraft:filled_map"));
        assert!(!whitelisted(&entries, "minecraft:carrot"));
        assert!(!whitelisted(&entries, EMPTY_ITEM));
        assert!(!whitelisted(&entries, "minecraft:oak_boat"));
    }

    /// `*` keeps every hand, empty ones included: the original `break`s there.
    #[test]
    fn the_star_entry_keeps_every_item() {
        let entries = ["minecraft:filled_map", "*"];
        for item in [
            "minecraft:filled_map",
            "minecraft:carrot",
            EMPTY_ITEM,
            "some_mod:thing",
        ] {
            assert!(whitelisted(&entries, item), "{item}");
        }
    }

    /// `modid:*` keeps that namespace only, and falls through to the
    /// identifier parse that fails for it, as in the original.
    #[test]
    fn a_namespace_entry_keeps_that_namespace() {
        let entries = ["minecraft:*"];
        assert!(whitelisted(&entries, "minecraft:filled_map"));
        assert!(whitelisted(&entries, EMPTY_ITEM));
        assert!(!whitelisted(&entries, "some_mod:map"));
    }

    /// An exact entry, namespaced or bare (`minecraft:` implied).
    #[test]
    fn exact_entries_match_that_item() {
        assert!(whitelisted(&["minecraft:carrot"], "minecraft:carrot"));
        assert!(whitelisted(&["carrot"], "minecraft:carrot"));
        assert!(!whitelisted(&["carrot"], "minecraft:potato"));
        assert!(!whitelisted(&["Carrot"], "minecraft:carrot"));
        assert!(!whitelisted(&[""], "minecraft:carrot"));
        // `substring(0, -1)` in the original: no namespace part to compare.
        assert!(!whitelisted(&["modid*"], "modid:thing"));
    }

    /// The original de-duplicates the list before matching; the answer cannot
    /// change, but the same list must not start matching something new.
    #[test]
    fn duplicates_change_nothing() {
        let list = ["minecraft:carrot", "minecraft:carrot", "minecraft:carrot"];
        assert!(whitelisted(&list, "minecraft:carrot"));
        assert!(!whitelisted(&list, "minecraft:potato"));
    }

    /// `showHandItem`: a match names the renderer's own movement as the lift,
    /// so the hand follows `equip` frame by frame instead of stepping.
    #[test]
    fn the_lift_is_the_renderers_own_displacement() {
        let entries = ["minecraft:filled_map"];
        let factor = lift_factor(true, &entries, "minecraft:filled_map");
        assert_eq!(factor, Some(MAP_EQUIP_LIFT));
        // The same share of whatever the game dropped the hand by this frame.
        for equip in [0.1, 0.4, 0.75, 1.0] {
            let lift = factor.unwrap() * equip;
            assert!((lift - equip * MAP_EQUIP_LIFT).abs() < 1e-6, "{equip}");
        }
        assert_eq!(lift_factor(true, &entries, "minecraft:carrot"), None);
        assert_eq!(lift_factor::<&str>(true, &[], "minecraft:filled_map"), None);
    }

    /// Everything but a map uses the item and arm factor.
    #[test]
    fn items_and_bare_arms_use_the_item_factor() {
        let entries = ["*"];
        assert_eq!(
            lift_factor(true, &entries, "minecraft:carrot"),
            Some(ITEM_EQUIP_LIFT)
        );
        assert_eq!(lift_factor(true, &entries, EMPTY_ITEM), Some(ITEM_EQUIP_LIFT));
        assert_eq!(
            lift_factor(true, &entries, "minecraft:filled_map"),
            Some(MAP_EQUIP_LIFT)
        );
    }

    /// `whitelist_only = false` (the default): the list is not a filter, so
    /// the hand shows whatever it holds — a listed item, an unlisted one, an
    /// item of another mod, and the bare arm of an empty hand.
    #[test]
    fn every_hand_is_lifted_while_the_list_is_not_a_filter() {
        assert!(!DEFAULT_WHITELIST_ONLY);
        let entries = DEFAULT_WHITELISTED_ITEMS;
        for item in [
            "minecraft:filled_map",
            "minecraft:carrot",
            "minecraft:oak_boat",
            EMPTY_ITEM,
            "some_mod:thing",
        ] {
            let expected = if item == MAP_ITEM {
                MAP_EQUIP_LIFT
            } else {
                ITEM_EQUIP_LIFT
            };
            assert_eq!(lift_factor(false, &entries, item), Some(expected), "{item}");
        }
        // Even an empty list keeps every hand: nothing is being filtered.
        assert_eq!(
            lift_factor::<&str>(false, &[], "minecraft:carrot"),
            Some(ITEM_EQUIP_LIFT)
        );
    }

    /// `whitelist_only = true`: the original's behaviour, one case for one,
    /// on the default list and on a custom one.
    #[test]
    fn the_list_filters_the_hand_when_it_is_switched_on() {
        let entries = DEFAULT_WHITELISTED_ITEMS;
        assert_eq!(
            lift_factor(true, &entries, "minecraft:filled_map"),
            Some(MAP_EQUIP_LIFT)
        );
        assert_eq!(lift_factor(true, &entries, "minecraft:carrot"), None);
        assert_eq!(lift_factor(true, &entries, EMPTY_ITEM), None);
        assert_eq!(lift_factor(true, &entries, "some_mod:thing"), None);
        let custom = ["minecraft:carrot", "some_mod:*"];
        assert_eq!(
            lift_factor(true, &custom, "minecraft:carrot"),
            Some(ITEM_EQUIP_LIFT)
        );
        assert_eq!(
            lift_factor(true, &custom, "some_mod:thing"),
            Some(ITEM_EQUIP_LIFT)
        );
        assert_eq!(lift_factor(true, &custom, EMPTY_ITEM), None);
        // `*` keeps the empty hand too, as in the original.
        assert_eq!(
            lift_factor(true, &["*"], EMPTY_ITEM),
            Some(ITEM_EQUIP_LIFT)
        );
    }

    /// `EXTRA_HAND_HEIGHT` is the original's 1.4, kept for the record: the
    /// game clamps it to 1.0, so the hand sits fully equipped.
    #[test]
    fn the_original_height_clamps_to_one() {
        let clamped = (EXTRA_HAND_HEIGHT - 0.4).clamp(0.0, 1.0);
        assert_eq!(clamped, 1.0);
        assert_eq!(DEFAULT_SHOW_HANDS, true);
    }
}
