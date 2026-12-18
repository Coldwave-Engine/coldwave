# Keepfall: credits

Keepfall's design, rules, scripts, scenes, shaders, land and tools were made for it. What it uses
from others is below, pack by pack. Every file has a source note beside it (`NAME.from.toml`) with
its pack, the file it came from, that file's SHA-256 as it came, and what was changed. The CC0
works do not require credit; they are credited because their makers deserve it.

## CC0 1.0 (public domain)

Licence: [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). Each pack's own licence
file says CC0.

| Files | Pack | Author | Source | Changes |
| --- | --- | --- | --- | --- |
| `art/castle/` (walls, towers, roofs, flags, siege engines, rocks) | Castle Kit 2.0 | Kenney (www.kenney.nl) | [kenney.nl/assets/castle-kit](https://kenney.nl/assets/castle-kit) | Walls and tower pieces cut into chunks by `tools/fracture.py` in Blender: straight cuts, the cut faces filled with the piece's own stone, nothing else changed. The trebuchet split into its frame and its arm by `tools/treb.py`, nothing remodelled. The rest as it came |
| `art/town/` (houses, roofs, chimneys, trees, lanterns, stalls, a cart, a windmill) | Fantasy Town Kit | Kenney | [kenney.nl/assets/fantasy-town-kit](https://kenney.nl/assets/fantasy-town-kit) | As it came |
| `art/pirate/` (ships, boulders, barrels, crates) | Pirate Kit | Kenney | [kenney.nl/assets/pirate-kit](https://kenney.nl/assets/pirate-kit) | As it came |
| `art/folk/` (the soldiers and knights, with their clips) | Mini Characters | Kenney | [kenney.nl/assets/mini-characters](https://kenney.nl/assets/mini-characters) | As it came |
| `sounds/impact*.ogg` | Impact Sounds | Kenney | [kenney.nl/assets/impact-sounds](https://kenney.nl/assets/impact-sounds) | As it came |
| `sounds/creak1.ogg`, `sounds/cloth2.ogg` | RPG Audio | Kenney | [kenney.nl/assets/rpg-audio](https://kenney.nl/assets/rpg-audio) | As it came |
| `sounds/explosionCrunch_000.ogg`, `sounds/lowFrequency_explosion_000.ogg` | Sci-fi Sounds | Kenney | [kenney.nl/assets/sci-fi-sounds](https://kenney.nl/assets/sci-fi-sounds) | As it came |
| `sounds/maximize_006.ogg`, `sounds/confirmation_002.ogg` | Interface Sounds | Kenney | [kenney.nl/assets/interface-sounds](https://kenney.nl/assets/interface-sounds) | As it came |
| `sounds/wave_1.ogg` to `wave_4.ogg` | Beach Ocean Waves | jasinski (freesound.org), prepared by AK Game Audio | [opengameart.org/content/beach-ocean-waves](https://opengameart.org/content/beach-ocean-waves) | FLAC to Ogg Vorbis (ffmpeg), faded in 0.3 s and out 0.6 s |

## SIL Open Font License 1.1

Licence: [SIL OFL 1.1](https://openfontlicense.org/), its text in `fonts/OFL.txt`.

| Files | Font | Author | Source | Changes |
| --- | --- | --- | --- | --- |
| `fonts/Fraunces-Display.ttf`, `fonts/Fraunces-Text.ttf` | Fraunces | The Fraunces Project Authors (Undercase Type) | [github.com/google/fonts/tree/main/ofl/fraunces](https://github.com/google/fonts/tree/main/ofl/fraunces) | The variable font fixed at two instances (weight 700, optical size 72, SOFT 100; weight 600, optical size 24, SOFT 50; WONK 0) and cut to Latin-1 with fontTools |
