# Fusion against .NET

`scripts/fusion-bench` from the checkout measures this game on every route it can reach
on the machine, and prints the table `docs/fusion-native.md` keeps ("What was measured").
It needs the .NET SDK with its ahead-of-time package, wasm2c and a C compiler, as an
export of a game in C# does; node and Rosetta add their columns when they are there.
Nothing is downloaded.

The game is one part, `Body`, of `tuning.count` rows (100,000) laid out by a rule, and one
script a kernel:

| Script | What it is |
| --- | --- |
| `integrate.cs` | a column loop: every row moved by its speed |
| `bounds.cs` | a column loop of picks: kept inside the field, turned at its edges |
| `branchy.cs` | a column loop of `if`s, `double` in between, a whole number counted down |
| `nested.cs` | 768 rows each looking at the 768: a branch and a count in the inner loop |
| `table.cs` | a dictionary filled and read 20,000 times |
| `text.cs` | 64 lines of text built with a `StringBuilder`, then hashed |
| `maths.cs` | a sine, a cosine and a square root for each of 20,000 rows |
| `fill.cs` | an array of 32,768 filled sixteen times through a member whose count is a field beside it |
| `arrays.cs` | two arrays of 16,384 added into a third, and a list of 8,192 scaled in place, four times each |
| `vectors.cs` | `bounds.cs` written by hand with `Vector128<float>`, four rows a turn (its ceiling is `bounds`'s C) |
| `sums.cs` | a float sum of `X * Vx` over every row in four lanes written by hand with `Vector128<float>`: the order is the code's |

The columns of the table:

- **.NET runtime (JIT)**, **.NET ahead of time**, **Fusion native**: `frost bench` of the
  game, of its desktop export with `FROST_FUSION_NATIVE=0`, and of its export with
  Fusion's machine code. A row is the engine's span around one script's step, so it holds
  what the player does for that script (lending its columns, copies, the write-back), the
  same on each route. All three must end on one world, and the runner says so.
- **The step alone**: the exported game's own calls, kept on a tape (`FROST_FUSION_TAPE`)
  and played again through the same C built for this processor, for x86-64 (under
  Rosetta), and through the module in node as a page's V8 runs it. Each replay must leave
  the bytes the tape kept.

- **The ceiling**: each kernel written by hand in plain C from its C# (`ceiling.c`: the
  same arithmetic in the same order, no fast-math, no fused multiply-add, nothing
  bounds-checked, the system's own sine and cosine), compiled by clang at `-O3` for this
  processor and timed on the same rows. A second table gives every route as times the
  ceiling: 1.00x is as fast as optimised C. The engine routes' rows hold the player's work
  around the step too; the step-alone columns are the ones to read against it.

Not measured here: .NET in a browser (it needs the three browser packages,
`FROST_CSHARP_WEB_PACKAGES`), a phone, and allocations (the engine has no counting
allocator; Fusion's step takes from its arena and frees nothing).

A game outside the repository is measured the same way: `--game PATH/game.toml`, or
`FROST_BENCH_GAME`. It is printed as `game 1`, never by its name or path.

Read the load average the runner prints: over 8 the table is marked ROUGH.

Under the times the runner prints the instructions the step alone and the C retired
(`--plays 200` is what the document's tables were taken with), which a busy machine does
not move: on a shared machine that is the table to read. `--kernel NAME` measures one
kernel. The build folder is `CARGO_TARGET_DIR`, or `target`.

`burst/` is the same eleven kernels as Unity Burst jobs, with the driver that measures C,
Fusion and a Unity player side by side (`burst/README.md`: the method, and the clean-room
rule it is taken under).
