# Parity ledger

One row per behaviour of `boatiview-fabric-0.0.9-26.2.jar`, with what the port
does and how the original does it. Read from the decompiled jar
(`me.soapsuds.boatiview.*`, `boatiview.common.mixins.json`,
`assets/boatiview/lang/*`) and from the Horizon sources of the build it targets.

Status: **ported** (same behaviour, same numbers), **approximated** (same
intent, a difference named in the row), **blocked**, **out of scope**.

| # | Behaviour of the original | Where it lives in the original | Status | How the port does it |
|---|---|---|---|---|
| 1 | The item held in hand is shown while the player rows a boat, instead of the hand dropping out of view | `FirstPersonRendererMixin` injects into `ItemInHandRenderer.tick()` right before `LocalPlayer.isHandsBusy()`, `ClientHandler.modifyHandRender` | ported | `render_hand` runs once per hand before it is drawn; the port lifts the hand's pose by the game's own equip displacement, which is what "fully equipped" means in the renderer (`logic::lift`) |
| 2 | The hand is raised to the fully-equipped place, not merely shown | `mainHandHeight = offHandHeight = BConstants.EXTRA_HAND_HEIGHT` (1.4), which the game's next tick clamps to 1.0 | ported | the game drops a hand by `equip` (its inverse equip height); the pose is lifted by the same amount, so the item sits where a fully-equipped item sits: `equip * 0.6` (`item_pose`, `player_arm_pose`) |
| 3 | The condition is `isHandsBusy()`: paddling a boat the player controls, a movement key held | `ClientHandler` line 1, vanilla `LocalPlayer.isHandsBusy` | approximated | riding a boat or raft (the local player, then the camera entity, each asked for its vehicle, then `entity_kind`; an unreadable kind counts as a boat), and the game's own dropped hand (`equip > 0`) as the "is rowing" part. 0.1.2 also read W/A/S/D through `ClientHost::mapping`, which could answer nothing and stop the lift; 0.1.3 does not read a key, as Horizon's own `hands_busy` reads the keys itself. Horizon has no client read for *which* passenger steers, so a second player aboard a boat the first one steers also counts here, and a hand dropped by another cause while in a boat (an item's use) is lifted for those ticks too |
| 4 | Only the configured items are kept | `whitelisted_items`, `ClientHandler`'s loop | ported, behind `whitelist_only` | `logic::whitelisted`, same order and the same three cases, applied in `logic::lift` only when `whitelist_only = true`; off by default, so every hand is shown (row 27) |
| 5 | `*` keeps every item, and stops the search | `entry.equals("*")` then `break` | ported | `logic::whitelisted` returns on `*` |
| 6 | `modid:*` keeps every item of that namespace | `entry.endsWith("*")` then `substring(0, indexOf(':'))` | ported | namespace compare; the entry then falls through to the identifier parse and fails there, as in the original |
| 7 | Exact entries, namespaced or bare (`carrot` means `minecraft:carrot`) | `Identifier.parse(entry)`, compared with `BuiltInRegistries.ITEM.getKey` | ported | `logic::parse_identifier` accepts what an identifier accepts and defaults the namespace to `minecraft` |
| 8 | Duplicate entries are ignored | `entries.stream().distinct()` | ported | `logic::whitelisted` skips an entry it has already tried; the answer is the same |
| 9 | An entry `modid*` with no `:` | `substring(0, -1)` throws | approximated | it matches nothing instead of crashing the client |
| 10 | An empty hand is `minecraft:air`, so `*`, `minecraft:*` and `minecraft:air` keep it too | `BuiltInRegistries.ITEM.getKey(ItemStack.EMPTY.getItem())` | ported | an absent `render.stack` is `logic::EMPTY_ITEM`, the same value the list is matched against; the bare arm is lifted by the same 0.6, and shown by default (row 27) |
| 11 | Default: `show_hands = true` | `BConfig$BClientConfig` | ported | `logic::DEFAULT_SHOW_HANDS`; the file and the Mods-page toggle both default to true |
| 12 | Default list: `["minecraft:filled_map"]` | `BConfig$BClientConfig` | ported | `logic::DEFAULT_WHITELISTED_ITEMS`; checked into `logic`'s tests |
| 13 | The file is `config/boatiview/client.toml`, with its two keys and their comments | `@Config(name=\"boatiview\")`, `@Config(name=\"client\")`, `@Comment` | ported | `Hooks::register_configs` writes `boatiview/client.toml` with `config::DEFAULT_TEXT` (same keys, order, comments), read by `config_loading`/`config_reloading` |
| 14 | `show_hands` is switchable from a config screen | Cloth Config + Mod Menu integration | approximated | a Mods-page toggle under the original's label and tooltip. The file's own `show_hands` still switches the feature off, so editing the file keeps working; the feature shows when both are on |
| 15 | The item list is editable from a config screen | Cloth Config `List<String>` | approximated | a list is not a Horizon setting kind (toggle, choice, range, colour); it stays in the file, as the original's README documents. The hover explanation exists as the original's lang key, and as the file's comment |
| 16 | The stack shown is the **held** stack, even if the renderer still shows the old one for a tick | `showHandItem(itemstack, …)` writes `itemStackMainHand` | approximated | the port reads the stack the hand displays (`render.stack`). Horizon replaces it with the held one once the hand is down (a few ticks into rowing), so the two agree whenever the hand is down; mid-swap the old stack is what is lifted. An item change while rowing plays the game's own drop and rise at once (0.1.9): the hand gives up `logic::swap_dip` of the lift, the renderer's 0.4-of-the-height dip rising by a 0.4 lerp a tick, so the new item animates as a fully equipped one does, with no delay and no frozen image |
| 17 | A held map (`minecraft:filled_map`) | `renderMapHand` / `renderOneHandedMap` / `renderTwoHandedMap` | ported | a map's pose drops by `equip * 1.2` where an item's drops by `equip * 0.6`, and one pose is lifted per hand: the map is placed exactly. Which of the two map poses the game draws is `MapHold::of`: a map in the **main hand with an empty off hand** is held with both hands, every other map with one. A two-handed map's arms sit under `two_handed_map_base`, which carries the map's own 1.2, so they come back with the map and need nothing. The arms under a **one-handed** map drop by 0.6 only (`map_arm_poses`), and inside the arm's own 10° turn, so the map's own lift leaves them out of place by two moves: back down by the map's 1.2 and by the arm's turned 0.6 — for the right arm at `equip = 1`, `(-0.104, -0.609, 0)`, not `(0, -0.6, 0)`. `render_arm` leaves vanilla's arm out and draws the player's own arm from the arm's origin, moved by `logic::map_arm_move`, and `logic::map_arm_offset` turns that move from the hand's frame into the arm's own (the draw hook translates after the arm's turn, 120° and more). `logic::tests::the_map_keeps_its_vanilla_place_under_the_arm` builds both vanilla poses and checks the relation at every `equip`. When the skin sprite or the arm layer answers nothing, vanilla's arm is left as it is |
| 18 | A bare main hand (no item) shows its arm | `renderPlayerArm` | ported | the empty main hand's arm is lifted by `equip * 0.6`, exactly its own displacement |
| 19 | `showAsInteractable`, other hands, invisible players, the mouth/off-hand geometry | vanilla paths untouched by the mixin | ported | the port changes one translation and nothing else; every other path is the game's own |
| 20 | Nothing is changed on the server, and the item cannot be used while rowing | the original's README and code | ported | the mod has no server hook and one client hook; `hands_busy` still blocks use in the game |
| 21 | Languages: `en_us`, `es_es`, `es_mx`, `fr_fr`, `it_it`, `pt_br`, `uk_ua`, `zh_cn` | `assets/boatiview/lang/` | ported | the eight files are shipped under `assets/boatiview/lang/`, labels and names verbatim |
| 22 | Hover explanations for the two options | `boatiview.configuration.*.tooltip` | ported | `en_us` and `uk_ua` are the original's own text; the six languages the original left in English carry a translation of the same explanation |
| 23 | Cloth Config's own keys (`text.autoconfig.*`) | `assets/boatiview/lang/` | out of scope | kept in the files, unused: Horizon's Mods page reads the `boatiview.configuration.*` keys |
| 24 | The Mod Menu entry point and its config screen factory | `ConfigModMenuIntegration`, `fabric.mod.json` | out of scope | no Mod Menu on Horizon; the Mods page is the game's own |
| 25 | The bundled Cloth Config jar, the access widener, the `boatiview.*.json` mixin configs | the jar | out of scope | Java-only loader machinery; nothing to port |
| 26 | The mod's icon and description | `icon.png`, `fabric.mod.json` | ported | the original's icon as `icon.png` at the root of the package (Horizon has no icon key: the file is found by name, 512 × 512, 168 154 bytes, under its 512 × 512 / 256 KiB limit); its name, version and description in `horizon-mod.toml` |
| 27 | Nothing: the original keeps only the listed items, so a player holding anything else sees nothing | this port | this port's own option | `whitelist_only` (`logic::DEFAULT_WHITELIST_ONLY`, `false`): off, `logic::lift` lifts every hand — the item, an item of a mod, an empty hand — and on, the list filters exactly as row 4. The test sits in the decision, never in the drawing path, so all four cases leave through the same function |
| 28 | Nothing: no way to tell which condition of the lift held | this port | this port's own diagnostic | `render_hand` writes `horizon-mod-data/boatiview/render_hand.txt`: the `equip` value, the ride (`no_local_player`, `on_foot`, `vehicle:<id>`) and the lift, at most one line a second and only when that state changes or 10 s pass. The file holds the last 24 lines and is rewritten, so it cannot grow |

## What was not verified

Nothing here was run in the game: this port was built and checked outside a
Horizon installation. `cargo test` covers rows 4–12, 27 and the ride test of
row 3 (the list's matching, the defaults, the lift numbers, the config file,
`whitelist_only`), and `cargo horizon-mod check` covers the package. Rows 1–3,
16–18 and 28 need a boat, an item and an eye.

0.1.2's lift did not happen in game (reported on 2026-12-09): with the mod
loaded and `show_hands = true`, the item still dropped out of view while
rowing. Its guard read a movement key, the camera entity and the vehicle in
one chain and returned silently when one answered nothing, so any of the three
could stop it. 0.1.3 drops the key read, reads the local player first, and
leaves the same file above so the running game says which condition holds.

0.1.4 is a rebuild of 0.1.3 against Horizon build `11cd443` (Nightly
2026-12-06), whose backend interfaces changed. The code and the behaviour are
the same: the lift is not fixed, and rows 1–3 still need a boat, an item and an
eye.

0.1.9 answers the 2026-12-13 report on Horizon Nightly `7ec3f5b`: the animation
of an item change while rowing plays at once, the start of the rowing is right,
and nothing crashes, but a held map showed with its hand offset. That offset is
row 17's: the map was placed exactly by a lift of the map's own 1.2, and the
arms under a one-handed map, which drop by 0.6, came up 0.6 over the map. The
first try moved the arm down its own frame's Y and the 2026-12-15 report shows
why that is not enough: the arm's pose turns that frame by 120° and more, so the
move leaned aside and the hand stayed off the map, low and left of it. The arm
now moves down the hand's frame (`logic::map_arm_offset`), the frame the map is
drawn in. Rows 1–3, 17, 18 and 28 still need a boat, an item and an eye.

1.0.0 is the first stable release. It is 0.2.0 with no behaviour change, verified in game on Horizon Nightly `7ec3f5b`: the hand while rowing, the item change and the held map with its arms work in game.

0.2.0 answers the 2026-12-15 report on the same build: the map still floated,
and two faults were behind it. The port read `MapHold::of` the other way round:
a map in the main hand with an empty off hand is held with **both** hands, and
its arms already carry the map's 1.2, so the port's 0.6 moved those arms below
the map. And where one hand does hold the map, the move was wrong: the arm's own
0.6 drop happens inside its 10° turn, so it is 0.609 down and 0.104 aside, not
0.6 down. The test now follows `MapHold::of`, the move is `logic::map_arm_move`,
and `logic::tests::the_map_keeps_its_vanilla_place_under_the_arm` builds both
vanilla poses to hold the map's place over the arm at every `equip`. Row 17
still needs a boat, an eye and both holds.
