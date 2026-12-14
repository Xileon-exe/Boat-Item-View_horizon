<div align="center">

<img src="icon.png" width="96" alt="Boat Item View icon">

# Boat Item View

[![Horizon](https://img.shields.io/badge/Horizon-26.3-2cc4d6?style=flat-square)](https://github.com/horizon-rust/horizon)
[![Minecraft](https://img.shields.io/badge/Minecraft-Java%2026.3-62b47a?style=flat-square)](https://www.minecraft.net)
[![Nightly](https://img.shields.io/badge/nightly-2026--12--13%207ec3f5b-8957e5?style=flat-square)](https://github.com/horizon-rust/horizon)
[![Version](https://img.shields.io/badge/version-0.1.9-2cc4d6?style=flat-square)](https://github.com/Xileon-exe/Boat-Item-View_horizon/releases)
[![Licence](https://img.shields.io/badge/licence-LGPL--3.0--only-blue?style=flat-square)](LICENSE)

**Keeps the item in your hand on screen while you row a boat, and plays the game's own item-change animation when you swap it.**

[What it is](#what-it-is) | [What it does](#what-it-does) | [Why this port](#why-this-port) | [Install](#install) | [Settings](#settings) | [Development](#development) | [Contributors](#contributors) | [Credits](#credits) | [Licence](#licence)

</div>

## What it is

Boat Item View is a **WebAssembly client mod** for [Horizon](https://github.com/horizon-rust/horizon), the Minecraft: Java Edition 26.3 client written in Rust. It is a port of [Boat Item View](https://github.com/50ap5ud5/BoatItemView) by 50ap5ud5, from an idea by Treblero.

While you row, the game lowers the first-person hands out of view, so the item you hold disappears. This mod puts the hand back where it is drawn when you stand still, item and all, so you can see what you are holding and what you are about to use.

It is for anyone who rows with a map, a fishing rod, food or a block in hand. It draws on the client only, sends nothing and changes nothing in the world.

## What it does

### While you row

Ride a boat or a raft and the hand stays up, drawn with its item exactly as it is when you are not rowing: the same place, the same pose, the same item. The bare arm of an empty hand is kept too, and so is a held map.

The lift follows the game's own hand height frame by frame, so it starts and ends with the game's movement and never steps. Away from a boat the hand is the game's own again, once its height has come back to zero.

### When you change the item

Swapping the stack in your hand plays the game's own item-change animation at once: the hand dips and rises with the same numbers a fully equipped hand uses. There is no delay before it and no frozen image of the old item.

Only a real stack change starts it, so the first and the last frame of the rowing stay smooth.

### The honest limits

- Horizon gives a mod no way to set the renderer's hand height, so the port lifts the hand's pose by the game's own displacement instead of forcing the height the original forces. The result is the same place on screen.
- A held map is placed exactly; the arms under it sit slightly higher than the original's.
- The mod keeps the hand up while you ride a boat or a raft. Horizon cannot tell which passenger is steering, so a passenger in a boat someone else rows also keeps the hand up, and a hand the game lowers for another reason in a boat is lifted for those ticks too.

## Why this port

- **The original's rule, kept.** The Java mod writes the held stack and the equip height 1.4 back into `ItemInHandRenderer`, which the game then clamps to 1.0. The port reads the same condition — riding a boat, hand lowered by the game — and puts the pose where a fully equipped hand is drawn.
- **The original's item list, kept.** `whitelisted_items` accepts item ids, `modid:*` for a whole namespace and `*` for everything, in the same order and with the same duplicates rule.
- **Every hand by default.** The original's list defaults to `minecraft:filled_map` alone, so a player holding anything else saw nothing. This port shows every hand unless `whitelist_only` is set, which restores the original's filter exactly.
- **The item-change animation, reimplemented.** The dip is the renderer's: the hand starts at 0.6 of its height and climbs by a 0.4 lerp a tick. Running it on the frame clock keeps it smooth at any frame rate and ends it inside eight ticks.
- **The original's config file.** `config/boatiview/client.toml` keeps the original's keys, order and comments, and is read while the game runs.
- **Eight language files.** The labels and the hover explanations read in the player's language.
- **Tested.** 23 unit tests, and the package passes the mod check against the pinned Nightly build.

## Install

1. Download **`boatiview.hmod`** from the [releases page](https://github.com/Xileon-exe/Boat-Item-View_horizon/releases).
2. Put it in `%APPDATA%\horizon\horizon-mods\`.
3. Start the game and turn **Boat Item View** on in **Options → Mods** if it is not already on.
4. Row a boat with something in hand.

The package is built against the pinned Horizon Nightly `7ec3f5b` (Nightly 2026-12-13), the first build that loads it. On an older build the launcher refuses it.

## Settings

| Setting | Default | What it does |
| --- | --- | --- |
| Show Items in Moving Boat (`show_hands`, on the mod's page in **Options → Mods**) | On | Whether the hand stays visible while the boat moves. The file's value can switch it off on its own: the hand shows when both are on. |
| `show_hands` in `config/boatiview/client.toml` | `true` | The original's own switch, in the original's file. |
| `whitelist_only` in the same file | `false` | Off, every hand is shown: the held item, an item of another mod, or a bare arm. On, only the items of `whitelisted_items` are shown, as in the original. |
| `whitelisted_items` in the same file | `["minecraft:filled_map"]` | The item list. An entry is an item id, `modid:*` keeps a whole namespace, and `*` keeps every item. |

```toml
#Toggle whether the item held in hand should be rendered whilst the boat is moving
show_hands = true
#Show the hand whatever it holds. Set to true to keep only the items listed below
whitelist_only = false
#List of items that will make the hand display when a boat is moving. Seperate every entry except the last one with commas
whitelisted_items = ["minecraft:filled_map"]
```

A list of item ids is not one of Horizon's setting kinds, so it stays in the file, as the original documents. An edited file is read while the game runs.

## Development

### Build from source

```sh
cargo horizon-mod build --wasm
```

This writes `target/horizon-mod/boatiview.hmod`. `cargo horizon-mod check target/horizon-mod/boatiview.hmod` verifies the package.

After a Horizon update, repin the project to the current Nightly: the game build is named in `Cargo.toml` and in `horizon-mod.toml`, and `cargo horizon-mod check` fetches that build's SDK into `.horizon/sdk/`.

### Tests

```sh
cargo test
```

The **23 unit tests** need no game and no GPU. They cover the item list's matching and its wildcards, the lift numbers, the item-change dip, the config file's parser, the ride test and the diagnostic file.

### The diagnostic file

`render_hand` writes `horizon-mod-data/boatiview/render_hand.txt`: the hand's equip height, the ride (`no_local_player`, `on_foot`, `vehicle:<id>`) and the lift it applied, at most one line a second and only when that state changes. It says which condition held, or which one broke.

### Project layout

```text
src/logic.rs     the lift numbers, the item list and the item-change dip
src/config.rs    the original's config file and its parser
src/glue.rs      the render hook, the settings and the diagnostic file
src/lib.rs       the mod entry point
assets/boatiview/lang/   settings translations (8 files)
horizon-mod.toml         Horizon mod manifest
Cargo.toml               Rust crate and pinned SDK build
```

`PARITY.md` lists, one row per behaviour of the original, what matches and what differs. `NOTICE.md` holds the attribution.

## Contributors

- **[Xileon-exe](https://github.com/Xileon-exe)**: the Horizon port; implementation, packaging and documentation.
- **[50ap5ud5](https://github.com/50ap5ud5)**: the original Boat Item View.
- **[Treblero](https://www.twitch.tv/treblero)**: the original idea.

## Credits

- **Original mod:** Boat Item View by [50ap5ud5](https://github.com/50ap5ud5), [50ap5ud5/BoatItemView](https://github.com/50ap5ud5/BoatItemView) ([Modrinth](https://modrinth.com/mod/boat-item-view)), released under the **GNU Lesser General Public License, version 3 only**.
- **Original idea:** [Treblero](https://www.twitch.tv/treblero).
- **This port:** [Xileon-exe](https://github.com/Xileon-exe), [Xileon-exe/Boat-Item-View_horizon](https://github.com/Xileon-exe/Boat-Item-View_horizon).

The original's icon and language files ship in this package under the same licence. See [`NOTICE.md`](NOTICE.md).

## Licence

**GNU Lesser General Public License, version 3 only** (LGPL-3.0-only). See [`LICENSE`](LICENSE).

Not affiliated with or endorsed by Mojang Studios, Microsoft, 50ap5ud5, Treblero or the Horizon team.
