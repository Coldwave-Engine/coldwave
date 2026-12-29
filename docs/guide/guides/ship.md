# Ship your game

This page takes a finished game to every place it goes: a desktop, the web, an iPhone, an
Android phone and the two stores. The game is not changed on the way: the same input
plays to the same checksum on every platform Coldwave tests ([see Status](../status.md)),
so what you tested is what ships.

::: assumes
A game that plays in `frost dev` and passes `frost test` ([Your first game](../start/first-game.md)).
:::

## Before you export

Give the game an `id` in `game.toml`:

```toml
title = "Lanterns"
id = "com.example.lanterns"
```

Its saves are kept under the `id` on every platform, and on a phone it is the app's id,
so choose it once: a new one leaves players' saves behind. The `title` names the
program, the page and the app.

Then ask what this machine has:

```sh
frost doctor game.toml
```

It prints one line a check, for the web, iOS and Android among the rest: `ok`, or `FIX`
with the command or link that fixes it. `frost doctor --why NAME` explains one check at
length.

## A desktop

```sh
frost export desktop game.toml --out desktop
```

This writes a folder for the system you are on: the player, named after the game, with
the game's files beside it. A double click starts it. The folder is the game: zip it and
send it. There is no installer and the player is not signed: on another Mac, macOS
refuses to start a downloaded copy until its download mark is taken off
(`xattr -dr com.apple.quarantine FOLDER`), so say so to whoever you send it to. Saves go in the system's folder for a person's data.

macOS on Apple silicon is fully tested. Linux is tested on Ubuntu 24.04 on arm64 with no
graphics card: the tests pass there and an exported desktop player runs, but a real GPU, a
window and sound from a device are not tested yet ([what works today](../status.md#linux)).
Windows is early: the engine has been run there by hand, as an experiment, and a game in C#
does not build there yet. Reports are welcome.

## The web

```sh
frost export web game.toml --out web
frost play web
```

`frost export web` writes a folder any static web host serves: `index.html`, the game's
files in `game/`, and two builds of the player, `gpu/` for browsers with WebGPU and `gl/`
for those with WebGL2. The page picks the one the browser can run, and the export prints
what each kind of browser downloads. `frost play web` serves the folder on this machine
and prints its address: open it, click the game and play. To publish, upload the folder
as it is. Saves are kept in the browser, under the game's `id`.

A `frost` built from source builds the web players the first time you export for the web,
which needs the Emscripten SDK and takes some minutes; `frost doctor` says what to
install.

### Accounts and a shop

`frost add shop` writes `shop/` beside the project file: accounts kept by a passkey (no
password, no mail address), a shop paid through Stripe's own checkout, and signed hooks to a
server of yours. It is one Cloudflare Worker with one database, and a script of the game's page,
which the project file then names (`[web] script = "shop/game.js"`), so every export has it.
Nothing of it is in the player, and the game's `id` ties a sale to the game.

```sh
frost add shop           # in the game's folder; game.toml needs an `id`
node shop/local.mjs      # the shop alone here, with pretend money
node shop/local.mjs web  # and with the game `frost export web` wrote into web/
```

`shop/README.md` has the calls, the steps to put it online and what only you can do (the
Stripe account, its keys, the web address). What a player owns reaches the game through the
relay's [connect token](relay.md#the-connect-token). Run `frost add shop` again with a newer
engine to take its repairs: `shop.toml`, `wrangler.toml` and `game.js` stay yours.

## iPhone

```sh
frost export ios game.toml --out ios --play
```

This writes `ios/NAME.app` for the iPhone simulator, installs it in the booted simulator
and starts it. With none booted, it boots the newest iPhone Xcode has, with no window.
It needs Xcode.

For your own iPhone, add `--device`:

```sh
frost export ios game.toml --out ios --device --play
```

The app is signed with your development identity and a provisioning profile that lists
the phone, both made by Xcode, then installed and started; what the game prints follows
in your terminal until it ends. `frost devices` says whether the phone is ready, and
what to do when it is not.

## Android

```sh
frost export android game.toml --out android --fetch --play
```

This writes `android/NAME.apk` for arm64 phones on Android 8.0 and later, installs it
and starts it: on a phone with USB debugging on when one is connected, else in an
emulator started with no window. `--fetch` fetches, once, the Java libraries the app is
built with. The apk is signed with a debug
key, which your own phone takes and no store does. It needs the Android SDK with
platform 36 and the NDK. `frost devices --pair` connects a phone over Wi-Fi, from
Android 11. The apk is tested in the emulator; no real phone yet.

A `frost` built from source builds the phone players the first time, and `frost doctor`
says what that needs.

## A game for touch

On a touch screen a finger is the pointer, and every game gets touch controls made from
its actions: a stick for its axes and a thumb button for each button. A game that lays
out its own writes `[input] fingers`, up to four slots that are each a stick or a button,
as [Input](input.md#fingers) shows.

## The stores

First ask what a store still needs:

```sh
frost store check ios game.toml
frost store check android game.toml
```

Each lists what is missing, with its fix: an id of your own, a version and build number,
an icon, the SDK, a signing identity, Google's `bundletool`. It builds and sends nothing.
The store's numbers and icon go in `game.toml`, and Google Play's signing key too:

```toml
[export]
version = "1.0"         # what the store shows
build = 1               # raise it before each upload
icon = "art/icon.png"   # a square PNG, 1,024 pixels a side

[android]
keystore = "../keys/release.keystore"   # outside the game's folder; keep a copy
key = "release"
```

With no icon, the export makes one from the title, which a store takes but you would not
choose. When nothing is missing:

```sh
frost store build ios game.toml --out store
frost store build android game.toml --out store
```

For the App Store this writes `store/NAME.ipa`, signed with your Apple Distribution
identity and an App Store profile, then checks each thing App Store Connect needs in it.
For Google Play it writes the `.aab` and an apk signed with your release key, whose
password it reads from `FROST_KEYSTORE_PASSWORD` and never writes down. The upload is
yours: the engine holds no account, key or password.

## How you know it worked

```sh
frost test --exported game.toml
```

exports the game for the desktop with its recording, plays it to the end of the
recorded run, and fails at the first step where the exported game goes another way.
`frost test --exported web game.toml` plays the page too, in headless Chrome. Then by
hand: the desktop folder starts with a double click, the page `frost play` serves plays,
`--play` puts the game on a simulator, emulator or phone, and `frost store check` lists
nothing missing.

## Where next

- [A game on a phone](../../export.md): phones and stores in full, with
  `profile = "phone"`, the safe area, icons, what each store asks, and saves.
- [Export in the editor](../../editor/export.md): the desktop and web exports, with the
  checks shown before the game leaves.
- [What works today](../status.md): where a game runs, and how well.
- [Input](input.md): the pointer, fingers and touch controls.
- [A page that drives a web export](../../web-page.md): a site's own script around the game.
