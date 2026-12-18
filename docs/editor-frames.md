# The playing game in an editor: `frame.show`

An editor on the same machine as the engine shows the playing game at the screen's pixels
and its full rate with `frame.show`, in place of a `frame.capture` PNG for each picture.
The engine draws each frame and copies it, on the graphics card, into one of
three pictures it shares with the editor; nothing is read back, encoded or sent but a
small answer. macOS only, for now: the pictures are IOSurfaces. Anywhere else the command
is refused with `E0209`, and the editor keeps `frame.capture`.

Measured by the spike on 7 Dec 2026 (Embers at 1608 by 905 in the editor): 58 to 60
pictures a second, a picture 9.5 ms old at the median (20 ms on the PNG path), the
editor's processes at about a third of the CPU they used with PNGs.

## The command

`frame.show {width?, height?, fill?}` answers
`{surfaces, shown, width, height, step, behind, view, view_projection?, game_rect?, took}`:

- `surfaces`: the ids of the three pictures (`IOSurfaceID`). They stay the same until the
  frame's size changes (the game's frame, or `width`/`height` with `fill`), when three new
  ones are made and the old ids are let go.
- `shown`: which of them to show now. Show `surfaces[shown]` as it is: 8-bit RGBA
  (`'RGBA'`, 4 bytes a pixel), rows from the top, `width` by `height`, the frame's own
  pixels (the same as `frame.capture`'s picture of that step, pixel for pixel).
- `step` and `behind`: the step the shown picture is of, and how many steps that is behind
  the game. The engine does not wait for the card: each call copies the frame it drew
  and answers the picture the call before copied into, which the card has finished. The
  first call after the pictures are made answers its own frame, waited for, and the call
  after it shows that picture again.
- `view`, `view_projection`, `game_rect`: as `frame.capture` says them, of the shown
  picture, so overlays line up with it.
- `took`: `{draw, copy}` in milliseconds, not part of the game.

The engine writes a picture again two calls after it was shown, so the editor must have
put a picture on the screen by then: show it in the same frame as the answer comes.

## What the editor does

1. Call `frame.show` once a frame of its own (or once a step while the game plays), with
   `fill`, `width` and `height` when its viewport is not the frame's shape.
2. When `surfaces` changes, look each id up once with `IOSurfaceLookup` (a program of the
   same user on the same machine finds it) and keep the three; release the old ones.
3. Put `surfaces[shown]` on screen as a layer's contents (`CALayer.contents` takes an
   IOSurface) or as a Metal texture. The spike placed that layer in a native view under
   a transparent webview, so every HTML overlay stays on top.
4. On `E0209`, or a remote engine, keep `frame.capture` (with `behind` and `unless`).

The surfaces are made global (`kIOSurfaceIsGlobal`), which Apple deprecates but honours.
Handing them over by mach port (`IOSurfaceCreateMachPort`) over a channel the editor opens
is the way that is not deprecated, and is left to do. The code that makes them
is `crates/frost_gfx/src/iosurface.rs`, the one file allowed `unsafe` and `target_os` for
it; `crates/frost_remote/tests/show.rs` and `frost_cli`'s `tests/serve.rs` hold the
pictures to `frame.capture`'s, the second from another process.
