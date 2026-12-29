# A game on a phone: `frost export ios` and `frost export android`

Put your game on an iPhone or an Android phone: make it right for a touch screen, export
it, play it on a simulator, an emulator or your own phone, and build what the stores take.

A game goes to a phone as `frost_player`, the same program it ships as on a desktop and on
the web, with the game's files beside it. The game is not changed for a phone:

- The same input comes to the same checksum on an iPhone, on Android, on a desktop and in
  a browser.
- A finger is the pointer (`MouseLeft`) and fills the finger slots of `[input] fingers`
  (`frost reference`, the project file's `[input]`).

::: assumes
A game that plays on your desktop ([Your first game](first-game.md)); for an iPhone, Xcode; for Android, its SDK.
:::

## On this page

- [Making a game for a phone](#making-a-game-for-a-phone): one line, and the settings that
  change what it gives.
- [On a phone](#on-a-phone): the screen, the notch, turning, going away and back, icons,
  touch controls, memory.
- [Made with Coldwave](#made-with-coldwave): the splash, and how to turn it off.
- [iOS](#ios) and [Android](#android): the export commands, what the stores ask of the
  app, Back, your own phone.
- [Crash symbols](#crash-symbols), [sizes](#sizes) and [tests](#tests).
- [Privacy and ratings](#privacy-and-ratings-what-the-engine-answers) and
  [what only the developer can do](#what-only-the-developer-can-do-a-real-phone-and-a-store):
  the stores.
- [Saves and backup](#saves-and-backup) and [what is not done yet](#not-done-yet).

## What the download carries

- A downloaded `frost` copies the phone players that came with it and compiles nothing:
  `players/ios-sim`, `ios`, `android`, and each again with 3D physics, as
  `scripts/release` builds them.
- Xcode is still needed for the app's catalog and the SDK's version, and the Android SDK
  and NDK for the apk and the symbols.
- A `frost` built in a checkout builds the player there with the `ship` profile, as
  `frost export web` does.
- The six phone players, each with its symbol table (which the export keeps beside the
  app and strips from it), make the download 65.6 MB larger, 25.8 MB packed with gzip
  (measured 6 Dec 2026, macOS arm64, before the first release; not taken again since).

## The web, and C# on it

The web is `frost export web` (`docs/web-page.md`). A game in C# has .NET's runtime beside
the player there, and none when every script is marked `[FusionCompile]`: one Fusion
module.

A page starts on what the game's first scene draws and plays. The pictures and sounds it
does not need, each over 32 KB, are written beside the pack and named in `game/later.toml`; the page fetches
them while the game plays, and until one arrives the game draws or plays it as nothing,
with one line in the console. No recording plays differently for it
(`docs/design/web-loading.md`). `frost export web --verbose` says how many files that is
and their size.

On the web a game's C# scripts are compiled ahead of time when .NET's tools for
WebAssembly are on the machine, and interpreted when they are not; the export says which
in one sentence. On a desktop and a phone a game's C# is always compiled ahead of time
(Native AOT), with no such tools.

| Option | Does |
| --- | --- |
| `--fetch` | Gets .NET's tools for WebAssembly once, into frost's cache |
| `FROST_CSHARP_AOT=0` | Keeps the interpreter (`docs/web-page.md`, Compiled ahead of time) |
| `[csharp] web = "interpreted"` | The same, written in the project file |
| `--compressed` | Writes every file the page fetches again beside itself as `.br` and `.gz`, for a static host that serves those (`docs/web-page.md`, Brotli) |

## One sealed file: `game.pack`

Every export, to a desktop, a page, an iPhone or Android, writes the game as one file,
`game/game.pack`, beside the player: the same files a loose export writes, under the same
names and with the same bytes, each with its SHA-256 and the list of them sealed by one more.
The player checks the whole pack before it loads anything from it, and a pack changed by a
byte, cut short or added to is refused in a sentence that names it (`E0803`): install the game
again, or export it again. The text stays the source of truth; the pack is made again by each
export.

| Setting | Default | What it does |
| --- | --- | --- |
| `[export] files` | `"pack"` | `"pack"` seals the game in `game/game.pack`; `"loose"` writes each file as it is, for a game that is to be read or modded |
| `frost export ... --files pack\|loose` | the project's | The same for one export; it wins over the project file |
| `[export] timings` | `false` | `true`: the window shows its frame and step times (What a game's frames take on a phone) |
| `frost export ... --timings` | | The same for one export, with nothing written into the project |
| `frost pack list FILE.pack` | | Names each file in a pack and its size, never what is in it |

A page's pack is gzipped whole and at most 24 MB, a larger one in pieces (`game.2.pack`), and
what the page fetches while the game plays is in packs of its own (`later.1.pack` on), so that a
folder plays as fast from a host that compresses nothing (`docs/web-page.md`, Any host).

What is in a pack: the project file (as `game.toml`), the scenes, the scripts as their text, the
data files, and the pictures, models, atlases and sounds as the cook makes them. Text is stored
deflated, so no scene or script is read by opening the folder. No recording, shot, test or source
note goes in unless asked (`--recording`; `[export] credits = "full"` keeps the notes beside it).
`credits.txt` and `licences.txt` stay beside the game, and a game in C# keeps its compiled
library in `game/csharp/`, as before. `frost dev`, `frost dev --web`, `frost run`, `frost serve`,
`frost test` and the editor always read the game's own files: a saved script or scene is taken in
as it always was.

> **What this is not.** A pack keeps a shipped game from being read or changed by opening a
> folder, and it detects tampering. It is not copy protection: no key is hidden in the player
> and none is claimed, and whoever has the player can in the end read what the player reads.
> On a Mac, the signing that seals an app (`codesign`) is what covers the player and the pack
> together.

## Making a game for a phone

1. Add one line to the project file (or start with `frost new mygame --profile phone`):

   ```toml
   profile = "phone"
   ```

2. Run `frost check`.

   **How you know it worked:** it says what the profile gave in one line:

   ```
   phone profile: fill, landscape, 1 stick + 2 buttons + 1 corner button from your actions
   ```

3. To see the controls, run `frost check --explain-touch`: it prints them as the `fingers`
   a project file would write, each with what it is for.

That's it. The profile gives:

| Part | What the phone profile gives |
| --- | --- |
| The frame | Fills the screen inside its safe area |
| Holding | The phone holds it the way its frame is shaped |
| Icon | Made from the `title` |
| A stick | On the left, for the game's axes |
| Thumb buttons | A large one on the right for each button (JUMP, FIRE) |
| PAUSE | A small button in a top corner, moved clear of whatever the screen shows there (a score, hearts), and into the bar beside the frame when there is one |
| Other menu actions | START, RESTART: noise in play, left out unless asked for |
| Accept and back | The interface's own, shown only while a menu's button is |

Each control is a translucent disc in a thin ring, brighter when pressed, with its name in
small capitals or a sign for the common ones (JUMP an arrow, FIRE a dot, PAUSE two bars).

To see the controls over a picture of a phone's shape, the game's own frame filling it:

```sh
frost run --headless --steps 300 --touch --size 1170x540 --shot phone.png game.toml
```

With `--frame 1170x540` the game is given the phone's frame, as a filling game is on a
phone (another run, with its own checksum).

`fixtures/thumbs` is a game with nothing but `profile = "phone"` and its actions: their
names give them their keys too (move_x A and D, jump Space, pause Escape, and a pad's).

> **Note.** Every game gets the touch controls, with or without a profile: a game made for
> a desktop draws them once a finger touches the screen (a phone's browser, a laptop's
> touch screen).

### Change the defaults

Anything written wins over the profile. This sample changes the shape, the icon and the
controls:

```toml
[window]
orientation = "any"           # "landscape", "portrait", or whichever way it is turned
fit = "letterbox"             # keep the frame's shape, with bars, instead of filling

[export]
icon = "art/icon.png"         # your own: a square PNG, 1,024 pixels a side (a store wants it)

[input.touch]
jump = "left"                 # move one control: "left", "right", "corner" or "none"
start = "corner"              # bring back a menu action left out (the shooter's title)
tint = "#88c0d0"              # the controls' colour
```

Every key a phone game may write, with what it is left out:

| Key | Values | Default | Does |
| --- | --- | --- | --- |
| `[window] orientation` | `"landscape"`, `"portrait"`, `"any"` | landscape when the frame is wider than tall | How the phone holds the game ([which way up](#which-way-up)) |
| `[window] fit` | `"letterbox"`, `"fill"` | `"letterbox"`; the phone profile `"fill"` | Keep the frame's shape with bars, or take the screen's shape ([the frame's shape](#the-frames-shape)) |
| `[window] safe` | `"inside"`, `"under"` | `"inside"`; the phone profile `"under"` | Keep the frame inside the safe area, or run it under the notch ([under the notch](#under-the-notch)) |
| `[window] splash` | `true`, `false` | `true` | "Made with Coldwave" at the start ([splash](#made-with-coldwave)) |
| `[window] fps` | a number | the display's own | The most pictures a second ([frame cap](#a-frame-cap-and-a-smaller-scene)) |
| `[render] scale` | 0.5 to 1 | 1 | How large a 3D scene is drawn |
| `[export] icon` | a square PNG, 1,024 a side | made from the title, and `W0463` | The app's icon ([name and icon](#name-and-icon)) |
| `[export] icon_background` | `0xRRGGBB` | the colour the picture's edge has most | Android's adaptive icon's background |
| `[export] version` | one to three whole numbers with dots | `"1.0"` | The version the stores show |
| `[export] build` | a whole number from 1 | 1 | The build number; larger at each upload |
| `[export] backup` | `true`, `false` | `true` | Whether a phone backs the saves up ([saves](#saves-and-backup)) |
| `[ios] icon` | an Icon Composer `.icon` folder | none | A layered icon the iPhone shows in place of `[export] icon` |
| `[input.touch] ACTION` | `"left"`, `"right"`, `"corner"`, `"none"` | made from the actions | Moves one made control, or brings back a menu action |
| `[input.touch] tint` | a colour, `"#88c0d0"` | none | The controls' colour |
| `[input] fingers` | a list of slots | made from the actions | Controls laid out by hand; `fingers = []` has none ([touch](#touch-controls-with-no-script)) |
| `[input] controls` | `{ color, alpha, size }` | none | Restyles every written slot |
| `[android] keystore`, `key` | a path, an alias | none | The key `frost store build android` signs with ([store](#an-android-phone)) |

A game that wants its controls laid out by hand writes `[input] fingers` (below, and
`fixtures/embers`: a stick only while the title's panel is hidden, START where the title
draws it). The profiles and their defaults are in `frost reference project`.

## On a phone

What the player does on a phone, one part at a time.

### The screen

- The frame is fitted inside the phone's safe area: clear of the notch or the Dynamic
  Island, the cutout and the home bar. The background's colour runs under the rest.
- The safe area is no input of the game's: no script reads it and no checksum moves with
  it.
- The pointer and fingers are found in the frame where it is drawn.

### The frame's shape

- **Letterbox.** Left as it is (`fit = "letterbox"`), the frame keeps its size and shape,
  and a phone longer than it has bars beside it.
- **Fill.** With `[window] fit = "fill"` the player gives the frame the shape of the safe
  area when it starts. The project's height is kept and the width grown to the screen's;
  for a frame taller than it is wide, its width is kept and the height grown. It prints
  `the frame fills the screen: W by H`. In a page the screen is known before the game is
  loaded, so it is loaded once, in that shape; on a phone it is loaded in the project's
  frame and again in the screen's.
- A game with a `[net]` table keeps the project's frame on every screen, since its players
  share one world, and the world is drawn on round it (docs/multiplayer.md, "Windows of
  other shapes").
- The game sees that frame: `frame.size()` returns it, interface nodes anchored to an edge
  follow that edge, a 3D camera sees further to the sides, and a 2D game draws more of its
  world.

> **Tip.** A game that fills is made to be right at any width. Try it with
> `frost run --frame WxH`: a phone on its side is about 2.1 times as wide as it is tall.

### Under the notch

A phone game's frame is the whole screen (`[window] safe = "under"`, the phone profile's).
The world and the backdrop run under the notch or island and the home bar, and no bars
show.

What they cover is the frame's safe insets, in its units:

| Who | Keeps clear by |
| --- | --- |
| A script | `frame.safe()` (left, right, top, bottom) |
| The interface's anchors | Themselves; `Anchor.bleed = true` for a backdrop that should not |
| The made touch controls and their corner buttons | Themselves |

The insets are input, as the frame is:

- A run writes them at the head of its recording (`[input] safe`).
- `frost run --safe L,R,T,B` gives them with no phone; a desktop or a test has none.
- They are taken when the game starts.

**Android waits for them.** Android says the insets only once the window is laid out, so
the game's first step and first picture wait for them, at most a quarter of a second.
Later than that the game starts without them, its sound held, and starts again silently
when they come in its first second (its recording then starts from them).

**Turned while it plays** (a phone on its side turned over, its cutout now at the other
end), the phone gives new insets and the game goes on:

- From its next step `frame.safe()` answers them, and the interface's anchors and the made
  touch controls are clear of them.
- A script reads `events("reshaped")` to place again what it placed itself.
- The turn is input too, written into the run's recording at its step (`[input]
  activity`). `frost run --safe L,R,T,B@STEP` makes one with no phone.

Where the insets come from:

| Where | Insets |
| --- | --- |
| iOS | The window's safe area |
| Android | The app is drawn under the cutout and the navigation bar (its theme says `shortEdges` and a see-through navigation bar) and asks the window for what covers it |
| The web | The page passes `env(safe-area-inset-*)` to the engine (`viewport-fit=cover`) |

`safe = "inside"` keeps the frame inside the safe area as before. A script changes the
colour behind everything with `frame.background(0xRRGGBB)`. The example game is
`fixtures/bleed`.

### The shape is input

A run at another frame than `[window] size` comes to another checksum, so the frame is
part of what a recording says:

- A run at another shape writes `frame = [W, H]` at the head of its recording
  (`input.history`), as `[input] frame` in a project file.
- `frost run`, `frost test` and the player's `--hold` replay it in that frame.
- A recording with no `frame` replays at `[window] size`, as every recording made before
  did.

`fixtures/embers/phone.toml` is Embers' run at an iPhone's shape, held to its own
checksum; its `game.toml` run stays at 960 by 540.

### Away and back

- Sent to the background, the game stops where it is: nothing is drawn or stepped and its
  sound is held.
- Back, its window's surface is made again (Android takes it away), the sound goes on,
  and its clock starts from then: the time away is not played.
- The player prints `away at step N` and `back at step N`.

### Which way up

`[window] orientation` is `"landscape"`, `"portrait"` or `"any"`: with `"any"` the phone
turns the game whichever way it is held (iOS's three ways, Android's `fullSensor`). Left
out, it is landscape for a frame wider than it is tall.

Turned, a game that fills keeps the frame it was given when it started, whole and
unstretched in the new shape with the background beside it. The pointer and the fingers
are found in it where it is drawn.

> **Not yet.** Re-filling on a turn is designed, not built: `docs/rotation.md`.

### Name and icon

The app is named by the project's `title` (else its folder) and shows `[export] icon`, a
square PNG file, 1,024 pixels a side for a store (`E0534` when it is not a square PNG).
With no icon, the export makes one: the title's initials on a colour picked from it, and
says `W0463` (a store wants your own).

| Where | The icon |
| --- | --- |
| iOS | Compiled into the app by Xcode's `actool`, or a layered icon ([below](#a-layered-icon-on-ios)) |
| Android | The picture at each density (`mipmap-mdpi` to `xxxhdpi`) |
| Android 8 and later | Also an adaptive icon: the picture inside the launcher's safe zone, on `[export] icon_background` |
| Android 13 and later | A monochrome layer for themed icons: the picture's own see-through parts, or for an opaque one what is not its edge colour |
| Android 12 and later | The system's splash, shown while the game starts, is the game's `background` with the icon in the middle |

#### A layered icon on iOS

`[ios] icon` may name a layered icon made with Icon Composer (the `.icon` folder it
saves). The iPhone shows it in place of `[export] icon`, drawn by the system in each of
its looks (light, dark, clear, tinted).

On Android the adaptive icon's background is `[export] icon_background` (0xRRGGBB), or
else the colour the picture's edge has most.

### Touch controls with no script

Made from the actions when `fingers` is not written (above). Written, each finger slot is
one of these:

| Slot | Is |
| --- | --- |
| `stick = R` | A stick: its `x` and `y` are the thumb's way from where it came down, over R of the frame's heights |
| only a `press` | A button |
| `shown = true` | Drawn by the player over the game: a stick a ring with a knob that follows the thumb, a button a disc with its `label` |
| `while_hidden = "panel"` / `while_shown` | Kept to the moments its node says (Embers: START on the title, the stick and JUMP in play) |

Shown slots are at a thumb's size in points inside the safe area, see-through at rest and
brighter while pressed, and never over a shown interface node. `[input] controls = {
color, alpha, size }` restyles them all. They are the player's picture, not the game's
world.

Who gets a finger:

- The first finger on a written slot is also the pointer with `MouseLeft` held, so a menu
  under a slot's region is still pressed.
- A finger that lands on a shown button is the pointer's and no written slot's (in a game
  with a `pointer`; with none the slot keeps it).
- A finger on a made control is the control's alone.
- With fingers held on slots (two thumbs on two sticks), a finger that comes down where no
  slot takes it is the pointer instead: a button answers the finger that pressed it,
  whichever it is.

### A frame cap and a smaller scene

- `[window] fps = 30` (or `frame.fps(30)` from a battery-saver setting) draws at most 30
  pictures a second, the steps still sixty.
- In a 3D game `[render] scale = 0.75` (or `frame.scale`) draws the scene at three
  quarters of the screen each way, with the interface at its own pixels.

docs/display.md says how each paces and what a phone is not told yet.

### Low memory

A phone warns an app that memory is short before it ends it, and ends it without a word.
The player hears the warning on both phones and:

1. gives back at once what the engine can make again: the scripts' garbage, glyph pages,
   the pool of poses;
2. prints `memory is low; let go of N KB (...)`;
3. sends the game `events("memory")` at its next step, so it can drop caches of its own.

> **Warning.** Ended all the same, a game starts again from its saves, so it saves when it
> is told `away`.

## Made with Coldwave

An exported game, on a phone, a desktop or the web, starts with the engine's splash. A
hairline of light opens across a dark ground, the ring cut by the horizon is drawn round
it in one stroke, "MADE WITH COLDWAVE" comes in under it, a cold light rises behind the
line, and the whole fades into the game's first frame, 2.2 seconds in all.

- A tap, a click, a key or a pad's button skips it once it has shown for 0.3 seconds.
- It shows once each time the program starts.
- It is drawn by the engine at the screen's own pixels (no picture is shipped), inside
  the safe area, at any shape.

It is on by default, and every game is free to turn it off with one line: no condition,
no fee, nothing asked. The licence does not require it.

```toml
[window]
splash = false                # start with the game's own first frame
```

It is no part of the game. The game is loaded under it but not stepped: no input reaches
it and its clock starts when the splash is gone. So its step 0 comes after it, and its
steps, checksums and recordings are those of a game with none.

These never show it:

- `frost dev`, `frost run`, `frost test` and the protocol;
- a player holding a step (`--hold`) or taking a picture (`--picture-at`);
- a game joined to peers, and a page that drives the game.

`frost_player --no-splash` and a page opened with `?splash=0` start without it.

To see it with no player, this draws it 1.6 seconds in, whole (`--splash 2.0` is the
cross-fade):

```sh
frost run --headless --steps 0 --splash 1.6 --size 2532x1170 --shot splash.png game.toml
```

## iOS

The two commands, with every option:

```
frost export ios GAME.toml --out DIR [--device] [--recording] [--any-engine] [--play [--sign IDENTITY] [--profile FILE] [-- ARGS]]
frost play NAME.app [--device NAME|UDID] [--sign IDENTITY] [--profile FILE] [-- ARGS]
```

`frost export ios` writes `DIR/NAME.app`:

| Inside the app | Is |
| --- | --- |
| The player | Named after the game |
| `Info.plist` | The app's settings |
| `game/` | The game's files |
| `licences.txt` | The engine's licence and those of the libraries in the player, inside the app since the app is what is handed on |

| Option | Does |
| --- | --- |
| (none) | An app for the iPhone simulator on a Mac with Apple silicon (`aarch64-apple-ios-sim`) |
| `--device` | An app for an iPhone (`aarch64-apple-ios`) |
| `--play` | Writes the app, installs it and starts it ([below](#play-it)) |
| `--sign IDENTITY` | Names the signing identity by part of its name or its hash |
| `--profile FILE` | Names the provisioning profile |
| `--recording` | Puts the recording in the app, for `--hold` and `--measure` |
| `-- ARGS` | Words for the player (`-- --hold 600`) |

The app is full screen with no status bar, held the way `[window] orientation` says. Its
id is the project's `id` (or `dev.coldwave.` and the game's name), printed by the export.

> **Note.** The export's app is not signed: the simulator runs it as it is, and an iPhone
> runs nothing that is not, so `--device --play` signs it first (below).

**Needs:** Xcode with its iOS platform (`E0500` without it) and `rustup target add
aarch64-apple-ios-sim` (`aarch64-apple-ios` for `--device`).

### The scene life cycle

The app adopts the scene life cycle, which iOS 27 requires of every app built with its
SDK (Xcode 27). Without it the system refuses the launch ("UIScene life cycle is required
for apps built with this SDK") and the game is back on the home screen at once. Three
things make it so, each tried without the others on the iOS 27.2 simulator:

1. `Info.plist` has `UIApplicationSceneManifest` with `UIApplicationSupportsMultipleScenes`
   false and one named configuration for the window scene: the manifest with no
   configuration is refused with the same words.
2. The player's `winit` is 0.30.13 with one commit that gives its window to that scene
   (`[patch.crates-io]` in `Cargo.toml`, `DEPS.md`). With the released `winit` the app
   starts, its window is 0 by 0 and nothing is drawn.
3. The window itself asks for no status bar, since `UIStatusBarHidden` in `Info.plist` no
   longer hides it once the game runs.

In the simulator a game held on its side is told the island's and the home bar's insets
at its top and bottom (`safe area [0, 186, 0, 102] in 2622 by 1206` on an iPhone 17),
which is what UIKit says of the window there.

### Play it

`--play` is the one command from a game to a screen.

**In the simulator:** the app is written, installed in the booted simulator and started.
When no simulator is booted, the newest iPhone Xcode has is booted for it, with no window
(`open -a Simulator` shows it; `xcrun simctl shutdown booted` ends it).

**On your iPhone,** with `--device`: the app is signed, installed with `xcrun devicectl`
and started, and what the player prints is shown until the game ends.

| Command | Does |
| --- | --- |
| `frost play NAME.app` | The same for an app already written |
| `frost play NAME.app --device NAME\|UDID` | Picks the phone by its name or UDID where more than one is ready |
| `frost play NAME.app -- ARGS` | The words after `--` go to the player (`-- --hold 600`); with `--device --play` too |
| `-- --picture-at N --out NAME.png` | Takes the picture of step N on the phone and fetches it beside the app ([details](#a-picture-from-the-phone)) |
| `frost devices` | Lists the iPhones the Mac knows and whether each can be reached |
| `frost devices --json` | One row a device, `{kind, name, model, os, link, state}`, with Android phones, emulators and booted simulators |

#### A picture from the phone

With `-- --picture-at N --out NAME.png` the player writes the picture of step N into the
app's own `Documents/pictures` on the phone. When the player has ended, the picture is
fetched beside the app (`picture: DIR/NAME.png`), as Android's comes back from the app's
own folder.

#### A phone that cannot be reached

A phone that cannot be reached is refused with what to do (plug it in and unlock it, turn
on Developer Mode, press Trust), and a locked one before anything is signed or installed.

### Signing for your own iPhone

Signing uses what Xcode keeps:

- a development identity in the keychain (`security find-identity -p codesigning`);
- a development provisioning profile under
  `~/Library/Developer/Xcode/UserData/Provisioning Profiles` that lists the phone, has not
  expired, holds that identity's certificate and fits the app's id (an exact id before a
  pattern).

The profile is copied into the app, its entitlements written for the app's own id, and
what is inside the app signed before the app. Where more than one fits, `--sign` names the
identity and `--profile` the file. With none, the refusal says what is missing and where
Xcode makes it.

> **Note.** Nothing is written outside the app and a scratch folder, and the export's own
> app stays unsigned until `--play` signs it.

### In a simulator with no window

These commands play the app in a simulator without the Simulator app:

```sh
xcrun simctl boot "iPhone 17"
xcrun simctl install "iPhone 17" DIR/NAME.app
xcrun simctl launch --console-pty "iPhone 17" APP_ID          # what the player prints
xcrun simctl launch --console-pty "iPhone 17" APP_ID --hold 600   # held at step 600 of a recording exported with --recording
xcrun simctl io "iPhone 17" screenshot shot.png
```

### What App Store Connect asks of the app

The export writes into the app what App Store Connect asks of the app itself, and prints
it as one line, `store: privacy manifest written (2 reasons); SDK iOS 26.5; ...`:

| Asks | What the export writes |
| --- | --- |
| A privacy manifest | `PrivacyInfo.xcprivacy`, beside the player and in each framework of the app (a game in C#) ([details](#the-privacy-manifest)) |
| A launch screen | A colour in the game's `[window] background` ([details](#launch-screen-compliance-sdk-and-version)) |
| Export compliance | A game with no `[net]` says it uses no encryption |
| The SDK | The one the player was linked with, said with a note when it is too old |
| A version and a build number | `[export] version` and `[export] build` |

> **Note.** A game that plays over a network leaves the export compliance key out, and
> the question is the person's: the engine's own network play sends inputs with no
> encryption.

#### Launch screen, compliance, SDK and version

- **Launch screen.** A colour in the app's asset catalog (`LaunchBackground`), named by
  `UILaunchScreen`, so the start shows no other colour before the engine's.
- **Export compliance.** A game with no `[net]` says `ITSAppUsesNonExemptEncryption`
  false, so App Store Connect asks nothing at an upload.
- **The SDK.** From `xcrun --sdk ... --show-sdk-version`, said with a note when it is older
  than iOS 26, the oldest App Store Connect takes since 28 April 2026.
- **Version and build.** `CFBundleShortVersionString` is `[export] version` ("1.0" when
  left out) and `CFBundleVersion` `[export] build` (1 when left out), which must be larger
  at each upload of the same version.

#### The privacy manifest

It is worked out from the program itself (`crates/frost_cli/src/export/appstore.rs`): the
functions it imports (`nm -u`) and the Objective-C names it holds, against Apple's list of
required reason APIs.

| The player | Calls | Reason |
| --- | --- | --- |
| Reads file times | `stat`, `fstat` | `C617.1`: files inside the app's container |
| Reads the clock since boot | `mach_absolute_time` | `35F9.1`: the time between events in the app |

No tracking and no data collected. A listed call the engine has no true reason for (the
disk space or the active keyboards) refuses the export, naming it.

Signing and the upload are the person's (below).

## Android

The command, with every option:

```
frost export android GAME.toml --out DIR [--recording] [--any-engine] [--fetch] [--play [--device NAME|SERIAL] [--reinstall]]
```

It writes `DIR/NAME.apk` for arm64 phones and emulators (`arm64-v8a`, Android 8.0 and
later, API 26: the first with AAudio, which sound goes through).

| Inside the apk | Is |
| --- | --- |
| `lib/arm64-v8a/libfrost_player.so` | The player, which androidx's GameActivity loads |
| `classes.dex` | The apk's only Java ([details](#the-java-in-the-apk)) |
| `assets/game/` | The game's files, named in `assets/frost-files.txt` |
| `assets/licences.txt` | The engine's licence and those of the libraries in the player and of the Java libraries, which the game does not load |

| Option | Does |
| --- | --- |
| `--fetch` | Fetches the Java libraries once into frost's cache ([details](#the-java-in-the-apk)) |
| `--recording` | Puts the recording in the apk, for `--hold` and `--measure` |
| `--play` | Builds, installs, starts, and shows the game's lines ([your own phone](#on-your-own-phone)) |
| `--device NAME\|SERIAL` | Picks the phone or emulator |
| `--reinstall` | Uninstalls a copy signed with another key first; the copy's saves go with it |

The apk is signed with a debug key the export makes once, in the build folder
(`target/players/android-debug.keystore`). It installs on an emulator or a phone with USB
debugging.

> **Note.** No store takes the debug-signed apk. For Google Play, see
> [an Android phone](#an-android-phone).

**Needs:**

| Tool | Notes |
| --- | --- |
| The Android SDK with `build-tools` | Found from `ANDROID_HOME`, `ANDROID_NDK_HOME`, or `~/Library/Android/sdk`; `E0535` names what is missing |
| Android 16's platform (API 36) or a later one | |
| The NDK | |
| A JDK | `keytool`, `javac`, `jar`, `java` |
| `curl` | Once, for `--fetch` |
| The Rust target | `rustup target add aarch64-linux-android` |

No Gradle. `E0529` is a program of the SDK that failed, with what it said.

### The Java in the apk

The apk's activity is androidx's GameActivity. Its Java, in `classes.dex`, is made by the
export from games-activity 4.4.0, AppCompat 1.7.0, androidx.core 1.13.1 and what they need:
42 libraries, Apache-2.0, pinned by their SHA-256 in
`crates/frost_cli/src/export/game_activity.lock`, shrunk by the SDK's R8 to what
GameActivity reaches.

They are fetched once, with `--fetch`, from Google's Maven repository and Maven Central
into frost's cache, where every later export finds them.

> **Note.** Without them and without `--fetch` the export stops (`E0556`). Nothing is
> fetched unasked.

### What Google Play asks

Read on Google's pages on 3 Dec 2026. The export does each and says so in one line,
`android: target API 36, libraries aligned to 16 KB, version 1.2.0 build 7`.

| Asks | What the export does |
| --- | --- |
| A version and a build number | `versionName` is `[export] version`; `versionCode` is `[export] build` ([details](#a-version-and-a-build-number)) |
| Target API 36 | Targets 36, linked against the SDK's newest platform ([details](#target-api-36)) |
| 16 KB memory pages | Links, aligns and checks every library for 16 KB ([details](#memory-pages-of-16-kb)) |
| Game Mode | Says the game supports the performance and battery modes ([details](#game-mode)) |
| Edge to edge | Draws edge to edge from Android 15 ([details](#edge-to-edge)) |
| A game | `android:appCategory="game"` ([details](#a-game)) |
| Vulkan 1.1 | Required in the manifest ([details](#vulkan-11)) |

#### A version and a build number

The apk's `versionName` is `[export] version` (one to three whole numbers with dots
between; "1.0" when left out) and its `versionCode` the project's `[export] build` (1 when
left out). Google Play wants it larger at each upload, as App Store Connect wants
`CFBundleVersion` (the same number) on iOS.

#### Target API 36

"Starting August 31 2026: New apps and app updates must target Android 16 (API level 36)
or higher to be submitted to Google Play." The apk targets 36 and is linked against the
newest platform of the SDK, which must be Android 16's (`platforms;android-36`) or a later
one (`E0535` says so when it is not).

#### Memory pages of 16 KB

"All apps targeting Android 15 (API level 35) and higher must support 16 KB memory page
sizes on 64-bit devices", and "starting February 1, 2027, if your app updates don't
support 16 KB memory page sizes, you won't be able to release these updates." A library
supports them when its segments are aligned to 16 KB.

1. **Linking.** NDK r28 and later link so by default. For r27 and older Android's guide
   gives two linker arguments, `-Wl,-z,max-page-size=16384 -Wl,-z,common-page-size=16384`,
   and the export passes both whatever the NDK, to the player and to a C# game's
   `libvenscripts.so`.
2. **Before packing.** It reads each library it is about to pack and refuses to write an
   apk with one aligned to less (`E0553`, naming the library).
3. **The apk.** It is aligned with `zipalign -P 16`, which puts each library, stored
   uncompressed, on a 16 KB boundary. The manifest says `extractNativeLibs="false"`: a
   phone maps the library from the apk where it lies and keeps no second copy.
4. **After signing.** The export reads the signed apk back and refuses one whose library
   is compressed or off a 16 KB boundary (`E0555`). `zipalign -c -P 16 -v 4 NAME.apk`
   says `(OK)` of each.

The apk file is larger for it (the 2D fixture's 3.3 MB to 6.8 MB). Play compresses what it
sends, and what a phone keeps is smaller (no extracted copy).

#### Game Mode

`res/xml/game_mode_config.xml`, named by the application's `android.game_mode_config`,
says the game supports the performance and battery modes, and that the system may not
lower its resolution or frame rate in their name. The system's Game Dashboard offers
them: `adb shell cmd game list-modes ID` lists `standard,performance,battery,custom`.

> **Not yet.** The game does not yet read which mode was chosen.

#### Edge to edge

From Android 15 the activity's theme is `Theme.DeviceDefault.NoActionBar` with
`windowFullscreen` and the cutout's `shortEdges`, with no deprecated attribute: an app
that targets 35 or later is drawn edge to edge by the system. Android 8 to 14 keep the old
theme, whose see-through navigation bar (`windowTranslucentNavigation`) is the only way
without Java to draw under it.

#### A game

The manifest says `android:appCategory="game"`. From Android 16 "orientation,
resizability, and aspect ratio constraints are ignored on large screens" (600dp wide and
more: a tablet, an unfolded phone), with the exception "Games (based on the
android:appCategory flag)". Without it a game made for a phone on its side would be stood
upright there.

#### Vulkan 1.1

The player draws with Vulkan alone, so the manifest requires it:
`android.hardware.vulkan.version` at `0x401000`, `required="true"`, and the export says
`requires Vulkan 1.1`. Play does not offer the game to a phone without it.

Google requires Vulkan 1.1 of every 64-bit phone that launched with Android 10 or later.
What this leaves out is older phones and some cheap ones of Android 8 and 9, which would
have installed the game and drawn nothing. (wgpu runs on Vulkan 1.0 with
`VK_KHR_maintenance1`, but a manifest can require only a version.)

> **Not yet.** There is no OpenGL ES fallback yet.

#### Check an apk yourself

These commands check an apk with the SDK's and the NDK's tools; each comment is what a
good apk prints:

```sh
aapt2 dump badging NAME.apk | grep targetSdkVersion      # targetSdkVersion:'36'
aapt2 dump badging NAME.apk | grep vulkan                # version='4198400'
zipalign -c -P 16 -v 4 NAME.apk | tail -1                # Verification successful
unzip -lv NAME.apk | grep '\.so'                         # Stored
unzip -p NAME.apk lib/arm64-v8a/libfrost_player.so > player.so
llvm-readelf -lW player.so | grep LOAD                   # every line ends 0x4000
```

The last word is Play Console's, on an upload to internal testing, which only the game's
developer can make.

### Back

Android's Back (its button, or a swipe in from the screen's edge) is a key named `Back`,
bound like any key:

```toml
[input.keys]
pause = ["Escape", "Back"]
```

A game gets Back without writing it:

- An action named `pause`, `menu`, `back` or `cancel` that binds no key gets it by name,
  as it gets Escape or Backspace.
- A game that binds its own keys to such an action and binds Back to nothing has Back
  added to them: the first `pause` or `menu` with keys, else the action `[ui] back`
  names, else `back` or `cancel`.
- So a game that rebinds pause (`pause = ["Escape", "P", "PadStart"]`) pauses on Back
  where the system would end its run, and `frost check` of a phone game says
  `Back to pause (added to your keys)`.

No other system has the key. A recording and an agent over the protocol press it like any
other (`input.set {"Back": 1}`).

| The game | What Back does | The manifest says |
| --- | --- | --- |
| Binds Back | Handed it as a key; the game stays where it is: Back pauses, or whatever the action does. The player can still leave by going home | `android:enableOnBackInvokedCallback="false"`: the key is sent as on every Android before, and the system's animation is off |
| Does not | Left to the system, which leaves the game ([details](#why-the-manifest-says-so)) | `"true"`: the system answers Back itself, with its back-to-home animation as the thumb drags |

> **Warning.** Unlike going home, leaving by Back loses what was not saved, so a game with
> anything to lose binds Back.

#### Why the manifest says so

A game that does not bind Back: the system finishes the game's activity (seen on Android
14), the player stops with its saves finished, and the game opened again starts from them.

Android 16 changed the rule: "For apps targeting Android 16 (API level 36) or higher and
running on an Android 16 or higher device, the predictive back system animations
(back-to-home, cross-task, and cross-activity) are enabled by default. Additionally,
onBackPressed is not called and KeyEvent.KEYCODE_BACK is not dispatched anymore." An app
that wants Back must register a callback (`OnBackInvokedCallback`), which is a Java object
the exported app's GameActivity does not register; or "temporarily opt out by setting the
android:enableOnBackInvokedCallback attribute to false".

On Android 14 an unbound game was left the same way with `"true"` and with `"false"` (its
activity finished, its process kept), so the value takes nothing from it.

> **Limit.** Android calls the opt-out temporary and names no date for its end. When it
> ends, a game that binds Back needs the callback, and with it a small Java class in the
> apk: not built.

**What was proved.** On an emulator (Android 14, API 34, target 36):

- Back reaches a bound game as its action, twice, and the game stays.
- The same game in an apk that says `"true"` is not sent the key and is left.
- An unbound game is left (its activity finished, at a step the player says) and starts
  again when opened.

Android 13 and later read the attribute whatever the app targets, which is why Android 14
can show it.

> **Limit.** Not run: Android 16 itself (no system image for it was on the machine), so
> that Android 16 sends the key to an app that says `"false"` is read from Android's page,
> not seen. A real swipe from the edge of a real phone was not tried either: the test
> presses Back with `adb shell input keyevent`.

### On your own phone

These three commands list devices, build and play, and play an apk written before:

```
frost devices                                 # the phones, emulators and simulators there are
frost export android GAME.toml --out DIR --play # build, install, start, and show the game's lines
frost play DIR/NAME.apk                       # an apk written before, the same way
```

#### Connect a phone

1. On the phone, tap "Build number" seven times for Developer options.
2. Turn on USB debugging, plug in and press Allow.
3. Run `frost devices`.

   **How you know it worked:** the phone is listed by a name a person knows
   (`Pixel 8 (Android 15)`), with how it is connected and whether it is ready.

`frost devices` lists every Android phone `adb` sees, on USB or Wi-Fi, and every emulator
that runs. With no phone connected it says how to connect one, once per phone.

| State | Means |
| --- | --- |
| ready | It can be played on |
| `waiting for you to allow USB debugging on the phone` | Until the phone's "Allow USB debugging?" is answered |
| `offline` | Shown with what to do |

The booted iOS simulators are listed too (only read: none is shut down), and the emulators
made but not running.

`frost devices --json` gives each a row a program reads, `{kind, name, model, os, link,
state, screen}`. An editor draws the phone around a game's frame with `screen`:

| `screen` field | Is |
| --- | --- |
| `w`, `h` | The screen upright, in pixels |
| `scale` | Pixels to a point or a density-independent pixel |
| `corner` | The corners' radius in pixels |
| `cutout` | What is cut out at the top: `{kind: "island"}` on an iPhone, `{kind: "rect", x, y, w, h}` on Android |

`screen` is null where it is not known. A simulator's and an iPhone's come from Xcode's
profile of the model; an Android device that is ready is asked (`wm size`, `wm density`,
`dumpsys display`).

#### No cable

`frost devices --pair` pairs a phone over Wi-Fi (Android 11 and later, on the same
network):

1. On the phone: Developer options > Wireless debugging > "Pair device with pairing code".
2. `frost` waits for the phone to show itself through adb's own discovery (`adb mdns
   services`) and runs `adb pair` with its address.
3. adb asks for the six-digit code: `frost` never sees it.
4. `frost` connects (`adb connect`) and lists the phone.

> **Note.** Android Studio's QR pairing needs a QR code drawn in the terminal; no crate of
> the engine draws one, so the code is typed instead.

#### Where `--play` plays

1. A ready phone before an emulator, USB before Wi-Fi. When several are ready it says
   which it chose and how to pick another: `--device NAME|SERIAL`, a part of the name
   `frost devices` prints or a serial (`ANDROID_SERIAL` still works).
2. A phone that waits to be allowed is waited for, two minutes, with what to press.
3. With no device there, the first emulator the SDK has (`emulator -list-avds`) is started
   with no window and waited for. The export prints its process id, and it keeps running
   afterwards until `adb emu kill` stops it.
4. An emulator that is starting already is waited for; a second one is never started.
5. With no emulator made either, it prints how to connect a phone (`E0536`).

Started, the game's own lines follow at a terminal (its process's only, Android's at
information and above, errors in red and warnings in yellow) until the game ends or
Ctrl-C. Ctrl-C stops the showing and leaves the game playing (`adb shell am force-stop
APP_ID` stops it). When the game ends, what Android's crash log says of it since it was
started is printed. Away from a terminal the command that shows them is printed instead.

`E0536` names the fix for what goes wrong on the phone:

- no `adb` (Android Studio's SDK Platform-Tools);
- a phone not allowed, offline, or with an Android older than 8.0;
- an install refused by the phone (Xiaomi's "Install via USB");
- no room;
- a phone that is not arm64;
- a copy of the game signed with another key, which Android keeps until it is
  uninstalled: `--reinstall` does that first, and the copy's saves go with it.

#### By hand with adb

These commands install, start, follow, hold and picture the game by hand:

```sh
adb install -r DIR/NAME.apk
adb shell am start -n APP_ID/com.google.androidgamesdk.GameActivity
adb logcat -s frost_player                       # what the player prints
adb shell setprop debug.frost.args.APP_ID "'--hold 600'"  # the arguments after game.toml, for the next start
adb exec-out screencap -p > shot.png
```

An app is started with no command line, so the player takes its arguments from the system
property `debug.frost.args.APP_ID` (a test's `--hold N`); set it to `' '` to play live
again. Each app reads its own property and no other's.

> **Note.** Whoever has `adb` can set it, for a shipped game too, so what it can ask for is
> kept small: `--out` takes a file's name there, not a path, and the picture is written to
> `files/pictures/NAME` in the app's own folder (a path could have named the game's save).

#### What an Android app does that a desktop's program does not

- **A game that ends, ends its process.** Android keeps an app's process after its screen
  is gone and starts the app in it again. When the game ends (it failed, or a test's
  `--picture-at` is written) its activity is finished, the process ends with it and the
  next start is a new one, as on a desktop.
- **One of the game at a time.** The activity is `singleTask`: a second start, from the
  launcher or from another app, brings the running game forward and makes no second one.
- **A setting changed while the game runs** (the font's size, the language, dark mode, a
  keyboard plugged in) does not restart the game: the apk's manifest says the app takes
  every such change itself, and the game draws nothing from the system's resources.
- **An activity the system destroys ends the game, and the next starts it again from its
  saves.** That is the developer option "Don't keep activities", as soon as the person
  leaves the app, and any change of the phone's the manifest has no name for (the one name
  that covers them all, `resourcesUnused`, is read by Android 16 and later). The game's
  saves are finished first; what it has not saved is lost, as when the system ends a
  background app's process, which it may at any time. The game starts again in the same
  process, by itself after a changed setting, or when the person comes back. The window's
  loop on Android is the engine's own for this (`frost_platform/src/android_window.rs`):
  `winit` 0.30 does not tell a program its activity was destroyed, and a game under it
  stopped answering.

### What a game's frames take on a phone

A player started with `--measure` plays the project's recorded input in real time, with no
splash, says what its frames take on the device it runs on, then ends. It prints a line
every 600 steps and one for the whole recording, with:

- the time from picture to picture;
- the processor's work (the frame less its waits for the display and the graphics card);
- the graphics card's own time where the device has timestamps (not WebGL2, not the iOS
  simulator);
- draw calls, the spans that took most, and graphics memory;
- the five slowest frames with why (`frost_profile`'s spikes);
- the world's checksum at the end.

The recording must be in the exported game (`--recording`). These commands measure on an
iOS simulator, then on Android:

```
frost export ios GAME.toml --out DIR --recording
xcrun simctl install SIM DIR/NAME.app
xcrun simctl launch --console-pty SIM APP_ID --measure
frost export android GAME.toml --out DIR --recording
adb install -r DIR/NAME.apk
adb shell setprop debug.frost.args.APP_ID "'--measure'"
adb shell am start -n APP_ID/com.google.androidgamesdk.GameActivity
adb logcat -s frost_player
```

A desktop export takes it the same way (`DIR/NAME --measure`). Nothing is measured or kept
without it.

The whole run's lines end with one line a stage (`  stage scripts 0.81 ms median, 1.20 p99,
3.02 worst`). `scripts/phone-bench GAME.toml` does all of this for every phone plugged in
and writes one report ([Profiling, "On a phone"](guide/guides/profiling.md#on-a-phone)).

On the screen as a person plays: export with `--timings`; the bottom of the screen, in the middle, shows picture-to-picture and step times (now, median, most), steps, draw calls and the build's route, graphics and engine, never in a checksum or a taken picture. A build that has the timings but was not exported with them (a download's players have every part) shows them when started with `--timings`, given as `--measure` is above.

## Crash symbols

A phone export keeps the player's symbols beside the app, not in it, so a crash report
from a phone or a store can be read as function names
(`crates/frost_cli/src/export/symbols.rs`).

| | iOS | Android |
| --- | --- | --- |
| File | `NAME.app.dSYM` | `NAME-symbols.zip`, with `arm64-v8a/libfrost_player.so` as built |
| The export's last line | `symbols: NAME.app.dSYM (UUID ...)` | `symbols: NAME-symbols.zip (build id ...)` |
| Matched by | The UUID a crash report names | The GNU build id, which a tombstone prints for each frame (`BuildId: ...`) |
| Upload | With the build to App Store Connect (Xcode's Organizer, or `xcrun altool`), the developer's own step | In Play Console under the release's app bundle explorer, "Native debug symbols" |
| Read an address | `atos -o NAME.app.dSYM/Contents/Resources/DWARF/NAME -arch arm64 -l LOAD ADDRESS` | `llvm-symbolizer --obj=arm64-v8a/libfrost_player.so 0xPC` for a frame's `pc` |

> **Note.** `ndk-stack` does not match a library loaded from the apk in place, `base.apk
> (offset 0x8000)`, to a file; `llvm-symbolizer` is what it runs.

The names are the symbol table's: functions, no line numbers, written in Rust's v0
mangling (`rustfilt` reads them).

The player is built with `strip = "debuginfo"` and the export strips what goes into the
app as the `ship` profile's `strip = true` would. That build is not the same bytes as one
stripped whole, because with fat LTO any strip setting moves the code a little. Measured
for the 2D fixture: the Android player is 360 bytes smaller (6,707,400, with its build id)
and the iOS one 2,944 bytes larger (5,537,248). Both play to `frost run`'s checksums in
the iOS simulator and the Android emulator. Keeping line tables made the Android player's code 11.8 KB larger, so they are not
kept.

> **Not yet.** A game's C# library keeps no symbols yet.

## Sizes

Measured on 27 Nov 2026 (macOS on Apple silicon, the `ship` profile; no budget is set):

A phone's player, like every export's, has only what its game uses. A 2D game's has no 3D
(the `3d` feature: meshes, lights, shadows, skins, the sky and their shaders), which
`frost export` gives a game with `space = "3d"` or a `[render]` pass of meshes, their
distance, a sky or ambient occlusion; a player without it refuses such a game (`E0605`).
Specks are one too: a game whose project file, scenes or scripts name an `Emitter` or a
`Burst` gets `specks`, and a game that names neither ships a player with no speck code and,
in 3D, no speck shader; such a player refuses a game with specks (`E0607`).
Fur is another: a game that names a `Fur` gets `fur`, and a player without it refuses such a
game (`E0615`).
The table was measured before that, so a 2D game's player is smaller now.

| game | iOS simulator app | Android apk (its player before the apk compresses it) |
| --- | --- | --- |
| `fixtures/empty` | 2,442,412 bytes | 1,626,661 bytes (3,141,104) |
| `fixtures/2d` (scripts) | 3,717,853 bytes | 2,327,211 bytes (4,816,200) |
| `fixtures/wheels` (scripts, Jolt) | 4,513,243 bytes | not measured alone |

Linking for 16 KB pages costs the Android player a few hundred bytes and the apk nothing
to speak of. Measured on 3 Dec 2026, before and after the change:

| game | apk before | apk after | player before | player after |
| --- | --- | --- | --- | --- |
| `fixtures/saves` | 3,170,993 bytes | 3,170,993 bytes | 6,405,416 bytes | 6,405,848 bytes |
| Embers | 4,163,476 bytes | 4,159,380 bytes | 7,655,088 bytes | 7,655,584 bytes |

## Tests

The phone tests, and what each holds:

| Command | Needs | Holds |
| --- | --- | --- |
| `FROST_IOS_TESTS=1 cargo test -p frost_cli --test mobile` | Xcode | `fixtures/2d` and the car (`fixtures/wheels`, 3D with Jolt) in a simulator it makes and deletes: `frost run`'s checksum at the held step, the game on screen. And `fixtures/haptics`: all six haptics are asked of UIKit on the way to the held step, and the app plays on |
| `FROST_ANDROID_TESTS=1 FROST_ANDROID_AVD=NAME` | An arm64 emulator, which it starts with no window and stops at its end (`ANDROID_SERIAL` names a running device to use instead) | The same, and taps the screen (`adb shell input`) to hold the finger slots of `fixtures/fingers` to where the finger was; also presses Back ([Back](#back)). And `fixtures/haptics`: all six haptics are among the vibrations the system lists |
| `FROST_ANDROID_APK_TESTS=1 cargo test -p frost_cli --test mobile an_exported_apk` | The SDK and the NDK, no emulator | Holds the apks of `fixtures/2d`, the car and `fixtures/back` to what Google Play asks ([details](#the-apk-test)) |

> **Limit.** iOS has no touch test: nothing touches a simulator's screen without opening
> its window.

### The apk test

It exports each game and holds its apk to what Google Play asks by the tools' own word,
printing what each said:

- `aapt2 dump badging`: `targetSdkVersion:'36'`;
- `zipalign -c -P 16 -v 4`: `Verification successful`;
- `llvm-readelf -lW` of the library taken out of the apk: every `LOAD` at `0x4000`.

With `--features dotnet` the C# test holds `libvenscripts.so` the same way.

### On Android it holds more

Android is where a program meets a system unlike a desktop's, so its test holds more:

- **Checksums.** The run's checksum (every world of the recording, what `replay` holds) of
  `fixtures/2d` and of Embers' whole 2,653 steps.
- **Pictures.** The player's own picture of a step (`--picture-at`, read from the app's
  folder with `adb root`, which an emulator's image without the Play Store allows) against
  `frost run`'s: pixel for pixel for `fixtures/2d`, and for Embers within a bound for
  another rasterizer (2% of the pixels at all, 0.1% by more than 8 levels; the emulator
  draws in software, and measured 0.6% and 1.6% differ, nearly all by one level).
- **Ending.** A game that ends leaving no process and starting again.
- **Saves.** `fixtures/saves` reading at its second start the save its first wrote.
- **Turning.** `fixtures/bleed` turned over on a screen with a cutout at one end (the
  developer options' tall cutout, switched on for the test; `adb emu rotate` twice), told
  its insets at the other end at a step and playing on, and the same turned back
  (`mobile/turned.rs`). An iPhone's simulator is not turned without its window, and an
  iPhone on its side has the same insets either way up.
- **Memory.** `fixtures/tap` warned that memory is critically low while it plays (`am
  send-trim-memory`), saying what it let go of and playing on (`mobile/memory.rs`; a
  simulator's warning needs its window).
- **Settings.** The font's size changed under a running Embers.
- **No activities kept.** `fixtures/saves` and Embers with no activity kept (the developer
  option, switched on by a call the test knows for API 34 as root and switched off when it
  ends), ended with the save whole each time the app is left and started again in the
  same process, six times, holding no more after.
- **A change the manifest does not name.** The font's size changed under an apk whose
  manifest names no change, which starts the game again by itself.
- **Away and back.** Embers sent to the background and brought back thirteen times, a
  finger still turning it after, holding no more descriptors, threads or memory after the
  last five than before them, with no crash or "not responding" in the system's log.

## Privacy and ratings: what the engine answers

Both stores ask every app about the data it collects and about what is in it, and both
want a privacy policy's URL, even from an app that collects nothing. The game's content is
its author's to answer for; this is what the engine puts in a player, so the author can
answer for the rest.

**What the engine sends off the phone: nothing**, unless the game plays over a network.

- No analytics, no crash reports, no account, no advertising, no purchases, no server, no
  web view and no link to the web.
- Saves stay in the app's own folder; its log goes to the system's log on the phone;
  crash symbols stay with whoever made the export.

**A game with a `[net]` table** sends its players' inputs and its worlds' checksums
straight to the other players' devices (`docs/multiplayer.md`), unencrypted, to no server
of anyone's. Neither store's definition says whether that is data the app collects:

- Google Play counts any data sent "off a user's device".
- Apple counts data that "you and/or your third-party partners" can reach for longer than
  a request takes (Apple also names multiplayer matching under Gameplay Content).

That reading is the author's to make. The export says such a game plays over a network
(its `store:` line, and the local network sentence on iOS).

| asks | where | the engine's part of the answer |
| --- | --- | --- |
| App privacy (the "nutrition label") | App Store Connect, App Privacy | no data collected, unless a `[net]` game's inputs count (above) |
| Data safety form | Play Console, App content | filled in by every app: no data collected or shared, the same caveat |
| Privacy policy URL | both | needed by both; a page that says the game collects nothing will do, and is the author's |
| Age rating questionnaire | App Store Connect | no unrestricted web access, no advertising, no shared location, no user-generated content; a `[net]` game lets players play together, with no chat or messaging |
| Content rating (IARC) | Play Console | every app fills it in, again after a change that moves an answer; the same capabilities as above |
| Export compliance | App Store Connect | answered in the app (`ITSAppUsesNonExemptEncryption`), above |

> **Not yet.** Plugins that would add a capability (ads, purchases, accounts) do not exist
> yet; when one does, the export must say which answer it changes.

## What only the developer can do: a real phone, and a store

Each needs an account and a key that are a person's, which the engine never holds.

### Before an upload

1. Run `frost store check ios|android game.toml`. It says first what a store still needs
   of the game and the machine, each with its fix: an id of your own, a version, a build
   number, an icon, the SDK, a distribution identity or `bundletool`. It builds and sends
   nothing.
2. Run `frost test --exported game.toml`: its `exported` line in step 1 names this step,
   which comes before an upload and which `store check` does not do itself
   ([details](#what-frost-test---exported-plays)).
3. Build the package: `frost store build ios` or `frost store build android` (below).

#### What `frost test --exported` plays

It exports the game for the desktop with its recording, plays the exported game to the
recorded run, starts it again and plays it again, and puts it at a middle step, at step 0
and at the end. It fails with the step and the first value that differs when a world is
not the one `frost` has there. A C# script's static field left by the game before is the
usual one: csharp.md, "Static fields".

A game in C# is played from the library the export made, the one a player opens: .NET's,
compiled ahead of time, or Fusion's machine code when the export takes it there
(`[csharp] fusion = "native"`, or `FROST_FUSION_NATIVE=1`). The line of a game that ran as
Fusion's names each such script:

```text
game.toml: ok: exported for the desktop, main.cs as Fusion's machine code, 600 steps to run checksum b011ea60e7cc60e1; the same again after a reset, and at steps 300, 0 and 600 after seeks
```

> **Limit.** It plays the exported files and the scripts compiled ahead of time, in
> `frost`; the player program itself and a phone are not played by it.

### An iPhone

**Your own phone** needs an Apple Developer account (free for one's own phone, paid for
TestFlight and the App Store), a development identity and a provisioning profile that
lists the phone. Xcode makes them (Settings > Accounts, and any project run once on the
phone), or developer.apple.com does. Then `frost export ios game.toml --out out --device
--play` signs and plays it ([iOS](#ios), above).

**For the App Store:**

1. Get an "Apple Distribution" identity and an App Store profile (one that lists no
   device), in place of the two above.
2. Build the package. It builds only when `frost store check ios` lists nothing missing
   but the package:

   ```sh
   frost store build ios game.toml --out out
   ```

   It writes `out/NAME.ipa`: the device export, told the SDK and Xcode it was built with
   (`DTXcode`, `DTSDKName` and the rest, as Xcode writes them), signed, and zipped as
   `Payload/NAME.app`. `--sign NAME` and `--profile FILE` choose the signing; else the
   pair that fits the app's id is taken, and none is an error that says why.
3. Read it back:

   ```sh
   frost store check ios game.toml --ipa out/NAME.ipa
   ```

   **How you know it worked:** it says, of each thing App Store Connect refuses an upload
   without, that it is there ([the list](#what-store-check---ipa-reads)).
4. Upload it yourself: `xcrun altool --upload-app -f NAME.ipa -t ios --apiKey KEY
   --apiIssuer ISSUER`, or Transporter.

`--sign -` signs ad hoc, which no store takes: the rest of the package is then checked on
a Mac with no identity.

> **Note.** The store needs the app's icon, which the export makes from `[export] icon`.
> With none it makes a placeholder from the title (`W0463`), which a store takes but a
> person would not choose.

#### What `store check --ipa` reads

- one `Payload/NAME.app`;
- the Info.plist keys the store reads;
- the id, version and build the project says;
- a program built for iPhones;
- the icon in `Assets.car`;
- the launch screen;
- the privacy manifest;
- an App Store profile;
- a signature by a distribution identity with this app's entitlements and none for
  development.

### An Android phone

**Your own phone:** Developer options and USB debugging on, then `adb install -r
out/NAME.apk` installs the debug-signed apk as it is.

**For Google Play** you need a key of your own, kept for the life of the app. Google Play
takes new apps only as an Android App Bundle (`.aab`).

1. Make the key, once:

   ```sh
   keytool -genkeypair -keystore release.keystore -alias release -keyalg RSA -keysize 4096 -validity 10000
   ```

2. Name the key in the project file:

   ```toml
   [android]
   keystore = "../keys/release.keystore"   # from the project file's folder; never in the game's
   key = "release"
   ```

3. Build the bundle, with the password in a variable:

   ```sh
   export FROST_KEYSTORE_PASSWORD=$(security find-generic-password -s release.keystore -w)
   frost store build android game.toml --out store
   ```

   **How you know it worked:** it prints the key's SHA-256 fingerprint, as Play Console
   shows it.

`frost store build android` makes the `.aab` with Google's `bundletool` (`brew install
bundletool`), signs it with Java's `jarsigner`, has bundletool validate it and writes the
apk signed with the same key beside it. The libraries stay stored on 16 KB in the apks
Play makes from it.

> **Note.** The password is read by the signing tools from that variable and is never
> written or printed.

To sign only an apk with that key, in place of the debug key:

```sh
apksigner sign --ks release.keystore --ks-key-alias release --out NAME-release.apk out/NAME.apk
```

Other stores and direct downloads take the signed apk. A Play developer account and the
upload are the developer's own.

Checked on 6 Dec 2026 with bundletool 1.18.3: `bundletool validate` passes, its
`build-apks` for an API 36 emulator gives a base and an arm64 split with the player stored
and on 16 KB, and `install-apks` plays the game.

## Saves and backup

A game's saves (`save.set`) are kept in the app's own folder. `ID` is the project's `id`.
Uninstalling the app removes them.

| Phone | Saves are in | Backed up |
| --- | --- | --- |
| iOS | `Library/Application Support/ID/saves`, where Apple asks an app to keep its data | Into the person's iCloud or computer backup, and back on a new iPhone |
| Android | `.local/share/ID/saves` in the app's files | The saves folder and nothing else ([details](#android-backup)) |

- **iOS, older engines.** An older engine kept saves under `.local/share`, which only the
  simulator allowed (a real iPhone refused every save with `E0604`); a save found there
  is moved once, at the first start.

### Android backup

The apk says what is backed up, on purpose (`res/xml/backup_rules.xml` up to Android 11,
`data_extraction_rules.xml` from 12): the saves folder and nothing else, so the player's
pictures are never sent to the person's Google Drive. `[export] backup = false` backs up
nothing of the game and moves nothing to a new phone, for a game whose saves must not
travel.

> **Note.** Cloud saves (iCloud key-value, Play Games saved games) are not the engine's:
> they are a store's service, an account and a key, which the engine never holds.

## Not done yet

- Uploading to either store: the developer's own, above. Signing for one's own iPhone is
  `--device --play`; `frost store build ios` signs for the App Store with the keychain's
  identity. `frost store build android` signs with the key the project names; nothing
  holds a password, an account or a profile.
- A frame that fills is given its shape once, when the player starts; the phone is held
  one way (`orientation`), so the screen does not change shape under it.
- Recording on a phone: the player plays and replays, it writes no recording. A run at a
  phone's shape is recorded on a desktop, by a tool over the protocol: `game.reset` with a
  `width` and `height`, the game played, then `input.history`.
- Android on x86_64 (an emulator image for Intel Macs), and a phone that is not arm64.
- Touch on iOS by a test: nothing can touch a simulator's screen without its window.
- `[export] backup = false` on iOS: an iPhone backs the saves up all the same.
- Cloud saves (iCloud, Play Games saved games): a store's service, not the engine's.
- An Android activity destroyed while its process lives (above).
- A frame rate hint to the system: under a cap the player draws fewer pictures, which is
  what saves the battery, but asks iOS for no `preferredFramesPerSecond` and Android for
  no `setFrameRate`, so the panel keeps its own rate. And the cap on a real phone is held
  by no test: only its count, with a clock of the test's own (docs/display.md).
- Sound has been built for both and not heard.

## Play a web export on your phone

`frost play site` also serves the export on your local network and prints an
`on your phone:` URL.

1. Connect the phone to the same network.
2. Open the URL. At a terminal it prints a QR for that URL; `--no-qr` leaves the URL
   alone.

> **Note.** This serves only the exported folder, with no development protocol. If no LAN
> address is found, the local URL still works.
