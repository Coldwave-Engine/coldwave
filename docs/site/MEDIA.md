# The site's films and pictures

What made each film and picture the site shows, and the command that makes it again. Keep
it with the files: a file added, remade or removed changes its row here in the same commit.

Every engine film and still below is drawn by `frost film` from a game's recorded run in
this repository (the game's own camera, eight moments a frame; docs/film.md) and encoded for
the site by ffmpeg (H.264, `yuv420p`, `+faststart`, no sound; WebP stills by cwebp); the
files drawn before 21 December 2026 by `frost run --headless`, one moment a frame.
`docs/site/films.toml` is each one's recipe and `scripts/site_films NAME` makes it (with no
name, all of them): build the release `frost` first (`cargo build --release -p frost_cli
--bin frost`). A film that changes something of its game (a heading hidden, no recorded
input) is drawn from a copy with one script added, `film.luau`, which the tool writes from
the entry, and its `replay` left out (it is another run); the game's own scene, art and
scripts are untouched, so every frame is what the engine draws. A camera that circles,
follows or flies is a camera file of `frost film`'s, never a script.

The editor's pictures are screenshots of the editor (coldwave-editor) driven through its
Tauri MCP bridge by its `verify` skill, with games made from the engine's templates and
fixtures only.

## The Showcase's captures (12 December 2026)

The Showcase's cards of interface, first-person and physics demonstrations and of three large
scenes (docs/site/showcase.toml) show pictures and films taken outside this repository:
screenshots and recordings of the engine's own drawing, from games whose files are not all
in the repository, and three flights through third-party scenes drawn by 0.5 with work not
in 0.5, baked light and a floor that mirrors (credits in docs/guide/credits.md). Every film opens
with the engine's splash, so a film's poster and its card's clip are taken after it.
The films of 13 December: Depot Nine and Solwarden re-recorded with the splash
(`frontend-shots/`), and the street and the bistro from the showreel's 1920x1080 films,
their posters the showreel's own (`showreel/`, with its README and CREDITS); and Kestle's
film of `fixtures/kestle` (`robot-shots/`), its poster a frame of the film. Zero-Day's film
is the reworked one of 14 December, 1920x1080 with baked light and a floor that mirrors the
hall, its poster a still of the low aisle made with it (`zeroday/`). Each file here is a small
derivative made by `scripts/site_captures --captures DIR [ID]` from the capture its row names,
as the folder the maintainers keep the captures in names it (`path@WxH+X+Y` is a crop); the
captures themselves are not in the repository. To use a better capture, change its name in
the item's `make` and run the script for that item.

The five places of 17 December (`armada`, `river-of-bells`, `otheryn`, `vaura-cut`, `sennarow`)
are films the engine drew offline, every frame, with frost r571 (3840x2160; Sennarow 2560x1440),
kept near-lossless by the maintainers; their posters are 4K stills of the same scenes. The films
have no sound. The scenes are not in the repository.

On 18 December all five were drawn again
at 1920x1080 with frost r571, because small lights flickered as the camera flew and the people
stood still. Each film frame is now the average of eight pictures the engine drew within that
sixtieth of a second, each looking a part of a pixel aside (in `otheryn` the whole scene moves
on between the eight; in the others the camera does), averaged in linear light with ffmpeg and
nothing else. The standing figures of `otheryn`, `sennarow` and `vaura-cut` now move, by a vertex
shader each. Measured as the share of pixels that go bright, dark, bright over three frames, in
the middle of the picture, summed over one second in every four: `otheryn` 8.8 before and 5.4
after, `sennarow` 19.9 and 12.6, `vaura-cut` 4.3 and 3.2, `river-of-bells` 4.8 and 1.7, `armada` 4.5
and 3.7. The front page's film was cut again from these.

| File | Size | Shows | Made from |
| --- | --- | --- | --- |
| `docs/media/showcase/new/armada.webp` | 79 kB | The armada: 1440 wide | `armada/poster.png` |
| `docs/media/showcase/new/armada-whole.mp4` | 3,896 kB | The armada: 960 wide, whole, for the card and for phones | `armada/film-master.mp4` |
| `docs/media/showcase/new/armada-1080p.mp4` | 14,036 kB | The armada: 1920 wide, whole | `armada/film-master.mp4` |
| `docs/media/showcase/new/river-of-bells.webp` | 163 kB | The river of bells: 1440 wide | `river/poster.png` |
| `docs/media/showcase/new/river-of-bells-whole.mp4` | 5,226 kB | The river of bells: 960 wide, whole, for the card and for phones | `river/film-master.mp4` |
| `docs/media/showcase/new/river-of-bells-1080p.mp4` | 16,165 kB | The river of bells: 1920 wide, whole | `river/film-master.mp4` |
| `docs/media/showcase/new/otheryn.webp` | 134 kB | Last rain at Otheryn: 1440 wide | `darkcity/poster.png` |
| `docs/media/showcase/new/otheryn-whole.mp4` | 7,383 kB | Last rain at Otheryn: 960 wide, whole, for the card and for phones | `darkcity/film-master.mp4` |
| `docs/media/showcase/new/otheryn-1080p.mp4` | 20,408 kB | Last rain at Otheryn: 1920 wide, whole | `darkcity/film-master.mp4` |
| `docs/media/showcase/new/vaura-cut.webp` | 112 kB | Vaura Cut: 1440 wide | `crater/poster.png` |
| `docs/media/showcase/new/vaura-cut-whole.mp4` | 2,318 kB | Vaura Cut: 960 wide, whole, for the card and for phones | `crater/film-master.mp4` |
| `docs/media/showcase/new/vaura-cut-1080p.mp4` | 8,590 kB | Vaura Cut: 1920 wide, whole | `crater/film-master.mp4` |
| `docs/media/showcase/new/sennarow.webp` | 223 kB | Sennarow: 1440 wide | `treecity/poster.png` |
| `docs/media/showcase/new/sennarow-whole.mp4` | 5,492 kB | Sennarow: 960 wide, whole, for the card and for phones | `treecity/film-master.mp4` |
| `docs/media/showcase/new/sennarow-1080p.mp4` | 13,592 kB | Sennarow: 1920 wide, whole | `treecity/film-master.mp4` |
| `docs/media/showcase/new/depot-nine.webp` | 27 kB | Depot Nine: 1280 wide, the frame at 3 s | `frontend-shots/02-depot-nine.mp4` |
| `docs/media/showcase/new/depot-nine.mp4` | 269 kB | Depot Nine: 640 wide, 8 s from 2 s | `frontend-shots/02-depot-nine.mp4` |
| `docs/media/showcase/new/depot-nine-720p.mp4` | 4,235 kB | Depot Nine: 1280 wide, whole, with its sound | `frontend-shots/02-depot-nine.mp4` |
| `docs/media/showcase/new/glass.webp` | 16 kB | Frosted glass: 960 wide | `glass-shots/glass-3d-1280.png` |
| `docs/media/showcase/new/glass-large.webp` | 27 kB | Frosted glass: 1920 wide | `glass-shots/glass-3d-1280.png` |
| `docs/media/showcase/new/glass-1.webp` | 37 kB | Frosted glass: 1920 wide | `glass-shots/first-frosted-panel-2d.png` |
| `docs/media/showcase/new/box-look-1-before.webp` | 17 kB | The box look: 1280 wide | `uilook-shots/before-shop.png` |
| `docs/media/showcase/new/box-look-1-after.webp` | 24 kB | The box look: 1280 wide | `uilook-shots/after-shop.png` |
| `docs/media/showcase/new/box-look-2-before.webp` | 7 kB | The box look: 1280 wide | `uilook-shots/before-title-settings-open.png` |
| `docs/media/showcase/new/box-look-2-after.webp` | 12 kB | The box look: 1280 wide | `uilook-shots/after-title-settings-open.png` |
| `docs/media/showcase/new/box-look-3-before.webp` | 9 kB | The box look: 1280 wide | `uilook-shots/before-title.png` |
| `docs/media/showcase/new/box-look-3-after.webp` | 13 kB | The box look: 1280 wide | `uilook-shots/after-title.png` |
| `docs/media/showcase/new/box-look-4-before.webp` | 12 kB | The box look: 1280 wide | `uilook-shots/before-hud.png` |
| `docs/media/showcase/new/box-look-4-after.webp` | 15 kB | The box look: 1280 wide | `uilook-shots/after-hud.png` |
| `docs/media/showcase/new/view-model-1-before.webp` | 8 kB | The held pistol: 1280 wide | `viewmodel-shots/viewmodel-old-wide.png` |
| `docs/media/showcase/new/view-model-1-after.webp` | 9 kB | The held pistol: 1280 wide | `viewmodel-shots/viewmodel-new-wide.png` |
| `docs/media/showcase/new/view-model-2-before.webp` | 9 kB | The held pistol: 1280 wide | `viewmodel-shots/viewmodel-old-fire.png` |
| `docs/media/showcase/new/view-model-2-after.webp` | 11 kB | The held pistol: 1280 wide | `viewmodel-shots/viewmodel-new-fire.png` |
| `docs/media/showcase/new/view-model-3-before.webp` | 3 kB | The held pistol: 1280 wide | `viewmodel-shots/viewmodel-old-wall.png` |
| `docs/media/showcase/new/view-model-3-after.webp` | 4 kB | The held pistol: 1280 wide | `viewmodel-shots/viewmodel-new-wall.png` |
| `docs/media/showcase/new/view-model-4-before.webp` | 6 kB | The held pistol: 1280 wide | `viewmodel-shots/viewmodel-old-glass.png` |
| `docs/media/showcase/new/view-model-4-after.webp` | 6 kB | The held pistol: 1280 wide | `viewmodel-shots/viewmodel-new-glass.png` |
| `docs/media/showcase/new/flint-front-end.webp` | 22 kB | Flint's front end: 960 wide | `ui2-shots/flint-title-composed.png` |
| `docs/media/showcase/new/flint-front-end-large.webp` | 35 kB | Flint's front end: 1920 wide | `ui2-shots/flint-title-composed.png` |
| `docs/media/showcase/new/flint-front-end-1.webp` | 12 kB | Flint's front end: 1920 wide | `ui2-shots/flint-hud-hit.png` |
| `docs/media/showcase/new/flint-front-end-2.webp` | 14 kB | Flint's front end: 1920 wide | `ui2-shots/flint-paused.png` |
| `docs/media/showcase/new/flint-front-end-3.webp` | 17 kB | Flint's front end: 1920 wide | `ui2-shots/flint-allclear.png` |
| `docs/media/showcase/new/depot-nine-screens.webp` | 33 kB | Depot Nine, every screen: 960 wide | `frontend-shots/02-screens-sheet-b.png@1280x720+0+720` |
| `docs/media/showcase/new/depot-nine-screens-large.webp` | 53 kB | Depot Nine, every screen: 1920 wide | `frontend-shots/02-screens-sheet-b.png@1280x720+0+720` |
| `docs/media/showcase/new/depot-nine-screens-1.webp` | 36 kB | Depot Nine, every screen: 1920 wide | `frontend-shots/02-screens-sheet.png@1280x720+1280+720` |
| `docs/media/showcase/new/depot-nine-screens-2.webp` | 42 kB | Depot Nine, every screen: 1920 wide | `frontend-shots/02-screens-sheet.png@1280x720+1280+0` |
| `docs/media/showcase/new/depot-nine-screens-3.webp` | 22 kB | Depot Nine, every screen: 1920 wide | `frontend-shots/02-screens-sheet.png@1280x720+0+720` |
| `docs/media/showcase/new/depot-nine-screens-4.webp` | 32 kB | Depot Nine, every screen: 1920 wide | `frontend-shots/02-screens-sheet.png@1280x720+0+0` |
| `docs/media/showcase/new/edges-1-before.webp` | 4 kB | Smoother edges: 1280 wide | `edges-shots/03-cutout-edge-400.png@300x288+0+0` |
| `docs/media/showcase/new/edges-1-after.webp` | 4 kB | Smoother edges: 1280 wide | `edges-shots/03-cutout-edge-400.png@300x288+304+0` |
| `docs/media/showcase/new/edges-2-before.webp` | 9 kB | Smoother edges: 1280 wide | `edges-shots/01-silhouette-400.png@460x440+0+0` |
| `docs/media/showcase/new/edges-2-after.webp` | 9 kB | Smoother edges: 1280 wide | `edges-shots/01-silhouette-400.png@460x440+464+0` |
| `docs/media/showcase/new/mannequin.webp` | 7 kB | The mannequin: 960 wide | `mannequin-shots/42-third-person-aim-with-pistol.png` |
| `docs/media/showcase/new/mannequin-large.webp` | 8 kB | The mannequin: 1920 wide | `mannequin-shots/42-third-person-aim-with-pistol.png` |
| `docs/media/showcase/new/mannequin-1.webp` | 15 kB | The mannequin: 1920 wide | `mannequin-shots/43-flint-bots-strafing.png` |
| `docs/media/showcase/new/box-look-cards.webp` | 20 kB | The box look, an inventory: 960 wide | `uilook-shots/uilook-2x-cards.png` |
| `docs/media/showcase/new/box-look-cards-large.webp` | 33 kB | The box look, an inventory: 1920 wide | `uilook-shots/uilook-2x-cards.png` |
| `docs/media/showcase/new/bistro-interior.webp` | 70 kB | The bistro, inside: 960 wide | `showreel/coldwave-bistro-poster.png` |
| `docs/media/showcase/new/bistro-interior.mp4` | 465 kB | The bistro, inside: 640 wide, 8 s from 2 s | `showreel/coldwave-bistro.mp4` |
| `docs/media/showcase/new/bistro-interior-720p.mp4` | 4,675 kB | The bistro, inside: 1280 wide, whole (no sound) | `showreel/coldwave-bistro.mp4` |
| `docs/media/showcase/new/bistro-exterior.webp` | 58 kB | The bistro's street: 960 wide | `showreel/coldwave-street-poster.png` |
| `docs/media/showcase/new/bistro-exterior.mp4` | 592 kB | The bistro's street: 640 wide, 8 s from 2 s | `showreel/coldwave-street.mp4` |
| `docs/media/showcase/new/bistro-exterior-720p.mp4` | 5,930 kB | The bistro's street: 1280 wide, whole (no sound) | `showreel/coldwave-street.mp4` |
| `docs/media/showcase/new/zero-day.webp` | 26 kB | Zero-Day: 960 wide | `zeroday/coldwave-zeroday-poster.png` |
| `docs/media/showcase/new/zero-day.mp4` | 214 kB | Zero-Day: 640 wide, 8 s from 2 s | `zeroday/coldwave-zeroday.mp4` |
| `docs/media/showcase/new/zero-day-720p.mp4` | 3,861 kB | Zero-Day: 1280 wide, whole (no sound) | `zeroday/coldwave-zeroday.mp4` |
| `docs/media/showcase/new/depot-nine-loop.mp4` | 1,284 kB | Depot Nine: 1280 wide, 10 s from 2 s | `frontend-shots/02-depot-nine.mp4` |
| `docs/media/showcase/new/solwarden.webp` | 26 kB | Solwarden: 960 wide, the frame at 4 s | `frontend-shots/03-solwarden-launcher.mp4` |
| `docs/media/showcase/new/solwarden.mp4` | 95 kB | Solwarden: 640 wide, 8 s from 2 s | `frontend-shots/03-solwarden-launcher.mp4` |
| `docs/media/showcase/new/solwarden-720p.mp4` | 972 kB | Solwarden: 1280 wide, whole, with its sound | `frontend-shots/03-solwarden-launcher.mp4` |
| `docs/media/showcase/new/kestle.webp` | 20 kB | Kestle: 960 wide, the frame at 8.5 s | `robot-shots/kestle-film.mp4` |
| `docs/media/showcase/new/kestle.mp4` | 342 kB | Kestle: 640 wide, 8 s from 5 s | `robot-shots/kestle-film.mp4` |
| `docs/media/showcase/new/kestle-720p.mp4` | 4,714 kB | Kestle: 1280 wide, whole (no sound) | `robot-shots/kestle-film.mp4` |

## The front page's film (17 December 2026)

Cut from the five places' films (`armada`, `river-of-bells`, `otheryn`, `vaura-cut`, `sennarow`),
which the engine drew frame by frame, not in real time. 62 seconds, no sound.

| File | Size | Shows | Where |
| --- | --- | --- | --- |
| `docs/site/landing/home/assets/can/launch-1080p.mp4` | 22.25 MB | the film, 1920x1080, 60 fps | front page, when pressed |
| `docs/site/landing/home/assets/can/launch.mp4` | 9.03 MB | the film, 1280x720, 30 fps | front page |
| `docs/site/landing/home/assets/can/launch-phone.mp4` | 3.17 MB | the film, 854x480, 30 fps | front page, on a phone |
| `docs/site/landing/home/assets/can/launch.jpg` | 189 kB | Last rain at Otheryn's poster, 1440 wide | front page |

## Keepfall's film (11 December 2026)

Keepfall (`docs/examples/keepfall`) playing a siege from the first stone to the castle
taken, drawn by the engine at 1920x1080 and 60 frames a second: 18 seconds, its title
screen cut. The front page's Keepfall card plays it until Play is pressed: the AV1 cut where
the browser plays AV1, else the H.264 one, and on a phone the small cut. Each is ffmpeg from
the H.264 drawing: cut at its keyframe at 1.85 s (`-c copy`), AV1 by SVT-AV1 (`-crf 45`), the
phone's at 854x480 and 30 frames a second (`-crf 30`). The poster is a frame of the siege
at 1280x720.

| File | Size | Shows | Where |
| --- | --- | --- | --- |
| `docs/site/landing/home/assets/can/keepfall-1080p.av1.mp4` | 4.17 MB | the siege, AV1, 1920x1080, 60 fps | front page, Play it here |
| `docs/site/landing/home/assets/can/keepfall-1080p.mp4` | 6.13 MB | the siege, H.264, 1920x1080, 60 fps | front page, Play it here |
| `docs/site/landing/home/assets/can/keepfall.mp4` | 1.02 MB | the siege, H.264, 854x480, 30 fps | front page, Play it here, on a phone |
| `docs/site/landing/home/assets/can/keepfall.jpg` | 141 kB | a frame of the siege, a wall falling | front page, Play it here |

## Made on 9 December 2026: the farm

Engine: `frost 0.0.1 r479`, release build, on an Apple silicon Mac. Four examples made for the
site (`docs/examples/farm-day`, `farm-ink`, `farm-camp`, `farm-woods`) from free models by
Quaternius and Kenney (CC0; `docs/guide/credits.md`, and a `.from.toml` note beside each
model). Each film is the example as it plays, with its own camera; one drawing at
1920x1080 makes every size.

| File | Size | Shows | Where | Made by |
| --- | --- | --- | --- | --- |
| `docs/media/showcase/demos/sky.mp4` | 630 kB | `docs/examples/farm-day/game.toml` steps 1 to 480 at 1920x1080 (as the game plays: its own camera) | Showcase, a card (docs/site/showcase.toml) | `scripts/site_films can-sky` |
| `docs/media/demos/sky.mp4` | 1.69 MB | `docs/examples/farm-day/game.toml` steps 1 to 480 at 1920x1080 (as the game plays: its own camera) | guide pages (`@@demo:` in docs/site/demos.toml) | `scripts/site_films can-sky` |
| `docs/media/showcase/demos/sky.webp` | 30 kB | `docs/examples/farm-day/game.toml` steps 1 to 480 at 1920x1080 (as the game plays: its own camera) | Showcase, a card (docs/site/showcase.toml) | `scripts/site_films can-sky` |
| `docs/media/demos/sky.webp` | 71 kB | `docs/examples/farm-day/game.toml` steps 1 to 480 at 1920x1080 (as the game plays: its own camera) | guide pages (`@@demo:` in docs/site/demos.toml) | `scripts/site_films can-sky` |
| `docs/media/showcase/demos/ink.mp4` | 610 kB | `docs/examples/farm-ink/game.toml` steps 1 to 480 at 1920x1080 (as the game plays: its own camera) | Showcase, a card (docs/site/showcase.toml) | `scripts/site_films can-outline` |
| `docs/media/showcase/demos/ink.webp` | 31 kB | `docs/examples/farm-ink/game.toml` steps 1 to 480 at 1920x1080 (as the game plays: its own camera) | Showcase, a card (docs/site/showcase.toml) | `scripts/site_films can-outline` |
| `docs/media/showcase/demos/camp.mp4` | 360 kB | `docs/examples/farm-camp/game.toml` steps 1 to 480 at 1920x1080 (as the game plays: its own camera) | Showcase, a card (docs/site/showcase.toml) | `scripts/site_films can-night` |
| `docs/media/showcase/demos/camp.webp` | 19 kB | `docs/examples/farm-camp/game.toml` steps 1 to 480 at 1920x1080 (as the game plays: its own camera) | Showcase, a card (docs/site/showcase.toml) | `scripts/site_films can-night` |
| `docs/media/showcase/demos/woods.mp4` | 453 kB | `docs/examples/farm-woods/game.toml` steps 1 to 480 at 1920x1080 (as the game plays: its own camera) | Showcase, a card (docs/site/showcase.toml) | `scripts/site_films can-woods` |
| `docs/media/showcase/demos/woods.webp` | 32 kB | `docs/examples/farm-woods/game.toml` steps 1 to 480 at 1920x1080 (as the game plays: its own camera) | Showcase, a card (docs/site/showcase.toml) | `scripts/site_films can-woods` |
| `docs/media/showcase/demos/hop.mp4` | 217 kB | `docs/examples/meadow-hop/game.toml` steps 1 to 480 at 1920x1080 (as the game plays: its own camera) | Showcase, a card (docs/site/showcase.toml) | `scripts/site_films can-hop` |
| `docs/media/showcase/demos/hop.webp` | 15 kB | `docs/examples/meadow-hop/game.toml` steps 1 to 480 at 1920x1080 (as the game plays: its own camera) | Showcase, a card (docs/site/showcase.toml) | `scripts/site_films can-hop` |

Meadow hop (`docs/examples/meadow-hop`) is the 2D one: Kenney's New Platformer Pack (CC0), its
source notes beside its pictures.

## Made on 8 December 2026

Engine: `frost 0.0.1 r473` (engine main `07dd5b93`), release build, on an Apple silicon Mac.

### Engine films and stills

| File | Size | Shows | Where | Made by |
| --- | --- | --- | --- | --- |
| `docs/site/landing/home/assets/can/embers.mp4` | 1.30 MB | `fixtures/embers/game.toml` steps 1 to 720 at 1920x1080 (hidden: panel, count, lives; no recorded input) | front page, What it can do | `scripts/site_films can-embers` |
| `docs/site/landing/home/assets/can/embers-1080p.mp4` | 3.29 MB | `fixtures/embers/game.toml` steps 1 to 720 at 1920x1080 (hidden: panel, count, lives; no recorded input) | front page, What it can do | `scripts/site_films can-embers` |
| `docs/site/landing/home/assets/can/embers.jpg` | 86 kB | `fixtures/embers/game.toml` steps 1 to 720 at 1920x1080 (hidden: panel, count, lives; no recorded input) | front page, What it can do | `scripts/site_films can-embers` |
| `docs/site/landing/home/assets/can/flint.mp4` | 390 kB | `fixtures/flint/game.toml` steps 60 to 300 at 1920x1080 (hidden: the HUD, the crosshair and the banner) | front page, Play it here; its still on the docs' Flint cards | `scripts/site_films can-flint` |
| `docs/site/landing/home/assets/can/flint-1080p.mp4` | 908 kB | `fixtures/flint/game.toml` steps 60 to 300 at 1920x1080 (hidden: the HUD, the crosshair and the banner) | front page, Play it here; its still on the docs' Flint cards | `scripts/site_films can-flint` |
| `docs/site/landing/home/assets/can/flint.jpg` | 47 kB | `fixtures/flint/game.toml` steps 60 to 300 at 1920x1080 (hidden: the HUD, the crosshair and the banner) | front page, Play it here; its still on the docs' Flint cards | `scripts/site_films can-flint` |
| `docs/site/landing/home/assets/can/play-pong.jpg` | 25 kB | `fixtures/pong/game.toml` step 720 at 1280x720 | the docs' card where it is played in the page (showcase) | `scripts/site_films play-pong` |
| `docs/site/landing/home/assets/can/play-platformer.jpg` | 65 kB | `fixtures/platformer/game.toml` step 2440 at 1280x720 | the docs' card where it is played in the page (showcase) | `scripts/site_films play-platformer` |
| `docs/site/landing/home/assets/can/play-arena.jpg` | 80 kB | `fixtures/arena/game.toml` step 1620 at 1280x720 | the docs' card where it is played in the page (showcase) | `scripts/site_films play-arena` |
| `docs/site/landing/home/assets/can/play-breaker.jpg` | 69 kB | `fixtures/breaker/game.toml` step 2120 at 1280x720 | the docs' card where it is played in the page (showcase) | `scripts/site_films play-breaker` |
| `docs/site/landing/home/assets/can/play-shooter.jpg` | 86 kB | `fixtures/shooter/game.toml` step 2120 at 1280x720 | the docs' card where it is played in the page (showcase) | `scripts/site_films play-shooter` |
| `docs/site/landing/home/assets/can/play-ballast.jpg` | 89 kB | `fixtures/ballast/game.toml` step 1160 at 1280x720 | the docs' card where it is played in the page (showcase) | `scripts/site_films play-ballast` |
| `docs/site/landing/home/assets/can/play-blank.jpg` | 23 kB | `fixtures/blank/game.toml` step 60 at 1280x720 | the docs' card where it is played in the page (showcase) | `scripts/site_films play-blank` |
| `docs/media/render/embers-aurora.webp` | 54 kB | `fixtures/embers/game.toml` steps 1 to 720 at 1920x1080 (hidden: panel, count, lives; no recorded input) | guide: 3D rendering | `scripts/site_films can-embers` |
| `docs/media/render/embers-bloom.webp` | 59 kB | `fixtures/embers/game.toml` steps 1 to 720 at 1920x1080 (hidden: panel, count, lives; no recorded input) | guide: 3D rendering | `scripts/site_films can-embers` |
| `docs/media/demos/ballast.mp4` | 272 kB | `fixtures/ballast/game.toml` steps 1001 to 1300 at 1280x720 (as the game plays) | guide pages (`@@demo:` in docs/site/demos.toml) | `scripts/site_films ballast` |
| `docs/media/demos/ballast.webp` | 39 kB | `fixtures/ballast/game.toml` steps 1001 to 1300 at 1280x720 (as the game plays) | guide pages (`@@demo:` in docs/site/demos.toml) | `scripts/site_films ballast` |
| `docs/media/demos/cinder.mp4` | 411 kB | `fixtures/platformer/game.toml` steps 2301 to 2600 at 1280x720 (as the game plays) | guide pages (`@@demo:` in docs/site/demos.toml) | `scripts/site_films cinder` |
| `docs/media/demos/cinder.webp` | 29 kB | `fixtures/platformer/game.toml` steps 2301 to 2600 at 1280x720 (as the game plays) | guide pages (`@@demo:` in docs/site/demos.toml) | `scripts/site_films cinder` |
| `docs/media/demos/motes.mp4` | 14 kB | `docs/examples/motes/game.toml` steps 1 to 240 at 960x540 (as the game plays) | guide pages (`@@demo:` in docs/site/demos.toml) | `scripts/site_films motes` |
| `docs/media/demos/motes.webp` | 2 kB | `docs/examples/motes/game.toml` steps 1 to 240 at 960x540 (as the game plays) | guide pages (`@@demo:` in docs/site/demos.toml) | `scripts/site_films motes` |
| `docs/media/perf/meshes.mp4` | 2.64 MB | `stress/meshes/game.toml` steps 1 to 300 at 1280x720 (as the game plays) | Performance page | `scripts/site_films stress-meshes` |
| `docs/media/perf/meshes.webp` | 127 kB | `stress/meshes/game.toml` steps 1 to 300 at 1280x720 (as the game plays) | Performance page | `scripts/site_films stress-meshes` |
| `docs/media/perf/bodies.mp4` | 1.56 MB | `stress/bodies/game.toml` steps 1 to 300 at 1280x720 (as the game plays) | Performance page | `scripts/site_films stress-bodies` |
| `docs/media/perf/bodies.webp` | 65 kB | `stress/bodies/game.toml` steps 1 to 300 at 1280x720 (as the game plays) | Performance page | `scripts/site_films stress-bodies` |
| `docs/media/perf/office.mp4` | 242 kB | `stress/office/game.toml` steps 1 to 300 at 1280x720 (as the game plays) | Performance page | `scripts/site_films stress-office` |
| `docs/media/perf/office.webp` | 29 kB | `stress/office/game.toml` steps 1 to 300 at 1280x720 (as the game plays) | Performance page | `scripts/site_films stress-office` |
| `docs/media/perf/game.mp4` | 2.11 MB | `stress/game/game.toml` steps 1 to 600 at 1280x720 (as the game plays) | Performance page | `scripts/site_films stress-game` |
| `docs/media/perf/game.webp` | 132 kB | `stress/game/game.toml` steps 1 to 600 at 1280x720 (as the game plays) | Performance page | `scripts/site_films stress-game` |
| `docs/media/perf/bunnymark.mp4` | 2.44 MB | `demos/bunnymark/game.toml` steps 1 to 360 at 1280x720 (as the game plays) | Performance page | `scripts/site_films bunnymark` |
| `docs/media/perf/bunnymark.webp` | 67 kB | `demos/bunnymark/game.toml` steps 1 to 360 at 1280x720 (as the game plays) | Performance page | `scripts/site_films bunnymark` |
| `docs/media/perf/pyramid.mp4` | 84 kB | `demos/pyramid/game.toml` steps 1 to 600 at 1280x720 (as the game plays) | Performance page | `scripts/site_films pyramid` |
| `docs/media/perf/pyramid.webp` | 14 kB | `demos/pyramid/game.toml` steps 1 to 600 at 1280x720 (as the game plays) | Performance page | `scripts/site_films pyramid` |

### Editor pictures

Taken again on 12 December 2026 for 0.5.0 (all but the two agents' pictures) with the editor
(coldwave-editor main, 6b7fc6455) carrying the 0.5.0 r517 release `frost`, built as the hidden
check build (`pnpm release:build --automation --hidden`, its own identifier and its own home
folder, so no window opens) and driven through its Tauri MCP bridge: the window's own picture
at its retina size (2880x1800), dark theme (and light for the start screen), with games made by
`frost new` from the templates in a neutral folder (`~/Games/`). JPEGs with `cjpeg -quality 80
-optimize -progressive`, WebP with `cwebp -q 82`. To remake one: open the same template, put the
editor in the state the row says, and take the window's picture through the bridge.

| File | Shows | Where |
| --- | --- | --- |
| `docs/editor/img/start-dark.webp`, `start-light.webp` | the start screen in the dark and the light theme (the page shows the one of its theme): Ballast left with Continue, four template games as cards, WebP | Editor: install, open |
| `docs/editor/img/window.jpg` | Ballast (`--template ballast`) open: Things, the game, the Inspector, the conversation, the timeline | Editor: index |
| `docs/editor/img/tour.jpg` | the same window, its nine regions numbered (badges drawn into the page before the shot) | Editor: tour |
| `docs/editor/img/scene.jpg` | Ballast's hero picked: outline and handles, its row in Things, its parts in the Inspector | Editor: scene |
| `docs/editor/img/scene-3d.jpg` | Embers (`--template embers`) in the Game view, the hero picked with its arrows, the view's corner and axes | Editor: scene |
| `docs/editor/img/play.jpg` | a run just recorded in Ballast: the card naming the test and its shot, over the transport and timeline | Editor: play |
| `docs/editor/img/code.jpg` | the Code view: Ballast's files by kind, main.luau, the live game and the conversation | Editor: code |
| `docs/editor/img/debug.jpg` | main.luau stopped at line 459 inside step 528: call path and values in the dock, the game beside it | Editor: debugging |
| `docs/editor/img/assets.jpg` | Assets in the dock, hero.png picked, what uses it in the Inspector | Editor: assets |
| `docs/editor/img/export.jpg` | the web export of Ballast: the checks before it leaves, the exported page running, the download sizes | Editor: export |
| `docs/editor/img/agents-trial.jpg` (from 9 December, r473: it needs a staged agent session) | an agent's change on trial in Party: before and after either side of the divider, Keep and Not this one | Editor: agents |
| `docs/editor/img/agents-copies.jpg` (from 9 December, r473, for the same reason) | two agents (Claude Code) each in a copy of Ballast: the Copies group with each copy's change and test, and the Landing log with a change held | Editor: agents |
| `docs/media/editor.png` | Ballast's hero picked, the window at 1366x647 | guide: concepts (protocol, runs, steps, things) |

### Kept as they were

- Scrap Riot and Caravan (`docs/media/plates/`, `docs/media/showcase/caravan-*`,
  `docs/media/showcase/scrap-riot-*`, `docs/media/showcase/demos/scrap-riot.*`,
  `docs/media/render/caravan-*`, `docs/media/caravan/`, `docs/media/demos/boss.*`,
  `docs/media/demos/touch.*`, `docs/media/reel/`, `home/assets/scrap-riot.*`,
  `home/assets/caravan.jpg`): the games' own footage, from their repositories; no claim on
  the site needs a newer capture.
- The front page's films of scenes made on r336 and earlier engines that are not in this
  repository (true films of what the engine drew): the hero, Frozen Horizon
  (`home/assets/moon.mp4`, `moon-poster.jpg`); the change, Tethys Run reloaded
  (`home/assets/change-a.mp4`, `change-b.mp4`, `change-poster.jpg`); and the tiles Night
  City, Tethys Run, the crowd, the market, the ranger, Murmur and Keep (`home/assets/can/`).
  The Showcase's Frozen Horizon (`docs/media/showcase/demos/horizon.*`) too.
- The live C# galaxy (`docs/site/live/swirl-cs/`, its `poster.png`, and
  `docs/media/showcase/demos/galaxy.webp`): its poster needs a `frost` built with C#.
- `docs/media/ecs/*.svg`: diagrams, not captures.


## What was there before (removed or replaced on 8 and 9 December 2026)

Every film and picture the site showed on 8 December came from the site as published on
1 December (r336 and earlier engines; the generator that drew most of them was lost with the
machine it was on, `docs/site/landing/README.md`). None says which revision drew it beyond
what its page said.

| File | What it showed | Made by | Today |
| --- | --- | --- | --- |
| `home/assets/can/crowd.*`, `market.*`, `hero.*` (the ranger) | rigged townspeople; a market at dusk; one character up close | a front-page scene, not in the repository | kept on the front page |
| `docs/media/perf/entities.*` | Stress: 12,000 shapes in a turning disc | the stress lab, r336 | removed: the scene is not in the repository |
| `docs/media/perf/bodies.*` | Stress: 2,500 Jolt bodies in a walled pit | the stress lab, r336 | replaced by `stress/bodies` |
| `docs/media/perf/lights.*` | Stress: 16 point lights throwing sparks | the stress lab, r336 | removed |
| `docs/media/perf/mitemark.*`, `murmur.*`, `keep.*` | Mitemark, Murmur, Keep | the stress lab, r336 | removed from the Performance page (Murmur and Keep stay on the front page) |
| `docs/media/demos/horizon.*`, `docs/media/render/frozen-horizon.webp` | Frozen Horizon | a scene not in the repository | the guide's 3D page now shows the Sky's day and Embers' bloom |
| `docs/media/demos/ballast.*`, `cinder.*`, `cinder-jump.*`, `cinder-ask.png`, `motes.*` | the templates' recorded runs, 960x540 | earlier engines (Cinder's session text says r289) | re-drawn at r473, 1280x720 |
| `docs/media/render/embers-aurora.webp` | Embers under its aurora | an earlier engine | re-drawn at r473 |
| `docs/editor/img/*` (but the start screen), `docs/media/editor.png` | the editor | editor builds of late November and 1 December | re-taken on 8 December |
| `home/assets/can/sky.*`, `docs/media/demos/sky.*`, `docs/media/showcase/demos/sky.*` | A day: `fixtures/sky`, a field of boxes, pillars and a house under the sky | `scripts/site_films can-sky`, `demo-sky`, r473 | replaced on 9 December by `docs/examples/farm-day` |
| `home/assets/can/outline.*` | Outlines: `fixtures/outline`, shapes and the engine's figure with lines round them | `scripts/site_films can-outline`, r473 | replaced on 9 December by `docs/examples/farm-ink` |
| `home/assets/can/night.*` | A camp at night: `fixtures/night`, two braziers of boxes and the engine's figure with a lamp | `scripts/site_films can-night`, r473 | replaced on 9 December by `docs/examples/farm-camp` |


## The docs home's picture of the editor (11 December 2026)

`docs/media/start/editor.webp` (960x600, 31 kB): `docs/editor/img/window.jpg` made smaller
for the docs home's card, `cwebp -q 82 -resize 960 0`.

## The first game's picture of a change (11 December 2026)

| File | Size | Shows | Where | Made by |
| --- | --- | --- | --- | --- |
| `docs/media/start/rally-diff.png` | 21 kB | the pong template's `rally` shot after `ball_speed = 700`: what changed in magenta over the frame in grey | Your first game, step 5 | `frost test --write` on a game made by `frost new` (r505), its `shots/rally.diff.png` |

## The front page's test (14 December 2026)

The pictures and films beside "A play session is your test" are the engine's own, from one
game: `frost new mygame` (the pong template) with `frost 0.5.0 r538` (debug build), a shot for
every step from 30 to 150 added to its `shots` list and taken with `frost test --write`; then
`ball_speed = 420` changed to `700` in `pong.luau` as Your first game does, `frost test` (the
output the page shows), and `frost test --write` again, which left beside each shot that
changed (steps 46 and after) the frame now (`sNNNN.new.png`) and what changed
(`sNNNN.diff.png`: the frame in grey, magenta where it differs). The films are
`frost run --headless --steps 200 --frames DIR --from 1 --to 200` of the game before and
after the change, steps 30 to 141, one frame a step (frame 141 of each is the same file,
byte for byte, as the kept shot and the `.new.png`). The page shows them cut at a line, as
the showcase's compare does; nothing is drawn over a frame.

| File | Size | Shows | Made by |
| --- | --- | --- | --- |
| `docs/site/landing/home/assets/test-was.webp` | 6 kB | step 141 as recorded, 960x540 | `cwebp -q 85` of the kept `shots/s0141.png` |
| `docs/site/landing/home/assets/test-now.webp` | 6 kB | step 141 with the ball at 700, 960x540 | `cwebp -q 85` of `shots/s0141.new.png` |
| `docs/site/landing/home/assets/test-diff.webp` | 2 kB | what changed at step 141, 480x270 | `cwebp -q 82 -resize 480 0` of `shots/s0141.diff.png` |
| `docs/site/landing/home/assets/test-was.mp4` | 50 kB | steps 30 to 141 as recorded, 960x540, 30 frames a second, 3.7 s, no sound | `ffmpeg -framerate 30 -i f%03d.png -c:v libx264 -preset veryslow -crf 24 -pix_fmt yuv420p -movflags +faststart -an -map_metadata -1` |
| `docs/site/landing/home/assets/test-now.mp4` | 59 kB | the same steps with the ball at 700 | the same |
