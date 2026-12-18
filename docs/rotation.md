# Turning the phone: a frame that re-fills without starting again (design)

Status: a design, not built. What works today and what this adds are below. It is more
than a day's work because the frame is input: every surface that plays a recording again
(`frost test`, a seek, a snapshot, a copy, `change.test`, a web page's `?hold`, a network
peer) must reshape at the same step, or the checksums of games that never turn move.

## Today

- A game that letterboxes (`fit = "letterbox"`, the desktop profile) re-fits every frame
  to any window or screen shape: `Renderer::present` fits the frame inside the safe area
  each time it draws, so turning a phone shows the same frame, whole, unstretched.
- A game that fills (`fit = "fill"`, the phone, web and handheld profiles) is given the
  screen's shape once, when the player starts (`frost_player`'s `start`,
  `Session::filled`, `Session::resize`). Turned, it keeps that frame and is shown whole in
  the new shape with bars: no stretch and no restart, but no re-fill either.
- Fingers and the pointer are found in the frame where it is drawn, every frame
  (`Play::input`, `Pointer::in_safe`, `in_frame`), and the safe area is read every frame,
  so input is right after a turn.
- `orientation = "any"` lets iOS and Android turn the app; the default stays the frame's
  own shape until this lands, because a filling game started upright would otherwise get
  a narrow frame it keeps for the whole run.

- The frame's safe insets (`frame.safe()`, `[window] safe = "under"`) are taken when the
  player starts, input written at the head of a recording, and again whenever the phone
  gives others: a turn is what the system said at a step (`frost_remote`'s
  `activity.rs`, `Said::Safe`; `Session::turn_safe`), recorded there as
  `{ step = 40, event = "reshaped", safe = [L, R, T, B] }` under `[input] activity`,
  replayed at that step, kept by a snapshot, and told to scripts as `events("reshaped")`.
  The game is not started again. The frame's size is still taken once (below).

## What is missing

`Session::resize` (`crates/frost_remote/src/session.rs`) sets the size and calls `reset`:
the game starts again. A recording holds one frame (`[input] frame`), written at its head.

## Design

1. **A reshape is input.** A new recorded event, "the frame is W by H from step N", kept
   in the input history (`InputRun` gains `frame: Option<(u32, u32)>`, set on the run
   that starts at the step) and written in a recording as a stretch key:
   `{ steps = 40, frame = [390, 844], move_x = 1 }`. A stretch with no `frame` keeps the
   one before; `[input] frame` stays the frame at step 0. Old recordings read the same.
2. **`Session::reshape(width, height)`**, not a reset: sets `Game::size`, the painter's
   camera and its fill, the interface's frame (anchored nodes are laid out again at the
   next pass), what `frame.size()` answers, and drops the off-screen target. It takes
   effect at the next step boundary, like a reload (`to_step`), and records the event.
   The world itself is untouched, so the checksum moves only by what scripts and the
   interface do with the new frame, as on any run at another shape.
3. **Replay reshapes at the same step.** `step_recorded` applies a stretch's `frame`
   before stepping; seek, keyframes and snapshots carry the current frame (a snapshot
   taken after a turn puts the frame back too); `change.test` and copies play through it.
4. **The player re-fills on a turn.** `frost_player`'s `frame` compares the safe area's
   shape with the frame's, and when a filling game's screen turns (not every resize: a
   change of aspect past a small tolerance) calls `reshape` with `Session::filled` of the
   new shape. The web page already sends `frost_resize` on a turn (`index.html`).
5. **Network play.** A frame change is per peer, and the frame is game input: either it
   is sent as input like any other (each peer plays the others' frames as theirs), or a
   netted game keeps its start frame (refuse `reshape` while `[net]` plays, and say so).
   The second first.
6. **The insets turn with it.** Built, as an `activity` event and not a stretch
   key: `{ step, event = "reshaped", safe = [L, R, T, B] }`. The reshape of 1 to 3 is the
   same event with a `frame = [W, H]` beside or in place of `safe`, so a script hears one
   event for either.
7. **Then the default.** With 1 to 4 built, `profile = "phone"` defaults to
   `orientation = "any"`.

## Tests it needs

- A unit test of the recording format: a `frame` key read and written back.
- A fixture run that turns at step 120 (`fixtures/fill`'s label held to its corner)
  replayed by `frost test`, a seek past and back over the turn, and a snapshot taken after
  it, each to the same checksum.
- Every existing recording's checksum unchanged (`frost test fixtures`).
- The web page turned in headless Chrome (`a_phone_game_s_page_follows_the_window_as_the_phone_turns`
  in `crates/frost_cli/tests/web.rs` already turns it) asserting the frame's new size.
