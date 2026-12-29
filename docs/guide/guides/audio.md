# Audio

Play sound effects and music from your scripts, and check what a game plays without
speakers. Every call is in the [sound reference](../../reference/sound.md).

Sound is output only. A script cannot read what was heard. A request to play is not kept
in the game's state, so it never moves a **checksum**, the 16-digit fingerprint of the
whole game at a step. What a recorded run asks to hear is still the same every time, and
the command line can list it or write it to a file.

## The sample

The [sounds sample](../../examples/sounds/game.toml) loops a music track and blips each
time a ball bounces, to the side the ball is on. Its two WAV files are written by its
`sounds/make.py`.

::: include examples/sounds/game.toml

::: include examples/sounds/bounce.luau
::: include examples/sounds-cs/bounce.cs

## Files

A game lists the sounds its scripts play under `sounds` in the project file: WAV files,
or Ogg Vorbis. An Ogg file of ten seconds or less is decoded whole when the game loads; a
longer one is decoded as it plays and can only be the music (`sound.play` of one is
`E0430`). On the web every Ogg file is decoded when the game starts, so every browser
plays the same samples a desktop does; `frost check` warns of a sound over three minutes in
a game meant for a browser (`W0437`).

## Effects

`sound.play("sounds/blip.wav", { volume = 0.8, pitch = 1, vary = 0.1, at = ball })`
plays a sound once.

- `volume` is 0 to 1 and `pitch` a speed, 0.25 to 4; outside the range is an error.
- `vary = 0.1` draws each play's pitch within a tenth of `pitch` from the game's seeded
  random, so a recording sounds the same every time (and the `math.random` numbers after
  it move).
- `at = entity`, or `x = 40`, pans a 2D play left or right by where it is against the
  camera. In 3D, `at` pans by the thing's side of the camera and fades it with distance:
  full within `near` metres, silent past `far` (`[sound] near` and `far`, 2 and 30 when
  left out).
- `player = 1` is heard by that player alone, in a game for several.
- At most 4 plays of one sound and 32 in all are heard; one more eases out the quietest.

A sound played once cannot be stopped or moved. For one that can, `sound.loop` returns a
handle: `h:set{volume, pitch, pan}` changes it and `h:stop()` ends it (`times = 1` plays it
once). There is no positioning beyond the pan and the distance fade.

## Music

`music.play("sounds/hum.wav", { volume = 0.4 })` loops one track, in place of the one
before: there is one music track at a time. `music.stop(1)` fades it out over a second,
`music.pause()` and `music.resume()` hold it and let it go on, and `music.volume(0.2, 2)`
moves its own volume over two seconds. `music.play("next.ogg", { crossfade = 1 })` fades from
one track to the next.

## Volumes

`sound.volume(level)` is the gain of everything heard and `sound.effects(level)` of all
that `sound.play` plays; volumes multiply. A settings screen's sliders write
`music.volume` and `sound.effects`.

`sound.mono(true)` sums everything heard to one channel, the same in both ears, for a
"Mono audio" switch in a game's accessibility settings; `sound.mono(false)` leaves left
and right as they are mixed, which is how a game starts.

## Hearing a run without speakers

```sh
frost run --headless --steps 240 --sounds game.toml
```

lists every request with its step, for the sample:

```text
sound: step 0 music sounds/hum.wav 0.4 1
sound: step 76 play sounds/blip.wav 0.8 1.0133123 0.9375
sound: step 76 haptic light
sound: step 228 play sounds/blip.wav 0.8 1.0491563 -0.9375
sound: step 228 haptic light
```

(the volume, the pitch as varied, and the pan: right at the right wall, left at the
left). `haptic light` is the buzz a phone gives with each bounce ([Game feel](game-feel.md)).

`--wav out.wav` writes what the run would sound like: 16-bit stereo at 48,000 a
second, the same bytes every run, and prints its peak (`peak: 0.488` here). A peak over 1
would be cut off by a real device, and `frost run` warns of it (`W0438`). `frost bench
--sound` mixes each step's sound as it measures. Over the protocol, `audio.requests`
answers the same list.

## Checks

```sh
frost check game.toml
frost test game.toml
frost run --headless --steps 240 --sounds game.toml
```
