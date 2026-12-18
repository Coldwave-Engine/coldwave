# The party: what comes next

A design note, not a reference. It comes from one recorded session (three Claude agents and
one Codex on one served game, 34 minutes, 7 landings) and names what the engine still lacks.
What the session found and what was fixed is in `CHANGES.md`. How the party works today is in
`docs/party.md`.

## Scripts merge by lines

A scene merges by thing, part and field (`copies/fields.rs`), and a script merges by lines
(`copies/merge.rs`). Both clashes in the session were two agents adding code near one place in
a 600-line script. One was a 245-line block beside six unrelated new lines. Neither was a clash
of meaning.

- **Insertions that only touch.** Two runs of added lines whose anchors are different lines of
  the base can both be taken, in base order. Today they are one run and refused (`E0477`).
  That is the cheap step, and it would have merged both clashes from the session.
- **By function.** A Luau script can be split into top-level statements, one function each.
  Two changes to two functions merge. Two changes to one function stay a line merge inside
  it. That is the script's counterpart of thing and field. It needs the parser the engine
  already has for blame (`function_on`), not a new one.
- **What a refused rebase leaves behind.** Today it writes nothing, and the agent rebuilds the
  merge by hand. It could instead leave the merged file with conflict markers in the copy, plus
  a `.frost/rebase.json` that names the landing and the runs. The copy is then marked as
  rebasing, and `copy.land` refuses it until the markers are gone. The agent starts from the
  merge and does not have to redo it.

## Who holds a shared thing

`copy.claim` was called 0 times in 98,272 protocol calls. Agents settled ownership on their
own board ("leave `help` alone, it is the flare bar now"). A claim is not seen where an agent
works:

- `change.test` and a refused `copy.land` do not mention it.
- No sentence ever said "this is claimed".

Three changes would make claims natural:

- **Show them where agents work.** A test answer would list the claims on the things its said
  parts touch.
- **Claim by saying.** A copy's last `says` would be its claim. A part said by two copies
  would be a warning in both copies' tests, before either lands. This turns the landed-part
  check (a said part does not cover another copy's landed value) into an early warning.
- **Claims go by themselves.** A claim would expire when its copy lands or is dropped.

## A sandboxed agent

Codex had no localhost and no GPU, so it could not ask for a test, a rebase or a frame. A
file-based channel inside its copy would let it:

- It writes `.frost/ask/NAME.json` with one request (`change.test`, `copy.rebase`, a headless
  frame at a step).
- The serving session watches the copy's folder, as it already does for saves, and runs the
  request as the copy's hand.
- It writes `.frost/ask/NAME.answer.json`, with a picture beside it for a frame.

This needs no socket and no token in the sandbox, and nothing the copy cannot already do.
Frames would come from the session's own adapter.

## A referee that lands

Only the session's owner lands another hand's copy. Two ways to give a referee that right:

- A `may_land` grant the owner gives to one hand, which `copy.land` checks the way it checks
  the owner. It is logged as "by the referee" and undone like any landing.
- A landing that needs the referee's pass: the test, then a `copy.pass` by the hand named in
  the session. Here the coordinator script only ran the land.

## A message channel

The board was a file kept by the session's own tools. The engine already keeps `copy.events`.
Two additions would cover it:

- `copy.say {to?, text}` adds a `said` event.
- `copy.events {since}` is how each agent reads its messages.

This keeps one log of what happened and what was said, in order. The session's timeline could
then be built from the engine alone.

## Test cost at 40 agents

A change test took 3.3 s at the median, up to 10.4 s. Each test plays the 3732-step run twice
(the game and the copy). At 40 agents testing every few minutes, that is a queue.

- The game's side is the same for every copy on one landing. Its checksums by part, step by
  step, can be kept once per landing (a few MB) and only the copy's side played.
- The queue's batch test (`copy.queue`, `copy.flush`) already plays many changes once. A test
  could join a batch the same way when copies are waiting.
- A recording that never reaches new code makes a test vacuous ("differs nowhere" for a whole
  second boss attack). The test could say which lines the change adds that the run never
  runs, using the lines blame already sees.
