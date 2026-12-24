# Make a recorded game faster

Run `frost profile` in the game's folder (or name its project file). It draws the
recording off-screen, waits for each frame, and prints the three
largest costs and their known script locations or passes, levers, then the verdict.
Plain `next:` hints go to stderr; JSON carries them as data. Short answers fit 4 KB;
an indivisible oversized record is refused whole, so narrow the comparison.

```sh
frost profile --target phone
# Change one thing suggested by a lever.
frost optimize try
frost land
```

The default target is desktop. Desktop and web use 14 ms at p99; phone uses 11 ms,
all at 60 Hz. `--budget-ms MS` overrides the limit. These are local timing budgets,
not a claim about a different device. `--tier NAME` measures the game in one of its
project file's `[tiers]`, and the verdict names the tier its frames were drawn in. `--steps N` limits the recording and `--warm N`
leaves its first N frames out (30 by default). A machine with no graphics adapter
(`E0201`, an agent's sandbox) plays the steps without drawing them: the costs are the
scripts' and the other steps' work, the answer says that drawing was not measured, and
the verdict is `unknown` unless the steps alone break the budget. A device without GPU
timestamps still reports CPU timing and says why GPU timing is unavailable. The summary covers at most the frames the profiler keeps (3,600 unless
FROST_PROFILE_FRAMES says another number). Frame median,
p99 and worst are whole-frame times; costs show own time per frame, or the GPU pass's
median. No per-line p99 is invented from those averages.

`frost profile summary GAME.toml` keeps the fuller existing summary, and
`frost profile ab GAME.toml --copy NAME` compares two runs. `--json` on the short
profile gives the same verdict and up to three costs and levers, within 4 KB. An
oversized indivisible answer is refused whole; narrow the comparison.

`frost optimize try` calls `optimize.try`. Without `--copy NAME`, the working tree is
compared with HEAD. `--against accepted` uses the last `frost test --write` baseline;
`--against REV` chooses a commit. Copies compare against the current game. No git
files are written by a profile, proof or optimization trial.

The trial prints **ACCEPTED**, **A TRADE**, or **REJECTED** last on stdout. Its exit status is
0, 2, or 1 respectively; invalid arguments or an unavailable baseline return 2.
Time is the median of per-step ratios, with the 25th and 75th percentiles in brackets,
using each step's fastest round. Both quartiles must be below 1 to prove a speed-up.
These are quartiles, not a confidence interval. `--rounds N` (1–9, default 3),
`--steps N`, `--draw`, and `--metric time|work` pass through to the protocol. Work is
an exact script count, useful when the machine is busy. `--json` preserves the
protocol verdict. Missing picture verification cannot earn acceptance.

An accepted result holds the game and its pictures and proves improvement. A trade
means faster with changed pictures; inspect the evidence before accepting it. A rejected
result says what failed. The engine's verdict is the evidence; a smaller number alone
is not an accepted optimization.
