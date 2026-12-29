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

The Showcase's cards of an interface demonstration and of three large
scenes (docs/site/showcase.toml) show pictures and films taken outside this repository:
screenshots and recordings of the engine's own drawing, from games whose files are not all
in the repository, and three flights through third-party scenes drawn by 0.5 with work not
in 0.5, baked light and a floor that mirrors (credits in docs/guide/credits.md). Every film but
the street's opens with the engine's splash, so a film's poster and its card's clip are taken after it.
The film of 13 December: the bistro from the showreel's 1920x1080 film, its poster the
showreel's own (`showreel/`, with its README and CREDITS). Zero-Day's film
is the reworked one of 14 December, 1920x1080 with baked light and a floor that mirrors the
hall, its poster a still of the low aisle made with it (`zeroday/`). Each file here is a small
derivative made by `scripts/site_captures --captures DIR [ID]` from the capture its row names,
as the folder the maintainers keep the captures in names it (`path@WxH+X+Y` is a crop); the
captures themselves are not in the repository. To use a better capture, change its name in
the item's `make` and run the script for that item.

The street's film of 22 December (`showreel/coldwave-street-evening.mp4`) is one glide down the
street after sunset, 14 seconds at 1920x1080 and 60 frames a second, drawn by the 0.5.2 download
(r627) with `frost film` from the showreel's evening scene, its light baked: eight moments a
frame, with steady edges (`taa`) and reflections on the screen (`ssr`). It has no splash and no
sound. The front page plays twelve seconds of it by itself (`loop` in docs/site/showcase.toml).

The four earlier places, of 17 December (`armada`, `otheryn`, `vaura-cut`, `sennarow`), are films the engine drew offline, every frame, with frost r571 (3840x2160; Sennarow 2560x1440),
kept near-lossless by the maintainers; their posters are 4K stills of the same scenes. The films
have no sound. The scenes are not in the repository.

On 18 December all four were drawn again
at 1920x1080 with frost r571, because small lights flickered as the camera flew and the people
stood still. Each film frame is now the average of eight pictures the engine drew within that
sixtieth of a second, each looking a part of a pixel aside (in `otheryn` the whole scene moves
on between the eight; in the others the camera does), averaged in linear light with ffmpeg and
nothing else. The standing figures of `otheryn`, `sennarow` and `vaura-cut` now move, by a vertex
shader each. Measured as the share of pixels that go bright, dark, bright over three frames, in
the middle of the picture, summed over one second in every four: `otheryn` 8.8 before and 5.4
after, `sennarow` 19.9 and 12.6, `vaura-cut` 4.3 and 3.2, `armada` 4.5 and 3.7. The front page's film was cut again from these.

Since 22 December the Showcase's armada is a cut of that film, its opening and its gate (18
seconds, a dissolve between them), without the pass of ice, whose rocks show their facets. The
Showcase's Sennarow is a cut too, 14.8 seconds of the 35: the waterfall and the river (8.4 to 17.2 s), a
dissolve of one second, and the lantern house (28 s to the end), without the crowns near the
camera it opens on and the trees on the hill between, whose leaves show their cards.

| File | Size | Shows | Made from |
| --- | --- | --- | --- |
| `docs/media/showcase/new/armada.webp` | 79 kB | The armada: 1440 wide | `armada/poster.png` |
| `docs/media/showcase/new/armada-whole.mp4` | 1,294 kB | The armada: 960 wide, whole, for the card and for phones | `launch/x/post-052/armada-cut.mp4` |
| `docs/media/showcase/new/armada-1080p.mp4` | 5,871 kB | The armada: 1920 wide, whole (no sound) | `launch/x/post-052/armada-cut.mp4` |
| `docs/media/showcase/new/otheryn.webp` | 134 kB | Last rain at Otheryn: 1440 wide | `darkcity/poster.png` |
| `docs/media/showcase/new/otheryn-whole.mp4` | 7,383 kB | Last rain at Otheryn: 960 wide, whole, for the card and for phones | `darkcity/film-master.mp4` |
| `docs/media/showcase/new/otheryn-1080p.mp4` | 20,408 kB | Last rain at Otheryn: 1920 wide, whole | `darkcity/film-master.mp4` |
| `docs/media/showcase/new/vaura-cut.webp` | 112 kB | Vaura Cut: 1440 wide | `crater/poster.png` |
| `docs/media/showcase/new/vaura-cut-whole.mp4` | 2,318 kB | Vaura Cut: 960 wide, whole, for the card and for phones | `crater/film-master.mp4` |
| `docs/media/showcase/new/vaura-cut-1080p.mp4` | 8,590 kB | Vaura Cut: 1920 wide, whole | `crater/film-master.mp4` |
| `docs/media/showcase/new/sennarow.webp` | 223 kB | Sennarow: 1440 wide | `treecity/poster.png` |
| `docs/media/showcase/new/sennarow-whole.mp4` | 1,787 kB | Sennarow: 960 wide, whole, for the card and for phones | `release-053/site-pictures/sennarow-cut.mp4` |
| `docs/media/showcase/new/sennarow-1080p.mp4` | 6,441 kB | Sennarow: 1920 wide, whole (no sound) | `release-053/site-pictures/sennarow-cut.mp4` |
| `docs/media/showcase/new/box-look-1-before.webp` | 17 kB | The box look: 1280 wide | `uilook-shots/before-shop.png` |
| `docs/media/showcase/new/box-look-1-after.webp` | 24 kB | The box look: 1280 wide | `uilook-shots/after-shop.png` |
| `docs/media/showcase/new/box-look-2-before.webp` | 7 kB | The box look: 1280 wide | `uilook-shots/before-title-settings-open.png` |
| `docs/media/showcase/new/box-look-2-after.webp` | 12 kB | The box look: 1280 wide | `uilook-shots/after-title-settings-open.png` |
| `docs/media/showcase/new/box-look-3-before.webp` | 9 kB | The box look: 1280 wide | `uilook-shots/before-title.png` |
| `docs/media/showcase/new/box-look-3-after.webp` | 13 kB | The box look: 1280 wide | `uilook-shots/after-title.png` |
| `docs/media/showcase/new/box-look-4-before.webp` | 12 kB | The box look: 1280 wide | `uilook-shots/before-hud.png` |
| `docs/media/showcase/new/box-look-4-after.webp` | 15 kB | The box look: 1280 wide | `uilook-shots/after-hud.png` |
| `docs/media/showcase/new/box-look-cards.webp` | 20 kB | The box look, an inventory: 960 wide | `uilook-shots/uilook-2x-cards.png` |
| `docs/media/showcase/new/box-look-cards-large.webp` | 33 kB | The box look, an inventory: 1920 wide | `uilook-shots/uilook-2x-cards.png` |
| `docs/media/showcase/new/bistro-interior.webp` | 70 kB | The bistro, inside: 960 wide | `showreel/coldwave-bistro-poster.png` |
| `docs/media/showcase/new/bistro-interior.mp4` | 465 kB | The bistro, inside: 640 wide, 8 s from 2 s | `showreel/coldwave-bistro.mp4` |
| `docs/media/showcase/new/bistro-interior-720p.mp4` | 4,675 kB | The bistro, inside: 1280 wide, whole (no sound) | `showreel/coldwave-bistro.mp4` |
| `docs/media/showcase/new/bistro-exterior.webp` | 112 kB | The bistro's street: 1440 wide, the frame at 2 s | `showreel/coldwave-street-evening.mp4` |
| `docs/media/showcase/new/bistro-exterior-whole.mp4` | 1,676 kB | The bistro's street: 960 wide, whole, for the card and for phones | `showreel/coldwave-street-evening.mp4` |
| `docs/media/showcase/new/bistro-exterior-1080p.mp4` | 4,542 kB | The bistro's street: 1920 wide, whole (no sound) | `showreel/coldwave-street-evening.mp4` |
| `docs/media/showcase/new/bistro-exterior-loop.webp` | 96 kB | The bistro's street: 1280 wide, the frame at 2 s, for the front page | `showreel/coldwave-street-evening.mp4` |
| `docs/media/showcase/new/bistro-exterior-loop.mp4` | 1,734 kB | The bistro's street: 1280 wide, 12 s from 2 s, for the front page | `showreel/coldwave-street-evening.mp4` |
| `docs/media/showcase/new/bistro-exterior-loop-phone.mp4` | 998 kB | The bistro's street: 854 wide, 12 s from 2 s, for the front page on a phone | `showreel/coldwave-street-evening.mp4` |
| `docs/media/showcase/new/zero-day.webp` | 26 kB | Zero-Day: 960 wide | `zeroday/coldwave-zeroday-poster.png` |
| `docs/media/showcase/new/zero-day.mp4` | 214 kB | Zero-Day: 640 wide, 8 s from 2 s | `zeroday/coldwave-zeroday.mp4` |
| `docs/media/showcase/new/zero-day-720p.mp4` | 3,861 kB | Zero-Day: 1280 wide, whole (no sound) | `zeroday/coldwave-zeroday.mp4` |

## The front page's film (22 December 2026)

Cut from the four earlier places' films, which the engine drew frame by frame, not in real
time: Vaura Cut to its station, the armada's opening, Sennarow, the terrace of Last rain at
Otheryn, and the armada's gate. The film of 17 December also had the armada's pass through the
ice and The river of bells: their rocks and leaves show their facets at full size, so this one
leaves them out, and two seconds of Sennarow whose trees look flat beside the rest. 54 seconds,
no sound; its poster is the loop's first picture.

What the page plays by itself is a loop of twelve seconds, three of each place, cut from the
same films without the titles: the armada's gate from 22 s, Sennarow from 29.4 s, the terrace
from 30.6 s and Vaura Cut from 13.4 s, 3.4 s of each. Each crosses into the next over 0.4 s,
the last into the first.

| File | Size | Shows | Where |
| --- | --- | --- | --- |
| `docs/site/landing/home/assets/can/four-places-1080p.mp4` | 19.45 MB | the film, 1920x1080, 60 fps | front page, when pressed |
| `docs/site/landing/home/assets/can/four-places.mp4` | 8.40 MB | the film, 1280x720, 30 fps | front page, when pressed on a phone |
| `docs/site/landing/home/assets/can/four-places-loop.mp4` | 1.95 MB | the loop, 1280x720, 30 fps | front page |
| `docs/site/landing/home/assets/can/four-places-loop-phone.mp4` | 947 kB | the loop, 854x480, 30 fps | front page, on a phone |
| `docs/site/landing/home/assets/can/four-places.jpg` | 107 kB | the loop's first picture, 1280x720 | front page |

## The last note (24 December 2026)

A puppet film of 33 seconds for Christmas, 1920x1080 and 24 pictures a second with sound, which the
engine drew frame by frame, not in real time (`frost film`, eight moments a picture). Its scene is
not in this repository: the maintainers keep it, and the film near-lossless. One script of theirs
makes the five files below from a cut of the film with ffmpeg and writes their sizes here.

What the pages play by themselves is a loop of twelve seconds without sound, from 13.3 s to 25.3 s
of the film, which begins at 16 s, the poster's picture, and goes round. When pressed, the whole
film opens muted, with its sound button.

| File | Size | Shows | Where |
| --- | --- | --- | --- |
| `docs/site/landing/home/assets/can/lastnote.mp4` | 2.28 MB | the loop, 1280x720, 24 fps | front page, New in the release and behind the closing install lines; the Showcase |
| `docs/site/landing/home/assets/can/lastnote-phone.mp4` | 848 kB | the loop, 854x480, 24 fps | front page, New in the release, on a phone |
| `docs/site/landing/home/assets/can/lastnote-1080p.mp4` | 19.93 MB | the film with sound, 1920x1080, 24 fps | front page, New in the release, when pressed; the Showcase |
| `docs/site/landing/home/assets/can/lastnote-720p.mp4` | 8.01 MB | the film with sound, 1280x720, 24 fps | the same, when pressed on a phone |
| `docs/site/landing/home/assets/can/lastnote.jpg` | 93 kB | the loop's first picture, 1280x720 | front page, New in the release; the Showcase |

## Made on 9 December 2026: the farm

Engine: `frost 0.0.1 r479`, release build, on an Apple silicon Mac. An example made for the
site (`docs/examples/farm-day`) from free models by Quaternius (CC0; `docs/guide/credits.md`,
and a `.from.toml` note beside each model). The film is the example as it plays, with its own
camera.

| File | Size | Shows | Where | Made by |
| --- | --- | --- | --- | --- |
| `docs/media/demos/sky.mp4` | 1.69 MB | `docs/examples/farm-day/game.toml` steps 1 to 480 at 1920x1080 (as the game plays: its own camera) | guide pages (`@@demo:` in docs/site/demos.toml) | `scripts/site_films can-sky` |
| `docs/media/demos/sky.webp` | 71 kB | `docs/examples/farm-day/game.toml` steps 1 to 480 at 1920x1080 (as the game plays: its own camera) | guide pages (`@@demo:` in docs/site/demos.toml) | `scripts/site_films can-sky` |

## Made on 8 December 2026

Engine: `frost 0.0.1 r473` (engine main `07dd5b93`), release build, on an Apple silicon Mac.

### Engine films and stills

| File | Size | Shows | Where | Made by |
| --- | --- | --- | --- | --- |
| `docs/site/landing/home/assets/can/marsh.mp4` | 2.28 MB | The marsh before sunrise as a loop of 14 s, 1280x720, 30 fps: its end dissolves into the walk before its first picture | the Showcase | `docs/site/films/marsh/loop.py`, by `frost 0.5.2 r639`, a build after 0.5.2 (docs/site/films/marsh/NOTES.md) |
| `docs/site/landing/home/assets/can/marsh-phone.mp4` | 804 kB | the same loop, 854x480, 30 fps | not shown since 24 December 2026 | `docs/site/films/marsh/loop.py --width 854 --crf 27` |
| `docs/site/landing/home/assets/can/marsh-1080p.mp4` | 17.06 MB | `docs/site/films/marsh/game.toml` steps 9 to 849 at 1920x1080 from the cameras of `docs/site/films/marsh/cameras.toml` (no recorded input), by `frost 0.5.2 r639`, a build after 0.5.2 | the Showcase, when pressed | `scripts/site_films marsh`, here in fourteen runs of 60 pictures (docs/site/films/marsh/NOTES.md) |
| `docs/site/landing/home/assets/can/marsh.jpg` | 133 kB | the loop's first picture, 1280x720 | the Showcase | `docs/site/films/marsh/loop.py --poster` |
| `docs/site/landing/home/assets/can/hall.mp4` | 1.91 MB | The drowned hall as a loop of 12 s, 1280x720, 30 fps | front page, Made with it; the Showcase | `docs/site/films/hall/loop.py`, by `frost 0.5.2 r639`, a build after 0.5.2 (docs/site/films/hall/NOTES.md) |
| `docs/site/landing/home/assets/can/hall-phone.mp4` | 725 kB | the same loop, 854x480, 30 fps | front page, Made with it, on a phone | `docs/site/films/hall/loop.py --width 854 --crf 27` |
| `docs/site/landing/home/assets/can/hall-upright.mp4` | 1.15 MB | twelve seconds of the 1080p film below as a loop, the middle of its picture at full height, 608x1080, 30 fps | front page, behind the headline, on a phone held upright | `docs/site/films/hall/upright.sh OUT` |
| `docs/site/landing/home/assets/can/hall-1080p.mp4` | 9.68 MB | `docs/site/films/hall/game.toml` steps 10 to 960 at 1920x1080 from the cameras of `docs/site/films/hall/cameras.toml` (no recorded input), by `frost 0.5.2 r639`, a build after 0.5.2 | front page, Made with it, when pressed; the Showcase | `scripts/site_films hall`, here in sixteen runs of 60 pictures (docs/site/films/hall/NOTES.md) |
| `docs/site/landing/home/assets/can/hall.jpg` | 97 kB | the loop's first picture, 1280x720 | front page, Made with it; the Showcase | `docs/site/films/hall/loop.py --poster` |
| `docs/site/landing/home/assets/can/halt.mp4` | 2.22 MB | The snow halt as a loop of 12 s, 1280x720, 30 fps: the standing train dissolves into the empty line | front page, Made with it; the Showcase | `docs/site/films/halt/loop.py`, by `frost 0.5.2 r639`, a build after 0.5.2 (docs/site/films/halt/NOTES.md) |
| `docs/site/landing/home/assets/can/halt-phone.mp4` | 833 kB | the same loop, 854x480, 30 fps | front page, Made with it, on a phone | `docs/site/films/halt/loop.py --width 854` |
| `docs/site/landing/home/assets/can/halt-1080p.mp4` | 19.59 MB | `docs/site/films/halt/game.toml` steps 13 to 972 at 1920x1080 from the cameras of `docs/site/films/halt/cameras.toml` (no recorded input), by `frost 0.5.2 r639`, a build after 0.5.2 | front page, Made with it, when pressed; the Showcase | `scripts/site_films halt`, here in 27 runs of 36 pictures, then `docs/site/films/halt/unweave.py` (docs/site/films/halt/NOTES.md) |
| `docs/site/landing/home/assets/can/halt.jpg` | 138 kB | the loop's first picture, 1280x720 | front page, Made with it; the Showcase | `docs/site/films/halt/loop.py --poster` |
| `docs/site/landing/home/assets/moon.mp4` | 1.53 MB | Frozen Horizon, `docs/site/films/horizon/game.toml` steps 0 to 1440 at 3840x2160 (no recorded input), eight moments a frame and half the shutter: a loop of 24 s, here 1280x720, 30 fps | the top of the front page | `docs/site/films/horizon/film.py`, by `frost 0.5.2 r639`, a build after 0.5.2 (docs/site/films/horizon/NOTES.md) |
| `docs/site/landing/home/assets/moon-poster.jpg` | 105 kB | the loop's first picture, 1280x720 | the top of the front page | `docs/site/films/horizon/film.py`, of the same pictures |
| `docs/site/landing/home/assets/can/fromtext.mp4` | 2.13 MB | `docs/site/films/fromtext/game.toml` steps 238 to 398 and 612 to 1172 at 1920x1080, sixteen moments a frame and half the shutter, from the cuts of `docs/site/films/fromtext/loop.toml` (no recorded input), by `frost 0.5.2 r642` | front page, Models; the Showcase | `scripts/site_films fromtext-loop` |
| `docs/site/landing/home/assets/can/fromtext-phone.mp4` | 0.86 MB | `docs/site/films/fromtext/game.toml` steps 238 to 398 and 612 to 1172 at 1920x1080, sixteen moments a frame and half the shutter, from the cuts of `docs/site/films/fromtext/loop.toml` (no recorded input), by `frost 0.5.2 r642` | front page, Models, on a phone | `scripts/site_films fromtext-loop` |
| `docs/site/landing/home/assets/can/fromtext-1080p.mp4` | 9.66 MB | `docs/site/films/fromtext/game.toml` steps 0 to 1800 at 1920x1080, sixteen moments a frame and half the shutter, from the cuts of `docs/site/films/fromtext/cameras.toml` (no recorded input), by `frost 0.5.2 r642` | front page, Models; the Showcase | `scripts/site_films fromtext` |
| `docs/site/landing/home/assets/can/fromtext.jpg` | 149 kB | `docs/site/films/fromtext/game.toml` steps 0 to 1800 at 1920x1080, sixteen moments a frame and half the shutter, from the cuts of `docs/site/films/fromtext/cameras.toml` (no recorded input), by `frost 0.5.2 r642` | front page, Models; the Showcase | `scripts/site_films fromtext` |
| `docs/site/landing/home/assets/can/flint.jpg` | 47 kB | `fixtures/flint/game.toml` steps 60 to 300 at 1920x1080 (hidden: the HUD, the crosshair and the banner) | the first-person walk, on the card where Flint is played | `scripts/site_films can-flint` |
| `docs/site/landing/home/assets/can/play-pong.jpg` | 25 kB | `fixtures/pong/game.toml` step 720 at 1280x720 | the docs' card where it is played in the page (showcase) | `scripts/site_films play-pong` |
| `docs/site/landing/home/assets/can/play-platformer.mp4` | 1.12 MB | `fixtures/platformer/game.toml` steps 2250 to 2970 at 1920x1080 (as the game plays), 60 fps, by the 0.5.2 download (r627) | front page, on the card where Cinder is played, on a phone | `scripts/site_films play-platformer` |
| `docs/site/landing/home/assets/can/play-platformer-1080p.mp4` | 1.94 MB | the same, 1920 wide | front page, on the card where Cinder is played | `scripts/site_films play-platformer` |
| `docs/site/landing/home/assets/can/play-platformer.jpg` | 63 kB | the same, its first frame | front page, the docs home and the Showcase, on the card where Cinder is played | `scripts/site_films play-platformer` |
| `docs/site/landing/home/assets/can/play-arena.jpg` | 80 kB | `fixtures/arena/game.toml` step 1620 at 1280x720 | the docs' card where it is played in the page (showcase) | `scripts/site_films play-arena` |
| `docs/site/landing/home/assets/can/play-breaker.jpg` | 69 kB | `fixtures/breaker/game.toml` step 2120 at 1280x720 | the docs' card where it is played in the page (showcase) | `scripts/site_films play-breaker` |
| `docs/site/landing/home/assets/can/play-shooter.jpg` | 86 kB | `fixtures/shooter/game.toml` step 2120 at 1280x720 | the docs' card where it is played in the page (showcase) | `scripts/site_films play-shooter` |
| `docs/site/landing/home/assets/can/play-ballast.jpg` | 89 kB | `fixtures/ballast/game.toml` step 1160 at 1280x720 | the docs' card where it is played in the page (showcase) | `scripts/site_films play-ballast` |
| `docs/site/landing/home/assets/can/play-blank.jpg` | 23 kB | `fixtures/blank/game.toml` step 60 at 1280x720 | the docs' card where it is played in the page (showcase) | `scripts/site_films play-blank` |
| `docs/media/render/grown-meadow.webp` | 161 kB | `fixtures/sward/game.toml`, step 420, 1920x1080, scaled to 1600x900 (engine 0.5.4 r791) | guide: what is new in 0.5.5 | `frost run --headless --steps 420 --size 1920x1080 --shot meadow.png fixtures/sward/game.toml`, `cwebp -q 74 -resize 1600 900` |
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

- Scrap Riot and Caravan (`docs/media/plates/`, `docs/media/showcase/caravan-dawn.webp`,
  `docs/media/showcase/scrap-riot-*`,
  `docs/media/render/caravan-*`, `docs/media/caravan/`, `docs/media/demos/boss.*`,
  `docs/media/demos/touch.*`, `docs/media/reel/`, `home/assets/scrap-riot.*`,
  `home/assets/caravan.jpg`): the games' own footage, from their repositories; no claim on
  the site needs a newer capture.
- `docs/media/showcase/demos/horizon.webp`, in the blog: a still of the first Frozen Horizon, a
  scene made on r336 or an earlier engine that is not in this repository. The front page's film
  was made anew on 22 December, with a ring that is round (its rows above).
- The live C# galaxy (`docs/site/live/swirl-cs/`, its `poster.png`, and
  `docs/media/showcase/demos/galaxy.webp`): its poster needs a `frost` built with C#.
- `docs/media/ecs/*.svg`: diagrams, not captures.


## Taken off on 22 December 2026

The bar for the front page and the first row of the Showcase: seen 1920 wide, never as a
thumbnail, a film or a picture shows no facets, no jagged cut-out leaves and no bare
untextured surface. Below it, and off the Showcase (git keeps the files): The valley at dusk
and The meadow, faceted trees and bushes; the farm's films (A day, Ink, A camp at night, The
wood), a low-poly kit on flat ground; Caravan's stills as a card of their own, a ruin that hangs
in the air; the mannequin, a grey figure on an empty floor. Meadow hop, a 640-wide film, left
with its group. Night City (flat windows on black boxes) and Murmur (a dark smear on the sky)
left with the numbers of an earlier build that are burnt into them. Keepfall's film left the
front page, where Cinder is played instead.
Tethys Run's film of an agent's change left both pages: the game's source is not kept, so nobody
could make that proof again; Cinder's took its place. Pong's films beside "A play session is your
test", the plainest picture on the front page, gave way to the Lamplighter's.

Then the whole Showcase was held to it, card by card, and these left it: The river of bells
(leaves cut from flat pictures, jagged near the camera), Kestle (a ball for a tree on a flat
floor), Keep (blocks on a bare plain), Caravan's film and its gate (flat slabs behind the stone
giant; it comes back with footage of its new pass, and its words and source stay), the play
cards of Embers, Flint and Keepfall, Flint's front end and Frosted glass (bare 3D behind the
interface), Solwarden (a ring of flat pieces, a ship of boxes), and the two comparisons, the
held pistol and smoother edges. Sennarow's film lost its first eight seconds and its middle, and
the docs home plays Cinder where it played Flint, a bare range. Frozen Horizon left with
its group and stays the front page's hero. The Head Press's card shows the film the guides show
(`docs/media/demos/boss.*`, 960 wide) in place of a 640-wide copy of it.

## What was there before (removed or replaced on 8 and 9 December 2026)

Every film and picture the site showed on 8 December came from the site as published on
1 December (r336 and earlier engines; the generator that drew most of them was lost with the
machine it was on, `docs/site/landing/README.md`). None says which revision drew it beyond
what its page said.

| File | What it showed | Made by | Today |
| --- | --- | --- | --- |
| `home/assets/can/crowd.*`, `market.*`, `hero.*` (the ranger) | rigged townspeople; a market at dusk; one character up close | a front-page scene, not in the repository | removed |
| `docs/media/perf/entities.*` | Stress: 12,000 shapes in a turning disc | the stress lab, r336 | removed: the scene is not in the repository |
| `docs/media/perf/bodies.*` | Stress: 2,500 Jolt bodies in a walled pit | the stress lab, r336 | replaced by `stress/bodies` |
| `docs/media/perf/lights.*` | Stress: 16 point lights throwing sparks | the stress lab, r336 | removed |
| `docs/media/perf/mitemark.*`, `murmur.*`, `keep.*` | Mitemark, Murmur, Keep | the stress lab, r336 | removed from the Performance page; Murmur and Keep off the site on 22 December |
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

## The front page's test (22 December 2026)

The films and the picture beside "A play session is your test", and the Showcase's "The Last
Lamplighter, after one change", are the engine's own, from the `shooter` template as the 0.5.2
download (r627) makes it. Anyone can repeat it:

```sh
frost new mygame --template shooter
# mygame/main.luau, line 495: the last number, the speed of the last fight's rings, 38, is now 76
frost test mygame
frost test --write mygame
```

The first test fails, and its answer is the one the page shows: `at step 2881
e3.21.Transform.x is 232.0 and was 233.0 (57 more values differ there); last written by script
main.luau:49 in place, called from main.luau:565 in move_orbs, called from main.luau:946 in
step`. `e3.21` is one of the twelve orbs of the first ring, which leaves the red eye at that
step, 48 seconds into the run. The second leaves beside each kept picture that changed what
changed in it; the page shows `mygame/shots/dusk-1.diff.png`, of step 2962. With the faster ring
an orb hits the lamplighter at step 2936 and he has four hearts left; as recorded he has five
until after the films end. The films are `scripts/site_films test-was test-now`: steps 2821 to
2938 at half speed, as recorded and from a copy with that number changed. The page shows them
cut at a line, as the showcase's compare does; nothing is drawn over a frame.

| File | Size | Shows | Made by |
| --- | --- | --- | --- |
| `docs/site/landing/home/assets/lamplighter-was.mp4` | 394 kB | as recorded, 1280x720, 60 frames a second, 3.9 s, no sound | `scripts/site_films test-was` |
| `docs/site/landing/home/assets/lamplighter-now.mp4` | 407 kB | the same steps with the rings at 76 | `scripts/site_films test-now` |
| `docs/site/landing/home/assets/lamplighter-was.webp` | 31 kB | the first film's last frame, step 2938 | `scripts/site_films test-was` |
| `docs/site/landing/home/assets/lamplighter-now.webp` | 36 kB | the second film's last frame, step 2938 | `scripts/site_films test-now` |
| `docs/site/landing/home/assets/lamplighter-diff.webp` | 21 kB | what changed at step 2962, 960x540 | `cwebp -lossless` of `mygame/shots/dusk-1.diff.png` |

## The front page's change (22 December 2026)

The two films of "Ask for a change", and the Showcase's "Cinder, after one line", are the
`platformer` template as the 0.5.2 download (r627) makes it, before and after one line more in
its script. Anyone can repeat it:

```sh
frost new cinder --template platformer
cd cinder
frost test game.toml
# main.luau, after line 389 (`lantern.lit = true`), one line more:
#   set(find("sky"), "Sprite", "tint", 0xff5a48)
frost test game.toml
```

The first test answers `ok: 3509 steps to run checksum a1c8d2c55f03d320, 3 shots the same`. The
second answers `FAILED: at step 267 sky.Sprite.tint is 16734792 and was 16777215; last written
by script main.luau:390 in play, called from main.luau:620 in turn, called from main.luau:676 in
step`: 16777215 is white, no tint, and 16734792 is `0xff5a48`. The films are `scripts/site_films
change-was change-now`: steps 130 to 480 of the recorded run, as recorded and from a copy with
that line. The page plays both from the same step, the left half of one and the right half of the
other.

| File | Size | Shows | Made by |
| --- | --- | --- | --- |
| `docs/site/landing/home/assets/cinder-was.mp4` | 516 kB | as recorded, 1280x720, 60 frames a second, 5.8 s, no sound | `scripts/site_films change-was` |
| `docs/site/landing/home/assets/cinder-now.mp4` | 519 kB | the same steps with the new line | `scripts/site_films change-now` |
| `docs/site/landing/home/assets/cinder-was.jpg` | 60 kB | the films' first frame, step 130 | `scripts/site_films change-was` |

## Models as text (29 December 2026)

The lantern of `docs/guide/guides/models-as-text.md`, all of it from one file,
`docs/site/films/lantern/art/lantern.shape.toml`. The pictures are stills of `frost run --shot`
at 2880x2160 with 0.5.4 (r757), made 960x720 by ffmpeg and WebP by cwebp. The edges of
triangles are read out of the cooked file and drawn by the engine as thin rods. The two drawings
are worked out, not drawn by eye: the grid by the engine's method on the lantern's own corner
post, the file's parts by its byte counts.

```sh
cd docs/site/films/lantern
FROST_CACHE=/tmp/lantern python3 -I plates.py FROST OUT   # the pictures, and the numbers of the page
python3 -I drawings.py OUT                                # grid.svg, pack.svg
cwebp -q 82 -m 6 OUT/text.png -o lantern-text.webp        # 72 for levels, 70 for drawn
```

| File | Size | Shows | Made by |
| --- | --- | --- | --- |
| `docs/media/shapes/lantern-text.webp` | 7 kB | the lantern | `plates.py` |
| `docs/media/shapes/lantern-parts.webp` | 6 kB | its eight solids, each cooked alone and set apart | `plates.py` |
| `docs/media/shapes/lantern-joined.webp` | 7 kB | the whole shape without its paint | `plates.py` |
| `docs/media/shapes/lantern-grid.svg` | 13 kB | drawing: one corner post on the grid of `detail` | `drawings.py` |
| `docs/media/shapes/lantern-triangles.webp` | 36 kB | the 2,400 triangles of the cooked file | `plates.py` |
| `docs/media/shapes/lantern-corners.webp` | 16 kB | the way its surface faces, and its paint, with no light | `plates.py` |
| `docs/media/shapes/lantern-levels.webp` | 43 kB | its three levels: 2,400, 1,200 and 600 triangles | `plates.py` |
| `docs/media/shapes/lantern-pack.svg` | 3 kB | drawing: the cooked file's 99,536 bytes, to scale | `drawings.py` |
| `docs/media/shapes/lantern-drawn.webp` | 35 kB | on the set of the film "Made from text" (`docs/site/films/fromtext`, scans in its CREDITS.md), lit by a light at its flame | `plates.py` |
| `docs/media/shapes/lantern-change.webp` | 11 kB | before and after the page's one changed line | `plates.py` |
| `docs/media/shapes/lantern-bones.webp` | 13 kB | at rest, and its bone turned 22 degrees | `plates.py` |
