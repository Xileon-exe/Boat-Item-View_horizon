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
| `whitelisted_items` (default `minecraft:filled_map`) | ported |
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
3. Hold an item that is on the list (a filled map by default) and paddle a
   boat. The item stays in view.

This is a client mod. It changes nothing on a server, and a server without it
works the same.

## Settings

`show_hands` is on the mod's page in **Options > Mods** (the **Config**
button), with the original's label and hover explanation.

The item list lives in `config/boatiview/client.toml`, the same file, keys and
defaults as the original:

```toml
#Toggle whether the item held in hand should be rendered whilst the boat is moving
show_hands = true
whitelisted_items = ["minecraft:filled_map"]
```

An entry is an item id. `modid:*` keeps every item of a mod, and `*` keeps
every item. The file can also switch the feature off on its own: the feature
shows only when both the file and the Mods-page toggle are on.

Horizon's settings are toggles, choices, ranges and colours, so a free list of
item ids cannot be one of them; the file stays the place for it, as the
original documents. Changes are read within a second of saving.

## Build

The mod builds inside a Horizon game checkout, against that checkout's own SDK:

```sh
# in the root of a Horizon game checkout
git clone https://github.com/Xileon-exe/Boat-Item-View_horizon.git boatiview
cargo install --locked --git https://github.com/horizon-rust/horizon cargo-horizon-mod
cd boatiview
cargo horizon-mod build --wasm                             # writes target/horizon-mod/boatiview.hmod
cargo horizon-mod check target/horizon-mod/boatiview.hmod  # reads the package back
cargo test                                                 # the original's decisions, without the game
```

`Cargo.toml` names the API by path (`../crates/horizon-mod-api`), which is what
a project inside the game checkout uses; the build packs
`target/horizon-mod/boatiview.hmod`.

## Licence

**LGPL-3.0-only**, the original's licence, unchanged. The full text is in
[LICENSE](LICENSE).

The licence requires the sources to be available: they are, in this repository,
under the same licence. If you redistribute a modified `.hmod`, publish the
source of your change as well.

Credits are in [NOTICE.md](NOTICE.md): 50ap5ud5 wrote the original mod,
Treblero had the idea, and Léo (Xileon-exe) made this port.
