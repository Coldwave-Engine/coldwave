//! Blame: who wrote a value, made an entity or drew a pixel.

use super::*;

pub(super) const BLAME_ON: Command = Command {
    name: "blame.on",
    summary: "Use before diagnosing unexpected field changes or missing entities to start tracking their writers. Does not change gameplay or checksums.",
    about: "Starts or stops keeping who writes each field of the world and who makes each entity, for blame.value and blame.entity. It changes nothing in the game: the checksum and every frame are the same with it on. What it costs: about 270 bytes for each field of each thing that was written since it went on (a thing that moves writes its Transform's fields; a field written again by the same writer costs nothing more), and about 1 ms a step in a game that writes 100,000 fields a step (Night City: 927,000 fields written, 250 MB, a step 5.1 ms to 6.3). A game that has only played its recording so far is played again to this step with every write kept from the first, so the answer is whole. A game a client has stepped or changed cannot be, and one with snapshots kept is not (playing it again would forget them): what was written before now is then not known, and `whole` is false, until game.reset or game.seek plays it again. A snapshot holds what was kept when it was taken; game.restore leaves blame on or off as it is, and puts back a world from before blame was on as one whose writes are known from that step. Off, nothing is kept and nothing is paid. It needs only read trust: asking why changes nothing.",
    trust: Trust::Read,
    read_only: true,
    params: &[optional("on", Kind::Scalar, "true or false: false stops and forgets. Left out: true.")],
    result: &[
        STEP,
        field("on", Kind::Scalar, "Whether writes are kept now."),
        field("since", Kind::Integer, "The step from which they have been kept. null when off."),
        field("whole", Kind::Scalar, "true when every write since the game was loaded is kept, the scene files' among them."),
        field("fields", Kind::Integer, "How many fields have a history now."),
        field("runs", Kind::Integer, "How many runs of writes those histories hold between them: what it costs in memory, about 60 bytes each."),
    ],
    run: crate::blame::blame_on,
};

pub(super) const BLAME_VALUE: Command = Command {
    name: "blame.value",
    summary: "Use to find who last wrote a field and its earlier values. Enable blame_on first, or supply a recorded step to inspect separately.",
    about: "Says why a field holds the value it does: who wrote it last, in which steps, and what it was before. Needs blame.on, unless `step` is given: then it says so of the field as it stood at that step of the project's recording, played again aside from the moment the session kept at or before it (a keyframe of a seek, which carries its writers while blame is on and is proven on the way as a seek back proves it), or from the files with every write kept when there is none to use, and the game asked of is left as it was: its step, its checksum, its world, blame on or off. The entity is found at that step (a name followed to whatever thing has it then). Within the kept window it costs at most the steps to the keyframe before it (Ballast: under 50 ms).",
    trust: Trust::Read,
    read_only: true,
    params: &[
        field("entity", Kind::Text, ENTITY),
        field("component", Kind::Text, "The component's name."),
        field("field", Kind::Text, "The field's name."),
        optional("history", Kind::Integer, "How many runs of writes to list, the latest first: at most 8 are kept for a field. Left out: none, only the last writer."),
        optional("step", Kind::Integer, "The step of the recording to answer at, from 0 to 36000. The step the game stands at, with blame on, is the game as it stands (strayed from its recording or not). Left out: the game as it stands."),
    ],
    result: &[
        STEP,
        field("entity", Kind::Text, "The entity's id."),
        field("component", Kind::Text, "The component's name."),
        field("field", Kind::Text, "The field's name."),
        field("value", Kind::Scalar, "The field's value now."),
        field("since", Kind::Integer, "The step from which writes have been kept."),
        field("writer", Kind::Record, "The last run of writes: {kind, ...}: kind is \"scene\" (with file and line), \"script\" (with file, line, the function the line is in, null at a script's top level and for a C# script, whose value a step's columns wrote is at the line its Step is declared on, and text, the line itself as the code read when it ran, trimmed, at most 200 bytes, null where the engine did not see that code load or the code is older than the newest 32 versions of its file; and callers: up to two {file, line, function, text} that called that function, the nearest first), \"system\" (with system: \"ui\", \"physics\" or \"animation\"; physics adds on when it wrote for a mover that stood on something: the id of what it stood on, or null when that entity is gone), \"client\" (a protocol command, with the trust it had and its hand, who and agent: the number, the name and whether an agent that its connection gave with session.hello, or 0, \"a client\" and false) or \"engine\", and beside it first and last (the steps of the run's first and last write: a write in step n is seen once the game is at step n), writes (how many), old (the value before the run), old_step (the step old was written in: the last of the run before, null when that run is not kept) and new (the value after it). A run is every write by one writer with no other writer between. For a field nobody wrote, {kind: \"default\"} when the whole game was watched and {kind: \"unknown\"} when it was not."),
        field("history", Kind::Records, "The runs asked for, the latest first, each in the shape of writer."),
        field("played_from", Kind::Integer, "With step: the step the play to it started from (a keyframe's, or 0 from the files); null when it is the step the game stands at. Left out without step."),
        field("recording", Kind::Scalar, "With step: true when the answer is of the project's recording played again, false when of the game as it stands. Left out without step."),
        crate::next::NEXT,
    ],
    run: crate::blame::blame_value,
};

pub(super) const BLAME_ENTITY: Command = Command {
    name: "blame.entity",
    summary: "Use after blame_on to find the scene or script line that created an entity.",
    about: "Says who made an entity: the line of the scene file that wrote it, or the line of the script that spawned it, and in which step. Needs blame.on.",
    trust: Trust::Read,
    read_only: true,
    params: &[field("entity", Kind::Text, ENTITY)],
    result: &[
        STEP,
        field("entity", Kind::Text, "The entity's id."),
        field("name", Kind::Text, "Its name, or null."),
        field("since", Kind::Integer, "The step from which writes have been kept."),
        field("made", Kind::Record, "{kind, ...}: kind is \"scene\" (with file and line), \"script\" (with file, line, the function the line is in, null at a script's top level, and text, the line itself as the code read when it ran, trimmed, at most 200 bytes, null where the engine did not see that code load or the code is older than the newest 32 versions of its file; and callers: up to two {file, line, function, text} that called that function, the nearest first), \"system\" (with system: \"ui\", \"physics\" or \"animation\"), \"client\" (a protocol command, with the trust it had and its hand, who and agent: the number, the name and whether an agent that its connection gave with session.hello, or 0, \"a client\" and false) or \"engine\" with the step it was made in. null when it was made before writes were kept."),
    ],
    run: crate::blame::blame_entity,
};

pub(super) const BLAME_GONE: Command = Command {
    name: "blame.gone",
    summary: "Use after blame_on when a named entity is missing to find who despawned it and when.",
    about: "Says who let a thing of a name go: the last thing of that name that was despawned, in which step, and by what (the script line, a scene loaded in its place, a client's command). What a script's find(name) that gave nil was asking about. Needs blame.on; only what went while writes were kept is known. A local of a script that is nil is not answered here.",
    trust: Trust::Read,
    read_only: true,
    params: &[field("name", Kind::Text, "The thing's name, as a scene or a script gave it.")],
    result: &[
        STEP,
        field("name", Kind::Text, "The name asked."),
        field("since", Kind::Integer, "The step from which writes have been kept."),
        field("alive", Kind::Scalar, "true when a thing of that name is there now."),
        field("gone", Kind::Record, "{entity, step, scenes, kind, ...}: the last thing of that name to go, its id, the step it went in, scenes {from, to} when it went because a scene changed (the scene it left with and the one started in its place; null for a despawn), and who despawned it, or asked for that scene change, as blame.entity's made says a maker (kind \"script\" with file, line, function, text and callers; \"client\" with its hand; \"system\"; \"engine\"). null when none of that name went since writes were kept."),
        field("said", Kind::Text, "The same in words: \"hero went with room1 at step 250, when main.luau:14 loaded room2\", or \"hero was despawned at step 250 by main.luau:14\"; null when gone is."),
    ],
    run: crate::blame::blame_gone,
};

pub(super) const BLAME_PIXEL: Command = Command {
    name: "blame.pixel",
    summary: "Use after blame_on to find which entities cover a pixel and who placed them there. Use frame_at for materials and lighting without writer history.",
    about: "Says what is drawn at a pixel of the frame and why it is there: every entity that draws there, the one in front first, with who made it and who last wrote its place and its layer. What is drawn there is what frame.at answers, which needs no blame. Needs blame.on.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        field("x", Kind::Integer, "The pixel's column, 0 at the frame's left edge, as in a frame.capture at full size."),
        field("y", Kind::Integer, "The pixel's row, 0 at the frame's top edge."),
        super::view::VIEW_PIXELS,
    ],
    result: &[
        STEP,
        field("x", Kind::Integer, "The column asked."),
        field("y", Kind::Integer, "The row asked."),
        field("since", Kind::Integer, "The step from which writes have been kept."),
        field("hits", Kind::Records, "One record per entity that draws at the pixel, the one in front first, with everything frame.at says of it (entity, name, kind, tile, node, layer, alpha, coverage, added, fills, box, turned, pass, material) and two things more. made is as blame.entity gives it. placed is one {component, field, value, writer} for each of Transform.x, Transform.y and the layer of its kind, writer as blame.value gives it; for a thing under a parent with a Transform, whose own Transform is local to it, one more for the Transform.x and Transform.y of each such parent, the nearest first, with of: the parent's name. In a 3D game, the thing drawn at the pixel (frame.at's drawn: the nearest triangle drawn, whatever colliders there are) is one of them, among the layers as the passes draw it: {entity, name, kind: Mesh, pass, drawn (as frame.at gives it), made, placed}, placed for Transform.x, y and z, Mesh.file and Pose.clip where it has one."),
        field("passes", Kind::Records, "The frame graph's passes the pixel came through, the last first: {name, into, read, x, y} with draws = \"layers\" or effect = its name; x and y are the same place in the pixels of the target the pass writes (fewer in a smaller target). An effect's value at the pixel is made from what it read there; the hits were drawn by the pass each names."),
    ],
    run: crate::blame::blame_pixel,
};

pub(super) const BLAME_INPUT: Command = Command {
    name: "blame.input",
    summary: "Use when a key or a press did nothing, to find where each input that changed at a step went: an action, the interface, a capture, nothing bound, or a clock that is not stepping.",
    about: "Says where the input of a step went: each action of each player whose value the step was given differently from the step before, and each key that went down bound to no action, with where it went. Left out, the step is the last one run, and what is held now that no step has read yet is said too. Built from what the session keeps (each step's input as given, the events each step sent, the clock's rate) and two things the session keeps for it alone, written once a press: the steps the interface took the pointer's press in with the node it was on, and the keys a window's player struck that no action is bound to. Needs no blame.on and changes nothing; asking costs a walk of the input's history, and a game nobody asks of pays nothing that can be measured.",
    trust: Trust::Read,
    read_only: true,
    params: &[optional(
        "step",
        Kind::Integer,
        "The step to answer for, from 1 to the step the game stands at, after the step the record starts from (`since`). Left out: the last step run, and the input held for the next.",
    )],
    result: &[
        STEP,
        field("asked", Kind::Integer, "The step answered for."),
        field("since", Kind::Integer, "The record starts after this step: 0 from a load, else where game.reset, a game.seek back or game.restore last left the game. A step at or before it is refused."),
        field("rate", Kind::Number, "The clock's rate, as game.time says it: 0 is paused."),
        field(
            "inputs",
            Kind::Records,
            "One {step, player, action, key, was, value, went, said, ...} per input that changed, in the order of the players and their actions, then the keys. went is where it went: \"action\" (the game's scripts read it; keys lists the keys bound to it, empty when a client or the recording set it), \"interface\" (the interface took the pointer's press, or its letting go, out of the scripts' input: node and name are the node it was on, the frontmost one under the pointer that takes it, or the modal node, and events the events that step sent about that node), \"capture\" (the pointer's place moved while that player's pointer is captured: the device holds it still and the game reads MouseDeltaX and MouseDeltaY), \"unbound\" (key is a key or button that went down and no action is bound to it, so the game never heard it; player, action, was and value are null; only a window's player sees keys), \"paused\" (held now, and the clock's rate is 0: no step reads it until game.step or a rate above 0) or \"next\" (held now for the next step, which has not run). said is the same in words.",
        ),
        crate::next::NEXT,
    ],
    run: crate::went::blame_input,
};
