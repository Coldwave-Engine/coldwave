---
name: frost-sound
description: Use when playing a sound on hit, adding music, setting volume, fading or positioning audio, or buzzing a phone (haptics).
---

# sound

Use when playing a sound on hit, adding music, setting volume, fading or positioning audio, or buzzing a phone (haptics).

| In a script | Does |
| --- | --- |
| `sound.play("hit.wav", { volume = 1, pitch = 1, vary = 0, at = entity })` | Plays a sound once. The table and its keys are optional: `volume` 0 to 1, `pitch` 0.25 to 4 (a speed), `vary` 0 to 1 (a fraction of `pitch`, either way); in 3D `near` and `far` too; `player = 1`: only that player hears it (see Sound) |
| `sound.volume(level)` | Sets the gain of everything heard, 0 to 1 |
| `sound.effects(level)` | Sets the gain of effects, including loops, 0 to 1 |
| `sound.mono(on)` | Sums everything heard to one channel (true), or leaves left and right as mixed (false) |
| `sound.loop("hum.wav", { volume = 1, pitch = 1, pan = 0 })` | Returns a handle: `h:set{volume, pitch, pan, cutoff}` changes supplied fields; `h:stop()` stops it. `at` may replace `pan`. `times = 1`: heard once, a sound that can be stopped. `cutoff = 380`: through a low-pass |
| `haptic.play("medium")` | Buzzes once in the hand, on a phone; with `{ player = 1 }`, of that player alone: `"light"`, `"medium"`, `"heavy"`, `"success"`, `"warning"` or `"error"`. See Haptics |
| `haptic.on(on?)` | Whether the game's haptics are on: true as a game starts. Given true or false, turns them on or off first, for a settings screen |
| `music.play("theme.ogg", { volume = 1, crossfade = 0 })` | Loops a sound as the one music track, in place of the track before |
| `music.stop(seconds)` | Stops the music, fading out evenly over `seconds` (left out, or held: at once) |
| `music.pause()`, `music.resume()` | Holds the music where it is, and lets it go on. Sounds play on. `music.play` lets go of a hold |
| `music.volume(level, seconds)` | Moves the music's own volume, 0 to 1, to `level` evenly over `seconds` (left out: at once). It outlasts the track |

### Sound

Sound is output: a script cannot read what was heard. Requests and playback
positions are outside the world and checksum; snapshots keep loop playback separately.

A sound is named as the project lists it under `sounds`: a WAV or Ogg Vorbis file. An
Ogg file over ten seconds is decoded as it plays: only `music.play` takes it. A volume
is 0 to 1 and a pitch is a speed, 0.25 to 4; outside its range is an error, not a
clamp. `vary` 0 to 1 is a fraction of `pitch`: `vary = 0.1` draws each play's pitch
within a tenth of `pitch` either way from the game's random source, so adding it to a script moves the `math.random` numbers after it.
`at = entity` or `x = 40` puts a play left or right by that world x against the
camera, once. In 3D, `at = entity` uses the thing's position relative to the viewing
camera at request time (`Follow` placed it at the previous step's end). Pan follows
distance along camera-right: behind-left stays left regardless of camera direction.
The distance fade multiplies `volume`: full within `near` metres, silent past `far`,
linear between. Defaults: `[sound]`, else 2 and 30; overrides in a play's table:
`near = 1, far = 12`. With several players the camera is the one the program shows
(`For`), and `player = 1` is heard by that player alone: the click of their own hit. A
loop takes it too, as it starts. Requests carry computed results: recordings sound the
same on every machine and in a browser. At most 4 of one sound and 32 in all are heard: one
more eases out the quietest, the oldest on a tie. A one-shot has no handle: for a
sound to cut off (a charge, a spoken line), `sound.loop(name, { times = 1 })` is heard
once, the samples `sound.play` gives, and ends; `times = 3`, three times through.
`sound.loop` repeats sample-exactly, independently of music and one-shots. Keep its
handle in `state`; `h:set{volume = 0.2, pitch = 1.5}` changes only supplied fields,
without restarting. `pan` is -1 to 1; `at` samples an entity's place when called
(supply volume too to update 3D attenuation). Silent loops still advance.
`cutoff` is a low-pass on the loop, in Hz: what is higher is heard less, 12 dB less an
octave (an engine note that opens with speed, a voice behind a wall). Set it every step:
the mixer eases it between, so a sweep has no steps. 0, or left out, is no filter.
`h:stop()` stops immediately; repeated stops and sets after stopping, or after a
loop with `times` ended, do nothing.
At most 32 loops run; starting another stops the oldest. They stop with their scene.
Snapshot restore brings back their positions, gains, cut-offs, times left and handles, even
after the request log wraps. Only handles explicitly kept in `state` enter its checksum.
The calls work at a script's top level too, which a reload runs again.

Volumes multiply. A settings screen's sliders write `music.volume` and
`sound.effects`. `sound.mono(true)` is its "Mono audio" switch, for a player who hears
with one ear: after the mix, both sides are the mean of left and right, music, loops and
pans included, until `sound.mono(false)`. A game starts with it off. `music.play("next.ogg", {crossfade = 1})` fades the previous track
out while the next fades in over one second, including streamed music. A new
transition replaces an older outgoing track. Omit `crossfade` for the old immediate
replacement. Fades are 0 to 60 seconds.

### Haptics

`haptic.play` asks for one buzz in the player's hand: `"light"` for a thing picked up or
a button touched, `"medium"` for a hit, `"heavy"` for a hard landing, and `"success"`,
`"warning"` and `"error"` for a goal reached, time running out and a move refused. Of
several asked for in one step only the strongest is felt, the last in this order. Any
other word is an error that lists the six. Online every phone buzzes, unless the call says
whose: `haptic.play("medium", { player = p })` for the one who landed the hit.

Haptics are output, as sound is: no request is in the world or its checksum, and none is
felt in `frost test`, nor while a game is moved to another step (a seek, a snapshot put
back). A computer has nothing to buzz with: `frost dev` prints a line for each a phone
would play. `frost run --headless` ends with how many there were (`haptics: 14 (light 9,
medium 4, success 1)`), `--sounds` prints each with its step, and `audio.requests` lists
them among the sounds.

An iPhone plays the system's impact and notification feedback of the same names. Android
performs its own haptic feedback: a tick, a click and a heavy click; its confirm and
reject from Android 11, before that a click and a heavy click; and a heavy click for a
warning, which it has no word for. So in an app the phone says how each feels, as in
other apps, and nothing is felt where the person turned haptics off in its settings; the
game needs no permission and is not told. In a browser it is `navigator.vibrate`, which
Chrome on Android has and Safari has not, once the page was touched: a short vibration of
the engine's own lengths. What the phone's settings do to that one has not been shown, so
offer a switch of the game's own there. A gamepad does not rumble yet.

`haptic.on(false)` is that switch, for a settings screen: `haptic.play` then asks for
nothing. The engine keeps no settings, so the choice is a save:
`save.set("settings", { haptics = haptic.on() })`, and in `on_scene`, where
`save.get("settings")` is not nil, `haptic.on` with what it kept.

A game played with others starts from the saves the game declares, not the player's own:
the switch and the volumes of sound a player chose in the menu are lost in the match, and
one changed in the match is changed for every player. What `haptic.on()` answers is not
the same on a player who joined late: do not write it into the world of such a game.

```toml
# Optional 3D `sound.play` range for `at`, linear between the two. Per-play `near` and
# `far` override these defaults.
[sound]
near = 2   # full within this many metres of the viewing camera
far = 30   # silent past this many metres
# Optional, in any game: a limiter on everything heard. Many sounds at once are turned
# down together for as long as they would sum past this part of full scale, where with
# no limit a sum over 1 is cut off, which crackles (`W0438`). The sum is then heard 5 ms
# later. Left out: no limiter. A browser's page has none yet and plays the sum as it is.
# limit = 0.8
```

