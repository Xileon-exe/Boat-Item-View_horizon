<div align="center">

<img src="icon.png" width="96" alt="Boat Item View icon">

# Boat Item View

[![Horizon](https://img.shields.io/badge/Horizon-26.3-2cc4d6?style=flat-square)](https://github.com/horizon-rust/horizon)
[![Minecraft](https://img.shields.io/badge/Minecraft-Java%2026.3-62b47a?style=flat-square)](https://www.minecraft.net)
[![Nightly](https://img.shields.io/badge/nightly-2026--12--13%207ec3f5b-8957e5?style=flat-square)](#install)
[![Version](https://img.shields.io/badge/version-1.0.0-2cc4d6?style=flat-square)](https://github.com/Xileon-exe/Boat-Item-View_horizon/releases)
[![Licence](https://img.shields.io/badge/licence-LGPL--3.0--only-blue?style=flat-square)](LICENSE)

**View your held items whilst you sit in a moving boat!**
[What it is](#what-it-is) | [What it does](#what-it-does) | [Why this port](#why-this-port) | [Install](#install) | [Settings](#settings) | [Development](#development) | [Contributors](#contributors) | [Credits](#credits) | [Licence](#licence)

</div>

## What it is

Boat Item View is a client mod for [Horizon](https://github.com/horizon-rust/horizon), the Minecraft: Java Edition 26.3 client written in Rust. It is a port of [Boat Item View](https://github.com/50ap5ud5/BoatItemView) by 50ap5ud5, from an idea by Treblero.

When you paddle a boat, the game lowers both hands out of view and you cannot see what you hold. The mod keeps the hand up, so the item, the map or the bare arm stays on screen while you row. It is for players who travel by boat and want to see their map, their sword or their food.

It draws on the client only, sends nothing and changes nothing in the world. Some servers may disallow client mods: check their rules before you play.

## What it does

### The hand while rowing

While you ride a boat or a raft, the hand's pose is lifted back to where a fully equipped hand sits, so the item in your hand is drawn instead of dropping out of view. An unreadable vehicle kind counts as a boat, because leaving the hand down is the bug the mod fixes. The lift follows the game's own equip displacement every frame, so the hand moves with the game's animation, not on a timer of its own.

### The item change

When the stack in your hand changes while you row, the game's own change plays at once: the hand dips by the renderer's 0.4-of-the-height step and rises again by a 0.4 lerp a tick, so the new item animates as it does on foot, with no delay and no frozen image. Only a real stack change starts the dip, so the start and the end of the rowing stay smooth.

### The item list

By default every hand is kept, whatever it holds, an empty hand included. The original keeps only the items of a list, and `whitelist_only` restores that exactly: with the list on, an exact entry (`carrot` or `minecraft:carrot`), a namespace entry (`modid:*`) or `*` decides which hands stay up. The default list is `minecraft:filled_map`, the original's.

### A held map and its arms

A held map is placed exactly as in vanilla: in the main hand with an empty off hand the map and both arms follow the game's two-handed pose, and a one-handed map keeps its own place while the arm moves down to meet it. The arm's move is computed from the game's own pose chain, so the hand stays on the map at every equip value.

## Why this port

- **The pose, not the tick.** The original writes the held stack and an equip height of 1.4 back into the renderer before the game clamps it. Horizon does not let a mod set that height, but `render_hand` carries the pose the game is about to draw, so the port lifts that pose by the game's own displacement. The item lands exactly where a fully equipped one is drawn.
- **The original's config file.** `config/boatiview/client.toml` keeps the original's names, defaults and comments, and the Mods-page toggle writes the same `show_hands` value the file holds.
- **The map gets its own number, and its arms get theirs.** A held map's pose drops by `equip * 1.2` where an item's drops by `equip * 0.6`; the port lifts each hand by its own value, so a map is placed exactly. A map in the main hand with an empty off hand is held with **both** hands, and its arms carry that same 1.2: nothing to do. A one-handed map's arms drop by 0.6 only, and inside the arm's own 10° turn, so the port moves them back by the map's 1.2 and by that turned 0.6 — `(-0.104, -0.609, 0)` at `equip = 1`, not `(0, -0.6, 0)` — written in the hand's frame and turned into the arm's own, since the arm's pose turns its frame by 120° and more. A test builds the two vanilla poses and holds the map's place over the arm at every `equip`.
- **A decision, not a read per frame.** The ride, the config and the held item are read a few times a second and the lift follows the frame's own `equip`, so a slow frame does not become a jump.
- **A diagnostic file.** `horizon-mod-data/boatiview/render_hand.txt` records the `equip` value, the ride and the lift, at most one line a second, so a report from the game says which condition held.
- **8 languages, 26 unit tests.** The tests cover the list's matching, the defaults, the lift numbers, the map arms' drop and its frame, the map's place under the arm (from the two vanilla poses), the config file and the item-change dip; they need no game.

## Install

1. Download `boatiview.hmod` from the [releases page](https://github.com/Xileon-exe/Boat-Item-View_horizon/releases).
2. Put it in `%APPDATA%\horizon\horizon-mods\`.
3. Enable **Boat Item View** in **Options → Mods** if it is not already on.
4. Press **Play**.

The package is compiled against the pinned Nightly, Horizon build `7ec3f5b` (Nightly 2026-12-13), and was tested in game on that build. A package built for another build is refused at load time: install the version that names the build you play.

## Settings

| Setting | Default | What it does |
| --- | --- | --- |
| Show Items in Moving Boat | On | Keeps the hand, and the item it holds, visible while the boat moves. |

The rest is in `config/boatiview/client.toml`:

| Key | Default | What it does |
| --- | --- | --- |
| `show_hands` | `true` | The same switch as the Mods page; the feature shows when both are on. |
| `whitelist_only` | `false` | Off, every hand is kept, an empty one included. On, only the list below is kept. |
| `whitelisted_items` | `["minecraft:filled_map"]` | The items kept in hand. `modid:*` keeps a whole namespace, `*` keeps every item. |

## Development

```sh
cargo horizon-mod build --wasm
```

This writes `target/horizon-mod/boatiview.hmod`. `cargo horizon-mod check` builds it for the host and for `wasm32` and reports what it uses of the API. `cargo test` runs the 26 unit tests; they need no game and no host.

The build is pinned to Horizon `7ec3f5b`. To follow a newer Nightly, update the SDK pin in `Cargo.toml` (`[package.metadata.horizon]`) and the `sha512` in `horizon-mod.toml` after the rebuild, then run `cargo horizon-mod check` again.

### Project layout

```text
src/lib.rs     the mod entry point
src/glue.rs    the hooks: the lift, the item-change dip, the map's arms, the config and the diagnostic
src/logic.rs   pure rules: the list, the lift numbers, the dip curve, the map arm move
src/config.rs  the config file, its defaults and its parser
assets/boatiview/lang/  the settings text (8 files)
horizon-mod.toml        mod manifest and the package pin
Cargo.toml              Rust crate and pinned SDK build
```

See [`NOTICE.md`](NOTICE.md) and [`PARITY.md`](PARITY.md) for the full attribution and the parity ledger.

## Contributors

- **[Xileon-exe](https://github.com/Xileon-exe)**: the Horizon port, its settings, its diagnostic and its documentation.
- **[50ap5ud5](https://github.com/50ap5ud5)**: the original Boat Item View.
- **Treblero**: the idea behind the original.

## Credits

- **Original mod:** Boat Item View by [50ap5ud5](https://github.com/50ap5ud5), [50ap5ud5/BoatItemView](https://github.com/50ap5ud5/BoatItemView), released under the **GNU Lesser General Public License 3.0 only**. The port keeps the original's licence text and copyright notice, its icon and its language files under that licence, and credits the original in `NOTICE.md`.
- **Original idea:** [Treblero](https://www.twitch.tv/treblero).

## Licence

**LGPL-3.0-only**. See [`LICENSE`](LICENSE).

Not affiliated with or endorsed by Mojang Studios, Microsoft, 50ap5ud5 or the Horizon team.
