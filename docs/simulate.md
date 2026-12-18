# Many worlds at once: `frost sim`

`frost sim` plays many worlds of one game at once in one program, each from its own
seed, with no window, no sound and no picture. Every world is the game you would get by
playing that seed alone: the same checksum after every step, on any number of threads.
Use it to try a game on a thousand seeds, to measure a game's speed with nothing drawn,
and, later, to train and test a policy on many worlds at once.

::: assumes
A game in Luau with a recording (`frost new` makes one), and `frost run --headless`.
:::

## Run it

```text
$ frost sim fixtures/pong/game.toml --worlds 1024 --steps 600
game: fixtures/pong/game.toml
worlds: 1024
steps: 600
threads: 14
seeds: 7 to 1030
world checksums: digest ..., world 0 ..., world 1 ..., world 2 ..., world 3 ...
steps a second: 238803 in all, 233 a world
start: 235.5 ms in all, 0.230 ms a world
memory: 1361.4 MB at most, 930.0 KB a world loaded
```

World `i` starts from seed `K + i`. With no `--seed-from K`, `K` is the project's own seed,
so world 0 is exactly the game `frost run` plays. Every world plays the project's recording.
`--json` prints every world. The protocol does the same with `sim.start`, `sim.step`,
`sim.read` and `sim.drop` (`frost protocol sim.start`).

| Option | What it does |
|---|---|
| `--worlds N` | How many worlds, 1 to 65,536 (a game with 2D physics: up to 16,382) |
| `--steps S` | How many steps each world plays. Left out: the game's `replay` steps, or 600 |
| `--seed-from K` | World 0's seed. Left out: the project's |
| `--threads T` | How many threads share the worlds. Left out: one for each core |
| `--checksum end` | What each world sums: `end` (left out) its world at the end; `step` its whole run, the number `frost run` prints as `run checksum`; `every N` every N steps; `off` nothing |
| `--profile` | Time the worlds' steps for the profiler. Off by default: it costs time |
| `--speed` | Print the shape MuJoCo's speed test prints, to set the numbers side by side |

## What a world is, and what it costs

Each world is a whole game: its world, its own Luau machine and its own physics. A Luau
machine cannot move between threads, so each thread loads its own share of the worlds and
steps only them, and each world's physics steps on one thread. Worlds share nothing that
changes. That is why each world's result is the same as the seed played alone, at any number
of threads: `crates/frost_cli/tests/sim.rs` checks it at 1, 2, 4 and 8 threads.

Summing a world's checksum after every step costs about a third of a small game's step, so
`frost sim` sums only the end unless you ask. What it sums never changes a world. With
`off` you lose only the proof that two runs were the same.

Not yet: a game in C# (`E0485`). The .NET runtime is one per program, and a world needs a
script context of its own.

## The numbers

Measured on 12 December 2026 on an Apple M4 Max (10 performance cores and 4 efficiency
cores, 36 GB), release build, `--checksum end`, every core (14 threads). **The machine was
busy with other builds the whole time (load average 50 to 176), so steps a second here are
low and uneven.** They will be measured again on a quiet machine. Memory and start time
are far less affected by the load.

| Game | Worlds | Steps a second, all | Steps a second, one world | Start, per world | Memory per world, loaded / after stepping |
|---|---|---|---|---|---|
| Pong (2D, scripts only), 600 steps | 1 | 45,558 | 45,558 | 5.8 ms | 8.0 / 8.8 MB |
| | 64 | 224,475 | 3,507 | 0.44 ms | 1.1 / 1.5 MB |
| | 1,024 | 238,803 | 233 | 0.23 ms | 0.93 / 1.3 MB |
| | 16,384 | 136,752 | 8 | 0.24 ms | 0.46 / 0.46 MB (7.5 GB in all) |
| Ballast (2D physics), 300 steps | 1 | 29,009 | 29,009 | 18.7 ms | 16.9 / 17.3 MB |
| | 64 | 178,976 | 2,797 | 0.92 ms | 3.6 / 3.9 MB |
| | 1,024 | 117,980 | 115 | 0.78 ms | 3.3 / 3.6 MB |
| Space (3D physics, 160 bodies), 120 steps | 1 | 3,409 | 3,409 | 5.0 ms | 13.7 / 14.9 MB |
| | 64 | 17,837 | 279 | 0.46 ms | 6.4 / 6.9 MB |
| | 1,024 | 16,962 | 17 | 0.32 ms | 6.3 / 6.7 MB |

One world's numbers include the program itself: its start loads the game twice (the
first load checks it), and its memory includes the program's own. At 16,384 worlds Pong's
memory per world reads lower because the system compresses pages under pressure. Ballast
and Space were not run at 16,384 worlds: at 3.3 and 6.3 MB a world that is 54 and 103 GB,
more than the machine has.

One world under `frost sim --checksum step --profile` does what `frost run` does, and
costs the same: 428k against 429k instructions a step for Pong, 769k against 771k for
Ballast, 2.85M against 2.85M for Space (macOS's `time -l`, medians of three). With the
defaults (`end`, no profile) a Pong step is 358k, a sixth less.

### How it scales with threads

Load moves steps a second, but it barely moves the work a step does. So here is the work,
counted per world step with 16 worlds on each thread:

| Game | Threads | Instructions a step | Cycles a step |
|---|---|---|---|
| Pong | 1 / 4 / 14 | 316k / 297k / 303k | 72.5k / 70.5k / 75.6k |
| Ballast | 1 / 4 / 14 | 716k / 703k / 700k | 191k / 186k / 202k |
| Space | 1 / 4 / 14 | 2.56M / 2.54M / 2.53M | 927k / 969k / 1,084k |

More threads add no work. A step on 14 threads costs 4% more cycles for Pong, 6% for
Ballast and 17% for Space, because the threads share caches and memory. This machine has
4 efficiency cores among its 14, each world stays on its thread, and a batch step waits
for its slowest thread. So on all 14 the batch may go at the efficiency cores' pace:
`--threads 10` (the performance cores) can be faster. The measurement on a quiet machine
will say which.

## What bounds it

- **Summing the world.** A world checksum after every step is about a third of a Pong
  step. That is why `--checksum end` is the default.
- **The script's `state`.** Copying `state` into the world after every step, so snapshots
  and the checksum include it, is the largest part of a small game's step. Most of it is
  reading each value out of Luau, about 1,300 instructions an entry.
- **Memory of a 3D world.** Each 3D world sets aside Jolt's tables for 262,144 body pairs
  and 131,072 contacts, plus 8 MB of scratch, so a 3D world costs 6 MB whatever it holds.
- **2D physics worlds.** Box2D keeps a fixed table of worlds: 128 in a player, 16,384 in
  `frost`, so `frost sim` holds at most 16,382 worlds of a game with 2D physics.
- **One batch step waits for its slowest thread.** A world cannot move between threads,
  so a thread on an efficiency core, or one the system set aside, holds up the others.
