# Notices

## Boat Item View (the original)

- **Boat Item View** — <https://modrinth.com/mod/boat-item-view> —
  <https://github.com/50ap5ud5/BoatItemView>
- Author: **50ap5ud5**
- Original idea: **Treblero** (<https://www.twitch.tv/treblero>)
- Licence: **LGPL-3.0-only** (GNU Lesser General Public License v3.0 only),
  as stated on the Modrinth project and in the jar's `fabric.mod.json`
  (`"license": ".../BoatItemView/blob/26.x-multiloader/LICENSE"`).
- Ported jar: `boatiview-fabric-0.0.9-26.2.jar`, version `26.2-0.0.9-fabric`,
  file id `ooGGheg7`, 1 040 760 bytes, downloaded from the Modrinth CDN,
  SHA-512
  `7b680019482320203bed85bc1d581bf3f054dd643dfec3f12492b7f2e1d95393ccde766a1e0d18d869fa682f7c3a8a8a32d0a3877ff5fb7781d087eefb9233ab`.

The original's code was read from that jar (decompiled) and its behaviour
re-implemented for Horizon. Its icon (`icon.png`, scaled from the original's
590×590 to 512×512 to fit Horizon's icon limit), its language files
(`assets/boatiview/lang/`) and its settings' names, defaults and comments are
reused under the same LGPL-3.0-only licence.

## This port

- **Boat Item View for Horizon** — <https://github.com/Xileon-exe/Boat-Item-View_horizon>
- Author: **Léo (Xileon-exe)**
- Credits: **50ap5ud5**, author of the original Boat Item View; **Treblero**,
  for the original idea.
- Version: **0.1.4**
- Licence: **LGPL-3.0-only**, the original's, unchanged. The port's source is
  the repository above, under the same licence, as the licence requires.
- Built against the Horizon mod API (`mod_api`) of a Horizon game checkout;
  no code from the game or the SDK is included here.

The languages the original ships are kept as they are, except for the hover
explanations it left in English: those are translated in
`assets/boatiview/lang/` (see [PARITY.md](PARITY.md), "Languages").

0.1.4 is a compatibility rebuild against Horizon build `11cd443`: the same
code, the same behaviour, the same languages, built again because the game
changed its backend interfaces. No feature and no fix is added.

0.1.3 adds a diagnostic file, `horizon-mod-data/boatiview/render_hand.txt`,
written by the mod itself while a hand is drawn: it holds no game data and no
personal data, only the hand's equip value and the vehicle the player rides.
See [PARITY.md](PARITY.md) row 28.
