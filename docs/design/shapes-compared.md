# Shapes from text against an outside modeller: the method

Not run yet. This says how the comparison is made, so that when it is run the numbers are
ours, repeatable, and published with what they were measured on. Nothing here is a result.

## The question

An agent is asked for a low-poly model a game can use: a prop, a creature with bones, a
machine with moving parts. One arm writes a `.shape.toml` and looks at `frost cook FILE
--stills`; the other drives an outside modelling program through its own agent tools and
exports a glTF file. Which arm gives the better model, and for how many tokens?

## The tasks

Twelve briefs, four of each kind, written before either arm is run and kept in the
repository: props (a lantern, a banded crate, a signpost, a potted plant), creatures with a
skeleton that plays a library clip (a fox, a bird, a lizard, a stout person), machines with
parts on bones (a rover, a windmill, a crane, a cart). Each brief is one paragraph: what it
is, its size in metres, its colours, which parts move, a triangle budget.

## The arms

- Same model, same harness, same effort setting, named in the report with their versions.
- Each arm gets only its own tools and its own reference text: for ours, `frost reference
  shapes` and the commands it names; for the other, that program's published agent tools
  and their documentation as shipped.
- Each run starts from an empty folder, with no example file, and ends when the agent says
  it is done or after 40 tool calls.
- Three runs a brief and arm, each a new conversation: 72 runs.

## What is counted

- Tokens: input, output and cached input apart, summed over the whole conversation, read
  from the harness's own log. Pictures the agent looks at count at the harness's rate.
- Tool calls, and seconds from the first call to the last.
- Whether the result loads: `frost check` on a scene that names the exported model, with a
  `Pose` for a creature and a `Bone` for a machine. A model that does not load scores 0.

## The rubric

Each model is drawn by `assets.picture` with `views: ["front", "side", "top",
"three-quarter"]` at 512 pixels, so both arms are judged in the same light, and scored 0
to 2 on each of these by three people who do not know which arm made it:

1. It is what the brief asked for, recognisably.
2. Its proportions and size are the brief's.
3. Its edges and surfaces are deliberate: hard where the thing is hard, smooth where it
   is soft, no holes, no stray pieces.
4. Its colours and materials are the brief's and sit on the right parts.
5. What should move moves: the clip plays without tearing, the bone turns the right part.
6. It is within the triangle budget.

A model's score is the sum over the six, 0 to 12, averaged over the three people. Where
two people differ by 2 on a line, the line is discussed once and scored again.

## What is reported

For each arm: the median score and its spread, the share that load, median tokens and
tool calls, and score per thousand tokens. Every brief, transcript, exported file and
picture is kept beside the report, with the script that draws the pictures and sums the
logs, so anyone can run it again. A claim is made only for what the numbers show, with the
harness and model named.

## What would make it unfair, and how it is avoided

- Briefs chosen to suit one arm: they are written and committed first, and include things
  text sculpting is poor at (thin wires, lettering, organic folds).
- Prompts tuned on the test briefs: tuning uses three other briefs, never these.
- A judge recognising an arm by its look: both are drawn by one renderer, untextured arms
  are not told apart from textured ones by name, and the order is shuffled.
