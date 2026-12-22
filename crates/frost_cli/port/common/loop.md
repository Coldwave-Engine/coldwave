# The port loop

The same loop for every source engine. PORT-STATUS.md is its memory: a new session
reads it and goes on from `python3 -I port_status.py next`. `$SKILL` below is this
skill's folder (`.claude/skills/port-from-ENGINE`, or `.agents/skills/...` for Codex).

## Rules

- The source project is read only. Write the port in its own folder (default `../NAME-coldwave`),
  never inside the source. Never open files that hold keys or credentials
  (GoogleService-Info.plist, google-services.json, keystores, .env): the tools skip them.
- A row is `verified` only with the check that proves it, named in `--by`. A check is a
  passing `frost test` (its recorded run and golden shots), a passing behaviour test in
  `port-tests.json` (`port_expect.py`), or `frost check` for a row that only has to load.
- Never write "fully ported" or "done" unless `port_status.py summary` exits 0. Otherwise
  say how many rows are verified, what is left, and what each remaining row needs.
- A row the engine cannot do yet is `blocked: GAP`, naming the missing engine feature
  exactly (for example "blocked: no looping sound with a handle (sound.play has no stop)").
  Look it up first: `frost reference --search WORDS`. Do not fake it, and do not drop it.
- `skipped: REASON` is for what the game does not need (editor tools, a store SDK the
  owner dropped), never for something hard.

## One pass, then again until nothing is left

1. Take the next row: `python3 -I $SKILL/port_status.py next`.
2. Convert or port it (the skill's own steps say how for each kind of row).
3. `frost check game.toml`. Read every line; fix the cause, never silence it. Again until clean.
4. Prove it:
   - scenes, prefabs, art: a shot in `shots` of game.toml at a step that shows them, then
     `frost check --shots --write-shots game.toml` once (look at the picture: it must look
     like the original's), and `frost test --write game.toml` to accept the recorded run;
   - behaviour, input, physics: a test in `port-tests.json` written from the original's
     code (cite the file and function in `from`), with a recording in `tests/NAME.toml`
     that presses what the original's player would, and `expect` on what the script keeps
     in `state`. Run `python3 -I $SKILL/port_expect.py --mark PORT-STATUS.md`;
   - a script: `frost check` clean, and every behaviour row it carries verified.
5. Failing? The row stays `converted` with the failure as its note
   (`port_expect.py --mark` does that). Fix and go to 3. A difference that is the engines'
   (Coldwave steps physics before scripts, so motion starts a step later) is written in
   the test's `from`, with the number it makes, never hidden by a loose expectation.
6. Passing: `port_status.py set ID verified --by "the check"`. Back to 1.

## Parity with the original

Where the original can be seen (its scenes and code always; recordings or screenshots
the user gives), compare: positions, sizes, timings, counts, colours, against the
numbers in its files. Put the original's frame beside the port's shot (the same
moment, the same size) and look at both. Where it cannot be run, the behaviour test
is written from its source and cites it. Never run the original's build or editor
unless the user asks; never write into its folder.

## The end

When `port_status.py summary` exits 0, run the final pass: `frost check game.toml`,
`frost test` on the port's folder (every recording), `port_expect.py` on every test, and
a long play to the game's end: `frost playtest` with a pilot (`frost reference playtest`),
or `frost run --headless --steps 36000 --shot end.png game.toml` on the full recording.
Look at the picture either gives. Write
PORT-REPORT.md:

- what was converted automatically (the converters' `port-report.json` counts);
- what was ported by hand (each script, with its Coldwave file);
- what is missing: every blocked row with its engine gap, every skipped row with why;
- how far it got, in numbers (`N of M rows verified`), and the next steps, one per
  remaining row: what to change by hand, which engine feature it waits for, and a
  rough effort (an hour, a day, a week).

Say "complete" only when summary exits 0 and the final pass is clean. Otherwise the
report's first line is "NOT COMPLETE: N of M rows verified", and the answer to the user
says the same.
