# Boat Item View — Horizon port

**See your held items as you row your boat!**

A Horizon port of [Boat Item View](https://modrinth.com/mod/boat-item-view) by
[50ap5ud5](https://github.com/50ap5ud5): while you paddle a boat, the item in
your hand stays visible instead of dropping out of view, exactly as it does
when you stand still.

Horizon is Minecraft: Java Edition rewritten in Rust. Java mods do not run on
it, so this is not a conversion of the jar: the original's behaviour is
re-implemented in Rust against Horizon's mod API and built to WebAssembly.

## Status

| Part | State |
|---|---|
| Held item shown while rowing a boat | ported |
| Same item, same hand, same place as when standing | ported |
| `show_hands` (on by default) | ported |
| Every hand shown while rowing, whatever it holds, an empty one included | default |
| `whitelist_only` (off by default): only `whitelisted_items` show | this port's own option |
| `whitelisted_items` (default `minecraft:filled_map`) | ported, read when `whitelist_only = true` |
| `*` and `modid:*` wildcards | ported |
| Config file `config/boatiview/client.toml` | ported, same keys and defaults |
| Cloth Config / Mod Menu screens | replaced by the Mods page and the file |
| All 8 languages the original ships | ported |
| Server logic, the item's use | untouched, as in the original |

The exact behaviour, and the few places Horizon cannot draw it identically,
are listed one row at a time in [PARITY.md](PARITY.md).

## Install

1. Put `boatiview.hmod` in the game's `horizon-mods/` folder.
2. Restart the whole game.
3. Hold anything and paddle a boat: the item, or the empty hand, stays in view
   whatever it is. With `whitelist_only = true`, only the items of
   `whitelisted_items` do.

This is a client mod. It changes nothing on a server, and a server without it
works the same.

### If the item still drops out of view

The mod writes `horizon-mod-data/boatiview/render_hand.txt` in the game
folder. It holds the last states `render_hand` saw, one line a second at most
and only when something changes:

```
41s equip=1.00 ride=vehicle:minecraft:oak_boat lift=0.60
```

- `equip` is how far the game dropped the hand: `0.00` when it is in place.
- `ride` is `no_local_player`, `on_foot` or `vehicle:<id>`.
- `lift` is what the mod added back, `none` when nothing was added.

The file holds the last 24 lines and is rewritten, so it cannot grow. A row
`equip=1.00 ride=vehicle:minecraft:oak_boat` with `lift=none` means the mod
saw the boat and the dropped hand but was told to leave the hand alone.

## Settings

`show_hands` is on the mod's page in **Options > Mods** (the **Config**
button), with the original's label and hover explanation.

The item list lives in `config/boatiview/client.toml`, the same file, keys and
defaults as the original, plus one key of this port:

```toml
#Toggle whether the item held in hand should be rendered whilst the boat is moving
show_hands = true
#Show the hand whatever it holds. Set to true to keep only the items listed below
whitelist_only = false
whitelisted_items = ["minecraft:filled_map"]
```

`whitelist_only` is off by default, so every hand is shown while rowing — the
item you hold, an item of another mod, or the bare arm of an empty hand — which
is what the original's own description promises. Set it to `true` to get the
original's rule back: only the items of `whitelisted_items` are shown. A file
written before this key existed keeps the default, `false`, so upgrading
changes nothing.

An entry is an item id. `modid:*` keeps every item of a mod, and `*` keeps
every item. The file can also switch the feature off on its own: the feature
shows only when both the file and the Mods-page toggle are on.

Horizon's settings are toggles, choices, ranges and colours, so a free list of
item ids cannot be one of them; the file stays the place for it, as the
original documents. Changes are read within a second of saving.

## Build

The mod builds against the SDK of the Horizon build it pins
(`[package.metadata.horizon] sdk` in `Cargo.toml`), which `cargo horizon-mod`
fetches into `.horizon/sdk/`:

```sh
git clone https://github.com/Xileon-exe/Boat-Item-View_horizon.git boatiview
cargo install --locked --git https://gitlab.com/horizon-rust/horizon cargo-horizon-mod
cd boatiview
cargo horizon-mod build --wasm                             # writes target/horizon-mod/boatiview.hmod
cargo horizon-mod check target/horizon-mod/boatiview.hmod  # reads the package back
cargo test                                                 # the original's decisions, without the game
```

`Cargo.toml` names the API by path (`.horizon/sdk/api/crates/horizon-mod-api`),
the only form the tool takes; the build packs
`target/horizon-mod/boatiview.hmod`, with `icon.png` beside the manifest.

0.1.4 is pinned to build `11cd443`, for which no SDK release is published, so
`cargo horizon-mod build --wasm` in this folder stops on the missing release.
For that build only, build the same sources from inside a Horizon checkout of
`11cd4438f756aa5ed1fb90802dfde0cf7a9e38be`, with `horizon-mod-api` pointing at
its `crates/horizon-mod-api`: the tool then uses the checkout's own API, and
the resulting `.hmod` is the one published. `cargo horizon-mod check` reads
the package back either way.

## Changelog

**0.1.9** — the item change animates again. 0.1.8 removed the 0.1 s preview and the animation
with it: the hand stayed still when the stack changed. The hand now gives up `logic::swap_dip` of
the lift for a few ticks, the renderer's own dip and rise (the hand starts at 0.6 of its height and
climbs by a 0.4 lerp a tick), so the new item drops and rises at once, with no delay. Only a real
stack change starts it: the start and the end of the rowing are untouched, as in 0.1.8. Rebuilt for
`7ec3f5b` (Nightly 2026-12-13).

**0.1.5** — the hand is lifted whenever the player rides, even when the game cannot name the
vehicle: both the local player and the camera entity are asked for a ride, and an unreadable
vehicle kind counts as a boat. The diagnostic still writes
`horizon-mod-data/boatiview/render_hand.txt`, now `vehicle:unknown` for such a ride. Rebuilt for
`11cd443`.

**0.1.4** — rebuild for Horizon Nightly 2026-12-06 (`11cd443`). The game
changed its backend interfaces, so 0.1.3 no longer loads. The code, the
settings, the languages and the behaviour are the same as 0.1.3; the hand
lift is not changed.

**0.1.3** — the lift no longer reads a movement key, reads the local player
first, and writes `horizon-mod-data/boatiview/render_hand.txt` for diagnosis.

## Licence

**LGPL-3.0-only**, the original's licence, unchanged. The full text is in
[LICENSE](LICENSE).

The licence requires the sources to be available: they are, in this repository,
under the same licence. If you redistribute a modified `.hmod`, publish the
source of your change as well.

Credits are in [NOTICE.md](NOTICE.md): 50ap5ud5 wrote the original mod,
Treblero had the idea, and Xileon-exe made this port.

## 0.1.6: one decision every 100 ms

`render_hand` runs for both hands of every frame, and its reads — the player's ride, the vehicle's
kind, the config and the held item — were too much work for the runtime's 100 ms epoch budget on a
slow CPU: the game stopped the mod's group in a boat (`epoch deadline ... about 100 ms`). The whole
decision is now made at most once every 100 ms and reused in between, so a frame only reads the
clock. The lift itself is unchanged, and the diagnostic file records the same states.

## The mod list's name and description

Horizon's Mods screen reads `name` and `description` from the manifest as plain text: a value that
looks like a translation key is shown as that key (tested in game), and the manifest has no field
for a per-locale name or description. This mod's entry in that list therefore stays in the
manifest's language whatever the game language; its settings screen and its own GUI follow the game
language through `assets/<id>/lang/`, which is where its 24 locales live.

## 0.1.7: no file writes in the render hook

The 100 ms cache left one disk write a second in the hook that draws the hands, and on this
machine that write alone ran past the runtime's epoch budget: the game stopped the mod's group
again (`epoch deadline ... about 100 ms`). The diagnostic lines now stay in memory and the file is
no longer written; `render_hand.txt` from an older build is left as it was. The lift is unchanged.
