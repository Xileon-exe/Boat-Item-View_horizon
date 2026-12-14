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

/// One tick of the game's 20, in milliseconds.
pub const TICK_MILLIS: u64 = 50;

/// How long the item-change dip lasts: the game's `HandHeights::tick` lowers a
/// changed hand by 0.4 a tick for three ticks, then raises it by 0.4 a tick.
pub const SWAP_TICKS: u64 = 6;

/// The height the game's `HandHeights::tick` gives a hand that just changed its
/// item, `step` ticks in: `1.0` is fully equipped, `0.0` fully dropped.
fn swap_height(step: u64) -> f32 {
    match step {
        0 => 1.0,
        1 => 0.6,
        2 => 0.2,
        3 => 0.0,
        4 => 0.4,
        5 => 0.8,
        _ => 1.0,
    }
}

/// The dip a hand takes when its item changes, in blocks, `elapsed`
/// milliseconds after the change: the game's own drop and rise, as
/// `equip_displacement` turns it into a displacement (`(1 - height) * 0.6`).
///
/// The busy hand never gets this dip — `HandHeights::tick` ignores the item
/// change while the hands are busy — so the port replays it on the lifted
/// hand, and an item change in a boat animates as it does on foot. It starts
/// and ends at `0`, so it adds nothing once it is over, and a hand that never
/// changed its item never dips.
///
/// The height is interpolated between the two tick heights the elapsed time
/// falls between, as `HandHeights::interpolated` interpolates the game's own:
/// a stepped height would move the hand in 0.24-block jumps every 50 ms while
/// the game's own dip moves smoothly, and that is the small jerk an item
/// change showed in a boat.
pub fn swap_dip(elapsed: u64) -> f32 {
    let ticks = elapsed as f32 / TICK_MILLIS as f32;
    if ticks >= SWAP_TICKS as f32 {
        return 0.0;
    }
    let step = ticks.floor() as u64;
    let frame = ticks - step as f32;
    let from = swap_height(step);
    let to = swap_height(step + 1);
    (1.0 - (from + (to - from) * frame)) * ITEM_EQUIP_LIFT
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

    /// The dip of an item change replays the game's own: no dip at the moment
    /// of the change or after six ticks, the deepest at three ticks, and the
    /// same values `HandHeights::tick` gives.
    #[test]
    fn an_item_change_dips_the_hand_as_on_foot() {
        assert_eq!(swap_dip(0), 0.0);
        let depths: Vec<f32> = (0..SWAP_TICKS)
            .map(|step| swap_dip(step * TICK_MILLIS))
            .collect();
        for (step, depth) in depths.iter().enumerate() {
            let expected = (1.0 - [1.0, 0.6, 0.2, 0.0, 0.4, 0.8][step]) * ITEM_EQUIP_LIFT;
            assert!((depth - expected).abs() < 1e-6, "step {step}: {depth}");
        }
        assert_eq!(depths[0], 0.0);
        assert_eq!(depths[3], ITEM_EQUIP_LIFT, "fully down three ticks in");
        assert_eq!(swap_dip(SWAP_TICKS * TICK_MILLIS), 0.0);
        assert_eq!(swap_dip(10_000), 0.0);
        // Inside a tick the dip moves linearly between the two tick heights, so every frame
        // gets its own value instead of the same one for 50 ms.
        let half = swap_dip(TICK_MILLIS / 2);
        assert!((half - (depths[0] + depths[1]) * 0.5).abs() < 1e-6, "{half}");
        let mut last = swap_dip(0);
        for ms in (0..SWAP_TICKS * TICK_MILLIS).step_by(5) {
            let dip = swap_dip(ms);
            assert!((dip - last).abs() <= ITEM_EQUIP_LIFT * 0.4 * 5.0 / TICK_MILLIS as f32 + 1e-6);
            last = dip;
        }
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
