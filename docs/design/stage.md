# The Stage: many hands on one live world

Written on 22 Dec 2026, as it was built. `docs/party.md` shows how to use it.

## What it is

Agents work in copies of the game, each in a folder with a game of its own. The Stage is one more
copy, held by nobody, whose files are the game's with every copy's changes on them, and whose game
is always running. It lands nothing. Tests and proof stay where they were, at `copy.land`.

## Why any order gives one result

An edit is `{hand, n, clock, first, seen, at, to}`. The hand is the copy. `at` is a place: a file,
or by its keys a thing, a part, a field, a function. `to` is its new text, or gone, or as the game
has it. A hand writes only its own slot of a place, and a slot keeps the edit with the greatest `n`.
Joining two states is that maximum, so an edit that comes late, twice or out of order changes
nothing (`stage/edits.rs`).

A file of the Stage is a function of the game's file and the edits that stand in it
(`stage/view.rs`). It reads no clock on the wall and remembers nothing.

- One field: the edit with the latest (clock, hand) shows. `under` names every hand.
- A text of several lines (a function, a file that is not read by pieces): every hand's lines, but
  a run of lines a later hand changed too shows the later's, and the other waits.
- Taken away: away, unless another hand has an edit there or inside it that the taker had not seen.
- New: after the piece it was put after. Several after one piece are in the order each was first
  put there (`first`), so tuning a new thing does not move it, and the game need not start again.

The clock counts looks at the folders that found something. Two saves found by one look are of one
time, and the hand's name decides.

## How it keeps up

1. A command that names the Stage arrives. The game's own session looks at every folder: a `stat` a
   file, and a read of what moved (`stage/look.rs`). It is that session that lands, rebases and
   drops, so a look never sees one half done.
2. What moved goes to the Stage's thread, and the command after it. The person's game goes on.
3. That thread makes the edits (`stage/pieces.rs`), and tries all that is new at once: it writes the
   files, has the running game take them in, and plays 60 steps aside (`stage/world.rs`).
4. When that fails, the files and the game are put back, and it tries each half by itself, down to
   the one file of one hand that is wrong. That one waits with its reason. It is tried again when
   something else joined.

A swapped script keeps its `state`, and a field of a named thing is written into the running world.
So is a thing or a part added or taken away, on the Stage alone, with the model it draws loaded then
(`held.rs`, `writes`): starting the game again and playing it to its step costs more the later the step.
The running game is then not the one a start from these files would be: a script's `on_scene` has not seen
the new thing. When a step fails so, or the change cannot be written (a model with bones, a new
component), the game is started again and played to its step, as for any other copy.

## Where it differs from landing

Both read a file by the same pieces. A landing refuses what two copies changed two ways; the Stage
shows one and names both. Two copies that each add a script to one `scripts` list are both on the
Stage, and the second to land clashes on that line and must rebase.

## A copy that follows the Stage

Its folder shows what the Stage shows (`stage/follow.rs`). It is brought up to date before each command
that reaches the copy, so nothing moves under an agent that is thinking, and a folder is never written
by a clock. No one owns a thing: whoever made the tent, another's tint of it comes into its maker's
folder, and of one field the later word shows in every folder.

- **Its own is kept apart.** What the hand did is the folder's file, but where that shows another's word, a
  text beside it (`Follow::over`). `Copy::work()` reads it, and it is the one thing listed, tested, landed
  and told to the Stage. So a landing holds one hand's work, whatever its folder shows.
- **The base** is the game with others' changes, but at the hand's own places what it started from. A value
  written over another's that the hand had read moves the base there: it is a change of that value.
- Only what the Stage's game has taken in is given, and only once it has taken in the hand's last save. The
  person's session never waits for the Stage's thread.

### A save never undoes others' work silently

An editor saves a whole file, and may have read it forty changes ago. So every version the folder ever had
is kept (`stage/versions.rs`), as steps: each place that changed, its text before and after, and whether the
hand or others did it. A save is read place by place:

- A place that is as it was before others changed it is an old text, and theirs stays. Unless the same
  save has something that only came later: then the hand had read that version, and means it.
- A text of several lines is compared with the version it is nearest to and merged by lines from there.
- What would have been taken back is given back into the file, and `copy.events` says so once a place
  (`kept`): whose change, what the save had, what stands. Only when that event was handed to the hand,
  and the file had the change back, is the same save again its word. An editor that saves an old text ten
  times by itself undoes nothing. The other hand is then told (`over`).

The rule errs to one side: a hand that means an undo at once must save twice. No command edits a field of a
file by name; one that did would need no such second word.

### Files that move while they are written

- A file is given by putting the one there aside, whatever it holds by then, and linking the new one into
  the free name. A save that came between stays, and what was put aside is read again at the next command:
  an editor that had it open writes there still.
- The record is on disk before the folder is written: a session that ends between finds an old text, not
  a change of the hand's.
- A file emptied within the last second is one being written. A scene or a script that breaks off in the
  middle is told to no one, waits with its reason, and lands nothing until it is saved whole.

A change made on another copy's change cannot land before that one does (`E0477`): the game's files do
not have what it changes. The clash is by lines in a script, so a line put right beside another's that
has not landed waits for it too.

A page that shows it needs nothing more of the engine: `demos/stage` draws the Stage by `copy.stage` and
`frame.capture {copy: "stage"}`, with the name of the last hand on each thing.

## What `copy.make {of}` still does

A together copy shows chosen copies, not all, plays them from the start of the recording, and is
refused when two of them clash (`E0477`), which tells before landing that they will. The Stage does
none of the three. To take it out: `copies/together.rs`, `of` in `copy.make`, `Copy::of` and its row in
`copy.list`, `E0552`, `tests/together.rs`, and its part of `STATE.md` and the reference; and whoever
used it for the clash would ask `copy.stage` for `under`.
