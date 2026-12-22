# Fusion: columns in place

A build plan, written on 18 Dec 2026 when the maintainers reopened the question. The
design is the one of docs/fusion-native.md ("10 Dec 2026: what the copies cost each
kernel, and the one way that keeps the rule"): the lent columns live in one buffer, the
door hands that buffer to the compiled code with its true length, and every load and
store stays checked against that one memory. Nothing here was built when it was
written; it was built on 21 Dec 2026, and what was built, where it differs from this plan
(the door hands over the world; a heap module keeps the columns it may write), is in
`world-arena.md`, "As built", and docs/fusion-native.md. Three things found
while planning change what the earlier notes say, and they come first.

## What was found

1. **Safe Rust cannot read one buffer of bytes as `&[f32]`.** The door takes
   `&mut [u8]`. The world's accessors hand out `&[f32]`, `&mut [i32]`, `&[bool]` and
   their kin (`World::column_f32` and the rest, about 190 calls outside `frost_core`:
   render 21 files, script 9, remote 7, physics 2, anim 1, ui 1). The standard library
   of the toolchain (1.99.1) has no safe way from `&[u8]` to `&[f32]`: `align_to` is
   `unsafe`, and the safe ones (`as_chunks`, `as_flattened`) only go between `[u8]` and
   `[[u8; 4]]`. So "columns by index in one arena, safe Rust throughout" holds only if
   the accessors stop handing out typed slices and hand out a view over rows of bytes.
   The other two ways are not ours to take: a cast in `frost_core` is a new `unsafe`
   (a thirteenth exception), and `bytemuck` is a new dependency of `frost_core`.
   This plan takes the safe way. It is the larger half of the work.
2. **A step that asks the engine needs the door's file changed.** While C runs, the
   door holds the buffer; when the game's code asks the engine, the answer reads the
   world (`answered` in `fusion_room.rs`). Today those are two things. In place they are
   one: the buffer is the world's. `fusion_native.rs` would have to hand the callback
   the world again and not a slice. No new block and no new file, but two of its six
   blocks change what they make, and its "Memory" and "Host" facts are reworded. That
   is the maintainers' to allow (DISCIPLINE §2, the tenth exception). A step that asks
   nothing needs no change there, so the plan lands those first and stops before the
   door's file until the maintainers say.
3. **A page already lends in place.** `web/fusion.js` gives the game's module the
   player's own memory, and `FusionHost` lends the world's columns where they are
   (`lent.rs`). The note of 10 Dec says a page "should keep its copies at first"; it has
   none. A page stays as it is.

## What was measured (18 Dec 2026)

`scripts/fusion-bench --rounds 3 --only fusion,door`, 240 steps, medians of three, ms a
step, 100,000 rows. Load 27.8 before and 19.3 after: **ROUGH**. Every kernel ended on
one checksum in all three rounds.

| kernel | whole step | machine code | copy in | copy out less marks | marks | statics kept | handed out | step alone (tape) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| integrate | 0.0679 | 0.0175 | 0.0268 | 0.0136 | 0.0097 | | | 0.018 |
| bounds | 0.0988 | 0.0330 | 0.0276 | 0.0278 | 0.0098 | | | 0.034 |
| branchy | 0.0938 | 0.0509 | 0.0203 | 0.0124 | 0.0098 | | | 0.055 |
| nested | 0.1021 | 0.0688 | 0.0175 | 0.0058 | 0.0099 | | | 0.069 |
| table | 0.1324 | 0.1073 | 0.0142 | 0.0001 | 0.0097 | | | 0.109 |
| text | 0.0173 | 0.0020 | 0.0051 | 0.0001 | 0.0097 | | | 0.003 |
| maths | 0.1454 | 0.1212 | 0.0142 | 0.0000 | 0.0097 | | | 0.124 |
| fill | 0.0469 | 0.0345 | 0.0000 | 0.0000 | 0.0098 | 0.0020 | 0.0156 | 0.018 |
| arrays | 0.0367 | 0.0229 | 0.0000 | 0.0001 | 0.0097 | 0.0035 | 0.0318 | 0.024 |
| vectors | 0.0910 | 0.0264 | 0.0270 | 0.0273 | 0.0098 | | | 0.027 |
| sums | 0.0541 | 0.0170 | 0.0135 | 0.0136 | 0.0097 | | | 0.018 |

The whole step is the `fusion` span; `fusion.saves` (handed out) is timed after it and
is not inside it. `fusion.out` as printed holds the marks; the table takes them out.

Vigil (`fixtures/csharp/vigil`, exported with Fusion's machine code, `frost bench
--steps 3732`, three processes, load 9.7: ROUGH; 22 things): step 0.0073, `fusion`
0.0047, machine code 0.0028, copy in 0.00042, copy out 0.00033 of which marks 0.00013,
statics kept 0.00042. The same game under .NET's runtime: `csharp` 0.0061. Both ended on
`59781056dae4fd59`.

A scratch program (not kept; load 6.6, the least of seven) timed the parts on 100,000
`float` rows: copy in 0.0047 ms a column, copy out with the one not-a-number 0.0067, the
not-a-number scan alone (`odd32`) 0.0066. The same loops over rows of four bytes
(`f32::from_le_bytes`) and over `&[f32]`: `x += vx * dt` 0.0082 against 0.0083, a sum in
order 0.0491 against 0.0493, the scan 0.0066 against 0.0066.

## What in place removes, and what stays

- **Removed: the copy in**, all of it. As a share of the whole step: integrate 39%,
  vectors 30%, text 29%, bounds 28%, sums 25%, branchy 22%, nested 17%, table 11%,
  maths 10%, fill and arrays nothing. Vigil: 0.0004 ms of 0.0047, 9%.
- **Not removed: the copy out, in practice.** The rule of one not-a-number must still
  read every row of every column the step may write, and the scan alone costs what the
  copy with the rule in its loop costs (0.0066 against 0.0067 ms a column). So
  "copy out less marks" stays about as it is. This is smaller than the note of 10 Dec
  hoped ("the copy in and the copy proper of the copy out").
- **Stays: the marks** (0.0097 ms at 100,000 rows whatever the step does), the statics
  kept in case the step stops, and the statics handed out.
- So integrate goes from about 0.068 to about 0.041 ms, bounds 0.099 to 0.071, Vigil
  0.0047 to 0.0043. The player's part of integrate would still be over half of it.
  What would take the rest is not this plan: the not-a-number rule kept by the compiled
  code as it stores, and a whole-column mark kept as one number.
- One thing seen that is not about copies: `sums.cs` only reads `X` and `Vx`, and its
  description says it may write both (`writes Body Body.vx Body.x`; `Slice` on a span
  counts as a write in `dotnet/Written.cs`). It pays 0.0136 ms a step, a quarter of it,
  for a copy back of what it never wrote. (Since the same day `Vector128.Create` of a
  column's `Slice` is a read, and `sums` copies nothing back.)

## The storage change in `frost_core`

**The arena** (new file `crates/frost_core/src/arena.rs`, no `unsafe`): one `Vec<u8>`
for the world. A numeric column (`f32`, `f64`, `i32`, `u32`, `bool`) is a run of rows in
it, least byte first, a `bool` one byte (0 or 1). Text columns stay `Vec<String>`:
a step is never lent text. The world's own lists (`rows`, `row_of`, `generations`), the
change ticks and the stamps stay where they are: compiled code must never reach the
world's index, so the three lists a step may take are still copied in (read only, small).

- *A part's block.* The numeric columns of one `Store` sit together in one block with
  room for `capacity` rows each, every column on a 16-byte boundary. `Store` keeps the
  block's start and capacity; `Column` (in `column.rs`) becomes `Str(Vec<String>)` or
  `Rows { kind, offset }`, the offset inside the block.
- *Growth.* A push past `capacity` takes a new block of twice the rows at the arena's
  end, copies the columns over, zeros the old block and puts it on a list of free
  blocks by size. The `Vec<u8>` itself grows by `resize`, zeroed. When more than half
  the arena is free blocks it is packed, between steps. Addresses are taken after the
  world stops changing, as today, so a move is never seen by a step.
- *Row removal.* `Store::remove` copies the last row over the removed one in each
  column and zeros the last row. Spare room is always zero, so nothing of an earlier
  step can be read back from it.
- *The head.* The module's own 64 KiB, the step's arena, the statics area and its room,
  the loan's words and the tables must be below the columns in the same buffer, from
  address 0 (`fusion_room.rs`, the layout at its top). So the arena has a head of so
  many bytes that the world keeps zero and never reads: `World::head(bytes)` makes it,
  moving the blocks up when it grows (rare: the statics area doubles). A world with no
  native Fusion host has no head.
- *The head is not part of the world's value.* `World::clone`, snapshots, checksums and
  compares leave it out; a clone's head is empty and takes no memory until written
  (`vec![0; n]`). The statics area is the only part of the head that lasts between
  steps, and a world can be put back from a copy under a running host (`snapshot.rs`,
  `net/live.rs`). So the room keeps its own copy of the used statics area, taken after
  each call (it is `Room::before` today, taken before each step: one copy either way),
  and writes it into a head it finds empty (`World::head_made`, a count).
- *Views in place of slices.* `World::column_f32` returns `Rows<'_, f32>` and
  `column_f32_mut` returns `RowsMut<'_, f32>` (the same for the other four kinds, and
  for `Taken`): `len`, `get(row)`, `set(row, value)`, `iter()`, `update(|value|)`,
  `to_vec()`, `copy_from(&[T])`, and `as_ptr`/`as_mut_ptr` for the hosts that lend
  (`lent.rs`; making a raw pointer is safe). Inside, a view is `&[[u8; N]]` and each
  read is `from_le_bytes`: measured above at the speed of a typed slice.
- *Two columns at once.* `Taken` already gives one column at a time. Where one function
  writes two (`world/between.rs`, `world/places.rs`, the physics write-back),
  `Taken::pair` gives two views by `get_disjoint_mut` over their byte ranges.
- *Snapshots.* `world/bytes.rs` writes a column as its count and its rows, least byte
  first: the same bytes as today, read from the arena. The format does not change and a
  snapshot made before loads after. A `bool` row that is not 0 or 1 is refused on load
  as today.
- *Checksums.* `Column::hash_into` feeds the same bytes in the same order (every
  not-a-number as one, `data::bits32`). No recorded game's checksum may move; one that
  does is a fault of the change, never a new expectation.
- *Alignment.* A `Vec<u8>` promises no alignment. The arena keeps a pad of 0 to 15 bytes
  so that its first used byte is on a 16-byte boundary (checked by address after every
  growth, moved with `copy_within` if it is not), and the door is handed the slice from
  there. .NET's host is handed `float*` into it and needs this too.

## The change in `fusion_room.rs` and the door's caller

- `Room::memory` goes. `Room::step` asks the world for the head it needs
  (`World::head`), writes the loan's words, the kept numbers, the ring, the tables and
  the three lists into the head as today, and writes each column's address in the arena
  into the table: `World::place(component, field)`, start and bytes, replaces
  `Room::places`. The `fusion.in` span is then the lists alone.
- `back` keeps its marks (`World::take_columns`) and becomes a pass in place over the
  columns the step may write: `one_nan32`/`one_nan64` where `odd32`/`odd64` say so, and
  a `bool` column's bytes made 0 or 1 (a module can store any byte; the checksum and
  the snapshot must see what .NET's host leaves). Columns it only reads are untouched.
- Before a call that reads the world (`READS`) nothing is copied back: the step's
  writes are already there, as under .NET. `fusion_again::Columns` (kept before a step
  that may run again) works on the world's columns and does not change.
- `FROST_FUSION_TAPE` writes the whole buffer, which now holds every numeric column of
  the world. The tape's format is the same; it is larger.
- **A step that asks nothing** (its library is built without `-DFROST_FUSION_ENGINE`;
  the description gains an `asks` line, and one without it counts as asking): the room
  takes the arena out of the world (`World::lend() -> Vec<u8>`, the world's numeric
  columns absent meanwhile), calls `Door::call(&mut arena[..end], ..)` exactly as today
  with an answerer that refuses, and gives it back (`World::give_back`), also when the
  call panics. `fusion_native.rs` is untouched.
- **A step that asks the engine** (Vigil): the answer needs the world while C holds the
  buffer. `Door::call` would take the world, keep its address in `Lent` in place of the
  buffer's, and in `asked` make `&mut World` where it makes the slice. Two facts keep
  it sound, both checked and neither trusted: while lent, `Arena::grow` and
  `World::head` panic (the door already catches a panic, refuses the call and raises it
  after C returns), and after every callback the door compares the arena's address and
  length with what C was told and ends the process if they differ (a world replaced
  whole inside an answer; no code does it). **Not to be built until the maintainers
  allow the change to that file.** Until then such a step keeps its copies.
- The 4 GiB limit is the whole arena's, not one step's loan: the error of
  `Room::step` says so, and such a world falls back to copies.

## What compiled code can then reach

Today: its own copies. In place: every numeric column of the world and the arena's
spare room, all inside the one checked memory; never a pointer, a length, the world's
lists, text or code. A fault of the emitter could then spoil a column the step was not
lent, silently. The oracles against .NET and the recorded games are what would show it.
The stricter variant (only the lent parts' blocks in the stretch handed over) needs an
order of blocks per step and is left out.

## The web

Nothing changes. The page's module shares the player's memory and is lent the world's
columns where they are; with the arena those are addresses inside it. `lent.rs` takes
its pointers from the views. Its byte-a-row copies of `bool` columns (`Lent::truth`) go,
for the page and for .NET, since a `bool` column is then bytes already; `give_back`
makes them 0 or 1 in place.

## The order of landable steps

Each step lands alone, and after each every recorded game replays to its kept checksum
(`frost test` over `fixtures/`, `stress/`, `docs/examples/` and the ports), unchanged.

1. **Views over today's storage.** `Rows`/`RowsMut` wrap the `Vec<f32>` and its kin as
   they are; every caller of `column_*` and `Taken` moves to them. Mechanical, about
   190 calls. No behaviour changes. `frost bench --check` on `stress/` shows no step or
   draw slower than its budget.
2. **Rows as bytes, a `Vec` a column.** `Column::F32(Vec<f32>)` becomes rows of
   `[u8; 4]` (a `bool` a byte). Only `column.rs`, `world/bytes.rs`, `world/keys.rs` and
   the views change. Snapshots are byte for byte what they were (a test holds this
   against snapshots made before the step). The `bool` copies of `lent.rs` go.
3. **The arena.** Blocks, growth, removal, packing, the pad, `Clone` by hand. Only
   `frost_core`. Property tests against a model (below).
4. **The head, and the room in it, still copying.** `Room::memory` becomes the world's
   head; columns are still copied into the head's end. Proves the head, the statics
   copy and a world put back under a running host, with nothing else moved.
5. **In place for steps that ask nothing.** `World::lend`, `World::place`, the `asks`
   line. The kernels gain here; `fusion_native.rs` is untouched.
6. **In place for steps that ask**, only with the maintainers' yes to the door's file.
7. **The copies' code is removed** for the routes that no longer use it, the notes in
   docs/fusion-native.md are corrected (the page, the copy out), and the benchmark's
   table is measured again.

Steps 1 to 3 gain nothing by themselves and are most of the work and the risk. If the
measured gain above is not worth them, the place to stop is before step 1.

## The tests that prove it

- *Every recording replays* to its kept checksum after each step, on the desktop and
  in the web player's tests; no expectation is written again.
- *Snapshots*: a snapshot made by the commit before each of steps 2 and 3 loads, and
  one made after is the same bytes (`world/bytes.rs` tests, with kept files).
- *The arena against a model* (`arena.rs` tests): a seeded run of spawns, despawns,
  inserts, removes, sets and head changes on the arena world and on plain `Vec`s; after
  every operation each column reads the same, spare room and freed blocks are zero, no
  two blocks overlap, and the first used byte is on a 16-byte boundary.
- *Marks*: `columns_taken_together_are_marked_as_columns_taken_one_by_one` and the
  `written_since` tests pass unchanged.
- *The oracles*: `crates/frost_script/tests/fusion_oracle`, `tests/fusion_native.rs`
  (the door's tests: an index outside a column eleven ways, stops, not-a-numbers in a
  written and in a read column, two games on two threads) and `frost_cli`'s
  `fusion_native` pass unchanged. New: a step that stores 2 in a `bool` column leaves 1;
  a step stopped part way leaves what it wrote, as .NET does; a module made to write
  one row past its column stops on its line (the emitter's compare) and, with the
  compare taken out in a test build, writes only inside the arena and the oracle
  against .NET names the row.
- *A world put back under a host*: a game with static fields rewound to a snapshot and
  played on ends on the checksum it ends on today (step 4).
- *The tape*: `replay.c` leaves the same bytes for every kernel.
- *The layering test* (`frost_cli/tests/layering.rs`) names no new file with `unsafe`.

## The risks

- **Every game runs on the storage.** A fault in steps 2 or 3 is a fault in every game.
  The model test and the recordings are the guard; the steps are kept apart so that a
  checksum that moves names one step.
- **Speed outside Fusion.** Views measured equal in three loops; the renderer's and
  physics' real loops are not measured until step 1 is built. `frost bench --check` and
  `scripts/scoreboard` are the gate. A loop that is slower is a finding.
- **Memory.** A head of the step's arena (8 MiB) and the statics area with its room
  (12 MiB for Vigil) is address space in the world's one allocation. It is untouched
  zero pages until written, as it is in the room today, but a move of the arena copies
  what was touched.
- **The reach of an emitter fault** is wider (above).
- **The statics area in the head** is the least certain part of the design: step 4
  exists to prove it alone.
- **The gain is modest.** At most 0.028 ms a step at 100,000 rows of four columns, and
  0.0004 ms for Vigil. The copy out does not get cheaper.
