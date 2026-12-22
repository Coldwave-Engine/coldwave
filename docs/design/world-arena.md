# The world's columns in one arena

Written on 21 Dec 2026, after the maintainers' decision of that day: Fusion's column
copies go by changing how the world stores columns, in safe Rust, and not by a new
`unsafe` file. The build plan is `docs/design/fusion-in-place.md` (18 Dec 2026): its
seven steps, its tests and its risks stand. This note is the design in short, answers
what that decision asked, and corrects the plan where the code has moved since. The
door's file hands its callback the world, which the maintainers allowed the same day
(below, "The door").

## Today

`frost_core::World` keeps a `Store` a component, and a `Store` keeps a `Column` a field:
`Vec<f32>`, `Vec<f64>`, `Vec<i32>`, `Vec<u32>`, `Vec<bool>` or `Vec<String>`
(`column.rs`), every one an allocation of its own. Beside them the store keeps the slot
of each row, the row of each slot, a change tick and a stamp a row, a version a column
and the journal of writes. The accessors hand out typed slices (`column_f32` gives
`&[f32]`; with `Taken`, `slots`, `rows_by_slot` and `uses`, 240 calls in 65 files
outside `world/`).

A step under Fusion's machine code runs in one buffer of bytes that `fusion_room.rs`
owns. The columns the step takes are copied into it and those it may write copied back.

## The arena

One `Vec<u8>` a world. A numeric column is a run of rows in it, least byte first; a
`bool` is one byte, 0 or 1. Text stays `Vec<String>`: no step is lent text. The world's
lists (rows, slots, uses), ticks, stamps and journal stay where they are: compiled code
must not reach the world's index, so the three lists a step may take are still copied
in, read only.

- **A part's block.** The numeric columns of one store sit together, each with room for
  `capacity` rows and each on a 16-byte boundary. The store keeps the block's start and
  capacity; a column is its offset in the block.
- **Growth, between steps only.** A row past `capacity` takes a new block of twice the
  rows at the arena's end, copies the columns over, zeros the old block and frees it;
  when over half the arena is free blocks it is packed. A column's offset therefore
  moves only in a call that changes which things have the part. No such call runs while
  a step holds columns: under Fusion a step's spawns, despawns, inserts and removes are
  written down and done when it returns (`calls.rs`), and the borrow of the world says
  the same to every other caller. A step that fills its persistent heap runs again
  (`fusion_again.rs`); nothing of the arena grows for it, since the heap is in the head.
- **Spare room is zero**, always: a removed row and a freed block are zeroed, so no
  step reads back what an earlier one left.
- **Alignment.** A `Vec<u8>` promises none. The arena keeps a pad of 0 to 15 bytes so
  that its first used byte is on a 16-byte boundary, checked by address after every
  growth and moved if not. .NET's host is handed `float*` into it and needs this too.
- **The head.** The module's own memory, the step's arena, the statics area, the loan
  and the tables must be below the columns in the same buffer. So the arena has a head
  the world never reads, made by `World::head(bytes)`: the host's scratch. It is no part
  of the world's value: a clone, a snapshot, a checksum and a compare leave it out. A
  world with no native Fusion host has none.

## Views in place of slices

Safe Rust has no way from `&[u8]` to `&[f32]` (`align_to` is `unsafe`; the toolchain's
safe transmute is unstable, tried 21 Dec on 1.99.1; `bytemuck` would be a dependency of
`frost_core`). So the accessors hand out views: `Rows<'_, T>` and `RowsMut<'_, T>` over
rows of `[u8; N]`, read with `from_le_bytes`. This is the larger half of the work and
changes `frost_core`'s public API for every crate above it.

## What reads the columns

- **The checksum** (`Column::hash_into`) feeds each row's bytes in row order, every
  not-a-number as one. It covers values, not addresses: **no recorded game's checksum
  may move, on any route.** One that moves is a fault of the change.
- **Snapshots** (`world/bytes.rs`) write a column as its count and its rows, least byte
  first: the same bytes, now read from the arena. The format does not change; a
  snapshot made before loads after.
- **The journal and the marks** (`writes.rs`, `take_columns`) keep rows and versions,
  never addresses. They are as they are, and a step lent a column for writing pays them
  as today.

## The routes

- **Fusion's machine code** is handed the arena from its first aligned byte, with its
  true length, as it is handed the room's buffer today. A column's address in the
  table is its place in the arena. After the step, a pass in place over what it may
  write keeps the rule of one not-a-number and makes a `bool` byte 0 or 1. Before a
  call that reads the world nothing comes back: the writes are there, as under .NET.
- **.NET** is lent pointers into the arena where it is lent pointers into `Vec`s.
  Nothing it does changes. Its byte-a-row copies of `bool` columns go.
- **A page** already lends in place (`web/fusion.js` shares the player's memory). It
  stays as it is; the addresses are then inside the arena.
- **An exported game** takes whichever of the three its export chose.

## What this does not remove

Measured on 18 Dec (`fusion-in-place.md`): the copy in goes whole (10 to 39% of a
kernel's step as played; 9,408 instructions of Vigil's 180,000). The copy out mostly
stays as the not-a-number pass, which costs what the copy with the rule in it costs. And
one thing the plan has wrong: a module with a persistent heap (Vigil, `fill`, `arrays`)
may stop and run again, so the columns it may write must be kept **before each step**
once it writes them in place, as a page keeps them today. Natively that copy is made
only before a call that reads the world. So for such a module the copy back is replaced
by a copy kept, of the same size.

## Games that never use Fusion

They pay for views and for the arena's bookkeeping, and should pay nothing that can be
measured. A scratch program on 21 Dec (not kept; load 19, so ROUGH): `x += v * dt` with
a clamp over 100,000 rows, 14 to 16 µs through `&mut [f32]` and 18 to 22 through rows
of four bytes one byte off any boundary; a read by a list of rows, 144 against 145.
The gate is `frost bench` on `stress/sprites`, `stress/bodies` and `stress/scripted`
before and after each step of the plan, and `scripts/scoreboard`'s rows.

## The door

A step that asks the engine (`World.Find`, a sound, a read by a key: Vigil, every real
game) is answered inside the call, and the answer reads the world. The buffer and the
world are one thing now, and safe Rust will not lend the buffer to C and hand the world
to the answer at once. So `fusion_native.rs`, the one file with `unsafe` in the Fusion
host, hands its callback the buffer's owner (the world) where it handed it the buffer,
allowed by the maintainers on 21 Dec 2026: no new file and no block more (one fewer).
Its "Memory" and "Host" facts say what holds now: one call, one buffer safe code owns
with its true length, C checked before every load and store; while the callback runs C
waits, so the owner is this side's; and before C goes on the owner is asked for its
buffer again, and the process stops unless it is the address and length C was told.
The world, for its part, refuses to move its arena while a step holds it
(`World::hold_memory`: a block that would grow, or a larger head, panics, and the door
turns a panic into a refused call), so that stop is never reached.

## As built (21 Dec 2026)

- `frost_core`: `arena.rs`, `world/store.rs`, `rows.rs`, and for a host `world/memory.rs`
  (`head`, `memory`, `memory_mut`, `placed`, `lists_into_memory`, `hold_memory`,
  `head_mark`, `mark_head`).
- The head is the step's scratch and holds nothing from step to step: a copy of a world,
  a packed arena and a larger head start with whatever is there, and nothing reads it
  before writing it. What a module keeps between steps (its statics area) stays in the
  room's own buffer (`fusion_room.rs`), where the calls that are no step run; it is
  copied into the head before a step unless the head's mark says the last step left it
  there, and taken back after a step that ended (whole when the heap was taken from,
  else the pages that changed).
- A module with a persistent heap keeps the columns it may write before each step
  (`fusion_again.rs`), as a page does: whole runs of bytes out of the world's memory.
- Deleted with the copies: the room's `copy_in!` and `back`, its list of calls that read
  the world's columns (nothing has to come back before one), and the rule that a read by
  a site's key of a part the step is lent is asked again by its names.
