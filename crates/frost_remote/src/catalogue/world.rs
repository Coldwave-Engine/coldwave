//! The world: its entities, their components, and changing them.

use super::*;

pub(super) const WORLD_ENTITIES: Command = Command {
    name: "world.entities",
    summary: "Use to find living entities and their ids, optionally filtered by required components.",
    about: "Lists the living entities, or only those that have every given component.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("with", Kind::Texts, "Component names an entity must have. Left out: every entity."),
        optional("limit", Kind::Integer, "At most this many, 1 or more: a page, in slot order (with with too); next then names the last listed when more come after it. Left out: all of them."),
        optional("after", Kind::Text, "Only those in slots after this id's (next of the page before), in slot order, whether or not that thing still lives. Left out: from the first."),
        optional("ids", Kind::Texts, "Only these things, by id, in the order given: a client that holds ids asks their names, parents and places with it. An id that names no living thing (or one without the with parts) is listed in gone. Not with after or limit."),
        optional("parts", Kind::Scalar, "true: each entity's record also has parts, the names of the components it has, in the order they were declared. Left out: false."),
    ],
    result: &[
        field("revision", Kind::Text, "With limit, after, ids or parts: the world's revision as world.revision gives it, for a client to keep its list until that moves. Only then."),
        field("next", Kind::Text, "With limit: the id of the last thing listed when more come after it, to ask after it; null when the list ends here. Only with limit."),
        field("gone", Kind::Texts, "With ids: the ids asked that name no living thing (or one without the with parts), in the order asked. Only with ids."),
        field(
        "entities",
        Kind::Records,
        "One {id, name, parent, file, line, placed} per entity, in the order of their slots, which scripts walk too. name is the scene name, or null when the scene gave none; parent is the name its Parent part gives (what it is under), or null when it is under nothing; file and line say where its table is written, or are null for a thing made at run time. placed is where a thing under a parent with a Transform is in the world and is drawn, {at: [x, y, z], turn: [x, y, z, w], scale: [x, y, z]} (a 2D turn is about z), its own Transform being local to that parent; null for any other thing, whose own Transform is where it is. An editor draws a thing's handles at placed when it has one. The Things tree orders siblings by file and line (included scenes first, then the scene's own text), things made at run time after, by slot. What is drawn over what is the layer's and depth's to say, never the tree's.",
    ),
    ],
    run: run::world_entities,
};

pub(super) const WORLD_REVISION: Command = Command {
    name: "world.revision",
    summary: "Use to learn cheaply whether a list of entities still holds, before reading it again.",
    about: "Says the world's revision: a number that is another whenever a thing is made or let go, gains or loses a component, or is named, and the same when none was (a world put back to a moment has that moment's revision). A value written is no part of it. Reads nothing else: a client that keeps world.entities asks this each moment and reads the list again only when it moved, which also tells equal spawns and despawns apart from none.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: &[
        STEP,
        field("revision", Kind::Text, "The revision, 16 hex digits: compare it for equality only, it does not count anything and differs from run to run."),
        field("count", Kind::Integer, "How many things are living."),
    ],
    run: run::world_revision,
};

pub(super) const WORLD_GET: Command = Command {
    name: "world.get",
    summary: "Use to inspect one entity's component fields before changing them or diagnosing its behaviour.",
    about: "Reads the fields of one entity: of every component it has, or of one.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        field("entity", Kind::Text, ENTITY),
        optional("component", Kind::Text, "Only this component. Left out: every component the entity has."),
    ],
    result: &[
        field("entity", Kind::Text, "The entity's id."),
        field(
            "components",
            Kind::Record,
            "Each component name with an object of its fields and their values.",
        ),
    ],
    run: run::world_get,
};

pub(super) const WORLD_SERIES: Command = Command {
    name: "world.series",
    summary: "Use to plot a field over recorded steps or find its range without moving the running game.",
    about: "Reads one field's value at every step of a stretch of the recording, or the least, the most and the last of each of a number of stretches of it: what a timeline draws as a value over time. The stretch is played again aside, in a game of its own loaded as game.seek would load it, from a keyframe when a proven one stands at or before it: the game, its snapshots, its keyframes, its log, its sound and its step records are not touched. It costs playing that far: about 10,000 steps a second in a release build.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        field("entity", Kind::Text, "The entity, by its scene name or by its id as world.entities gives it. A name is looked for again at each step, so an entity made again under it is followed, and one that lives only in another scene is found there; an id is that one entity. Where none is, the value is null."),
        field("component", Kind::Text, COMPONENT),
        field("field", Kind::Text, "The field's name. E0004 for one the component does not have."),
        optional("from", Kind::Integer, "The first step. Left out: 0, the game as loaded."),
        optional("to", Kind::Integer, "The last step, at most 36000. Left out: the step the game is at."),
        optional("against", Kind::Text, "\"accepted\": the values of the game as it was last accepted (`frost test --write` keeps it in .frost/accepted beside the project file), played from those files and the recorded input, in place of the game's own: what a timeline draws as the accepted run beside the one now. Left out: the game's own."),
        optional("run", Kind::Text, "Another of the game's recorded runs, read in place of the game's own: a project file with a `replay` in the game's folder, named from it with `/` as `frost test` lists them (tests/jump.toml), played aside from step 0 on its own recording. With against, that run as accepted. The game being served, and the run it plays, are not touched. Left out: the game's own."),
        optional("buckets", Kind::Integer, "Cut the stretch into this many, 1 to 2,000, as equal as whole steps allow, and give the least, the most and the last value of each in place of every value. Left out: every value, for a stretch of at most 3,600 steps."),
    ],
    result: &[
        STEP,
        field("from", Kind::Integer, "The first step."),
        field("to", Kind::Integer, "The last step."),
        field("played_from", Kind::Integer, "The step the stretch was played from: a keyframe's, or 0 when the game was loaded for it."),
        field("against", Kind::Text, "\"accepted\" when the values are of the accepted game, else null."),
        field("run", Kind::Text, "The run asked, as it was named; null for the game's own."),
        field("values", Kind::Records, "One {step, value} for each step of the stretch, the value as world.get gives it after that step (step 0: the game as loaded), null where the entity is not or lacks the component. null with buckets."),
        field("buckets", Kind::Records, "With buckets: one {from, to, min, min_step, max, max_step, last, last_step} per stretch, no more of them than the stretch has steps. min and max are of a number field's values in it, each with the first step it was at; last is the value after its last step, with that step; each null where there was none. null without buckets."),
    ],
    run: crate::series::world_series,
};

pub(super) const WORLD_QUERY: Command = Command {
    name: "world.query",
    summary: "Use to find entities by components and field values and read selected fields in one call.",
    about: "Finds entities by their components and field values, and reads the fields asked for: one call for what world.entities and a world.get each would take.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("with", Kind::Texts, "Component names an entity must have. Left out: every entity."),
        optional("without", Kind::Texts, "Component names an entity must not have."),
        optional(
            "where",
            Kind::Records,
            "Conditions an entity must pass, each {field: \"Component.field\", op, value}. op is one of = != < <= > >= and may be left out for =. An entity without the component does not pass.",
        ),
        optional(
            "fields",
            Kind::Texts,
            "What to read of each entity: \"Component.field\", or \"Component\" for all its fields. Left out: every field of the `with` components.",
        ),
        optional("tag", Kind::Text, "One word an entity's Tags list must hold, as a whole word (its words are apart by commas or spaces): \"pushable\". Left out: any or none."),
        optional("limit", Kind::Integer, "The most entities to return. Left out: 100."),
    ],
    result: &[
        STEP,
        field("total", Kind::Integer, "How many entities matched, of which at most `limit` are returned."),
        field(
            "entities",
            Kind::Records,
            "One {id, name, components} per entity, in the order world.entities lists them. components is as world.get gives it, with only what was asked for and the entity has.",
        ),
    ],
    run: query::world_query,
};

pub(super) const WORLD_SET: Command = Command {
    name: "world.set",
    summary: "Use to change one entity field in the running game for a trial. Does not edit scene files; invalid collider scales are refused.",
    about: "Writes one field of one component of one entity. A scale that a collider cannot take (a circle, a sphere or a capsule scaled unevenly, or any collider scaled by 0) is refused (E0471) and nothing changes; the writes of one world.apply are held to that together, so three of them scale a ball evenly.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        field("entity", Kind::Text, ENTITY),
        field("component", Kind::Text, COMPONENT),
        field("field", Kind::Text, "A field of that component."),
        field("value", Kind::Scalar, "The new value, of the field's type."),
    ],
    result: &[
        field("entity", Kind::Text, "The entity's id."),
        field("component", Kind::Text, "The component."),
        field("field", Kind::Text, "The field."),
        field("value", Kind::Scalar, "The value as stored."),
    ],
    run: run::world_set,
};

pub(super) const WORLD_SPAWN: Command = Command {
    name: "world.spawn",
    summary: "Use to preview a new entity in the running game. Does not edit files or call on_scene; reset removes the trial change.",
    about: "Makes an entity in the running game, as a script's spawn does: for an editor to show a change to a scene without loading the game again. No file is written, so the scene file stays the truth and game.reset puts the game back to it; a replay of input.history does not repeat it. No script is told: on_scene is not called.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        optional("name", Kind::Text, "The entity's name, as a scene file's key gives one. A name a living entity has is refused (E0006). Left out: no name."),
        optional("under", Kind::Text, "The name of the entity it is under, which its Parent part then gives: a group (an entity with no Transform), or a thing whose Transform it is placed from. Left out: under nothing."),
        field("components", Kind::Record, "Each component the entity has, by name, with an object of the fields to set; a field left out has its default, and {} is the component at its defaults. What a scene file writes under an entity, as JSON. A mistake in any of it, a picture, clip or text style the game has not loaded, or a Tween that names no number field (E1004, E1003) or no easing (E1002), makes no entity."),
    ],
    result: &[
        field("entity", Kind::Text, "The new entity's id."),
        field("name", Kind::Text, "Its name, or null when none was given."),
    ],
    run: edit::world_spawn,
};

pub(super) const WORLD_MOVE: Command = Command {
    name: "world.move",
    summary: "Use to reparent an entity or move it out of a group in the running game. Does not edit scene files.",
    about: "Puts an entity under another, or under nothing, in the running game: a drag in the Things tree, as one change. Under a thing with a Transform its Transform is local to that thing's; under a group (no Transform) or nothing it is in the world. No file is written, so the scene file stays the truth and game.reset puts the game back to it. blame.value names this client as the writer of Parent.of.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        field("entity", Kind::Text, ENTITY),
        field("under", Kind::Text, "The name of the entity to put it under, or \"\" for under nothing. One that would make a loop is refused (E0455), and so is a Body or Mover under a thing with a Transform."),
        optional("before", Kind::Text, "Not yet: a thing's place among its siblings is the order of the scene's text, and moving its table there is the scene door's edit, which cannot move a table yet. Given, the move is refused and nothing changes."),
        optional("keep", Kind::Text, "\"world\": it stays where it is in the world, its own Transform worked out again under the new parent (a 2D one's Rotation and Scale too). \"local\", the default: its own Transform stays as written and it moves with the new parent."),
    ],
    result: &[
        field("entity", Kind::Text, "The entity's id."),
        field("under", Kind::Text, "What it is under now: a name, or null for nothing."),
    ],
    run: edit::world_move,
};

pub(super) const WORLD_DESPAWN: Command = Command {
    name: "world.despawn",
    summary: "Use to remove an entity and its children from the running game for a trial. Does not edit files; reset restores the scene.",
    about: "Removes an entity from the running game, as a script's despawn does. No file is written, and game.reset brings back what the scene file has.",
    trust: Trust::Write,
    read_only: false,
    params: &[field("entity", Kind::Text, ENTITY)],
    result: &[field("entity", Kind::Text, "The id of the entity that was removed.")],
    run: edit::world_despawn,
};

pub(super) const WORLD_INSERT: Command = Command {
    name: "world.insert",
    summary: "Use to add a missing component to a living entity for a trial. Does not edit files; use world_set for an existing component.",
    about: "Puts a component on an entity of the running game, which keeps its id: for an editor's \"Add a part\". It is held to what world.spawn is held to, and one that is refused leaves the world as it was, checksum and all. An entity that has the component already is refused (E0413): world.set changes its fields. No file is written, so the scene file stays the truth and game.reset puts the game back to it; a replay of input.history does not repeat it. blame.value names this client as the writer of every field of the part, the defaults too.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        field("entity", Kind::Text, ENTITY),
        field("component", Kind::Text, "The component's name, as world.components lists it."),
        optional("fields", Kind::Record, "The fields to set, as world.spawn's components give them: a field left out has its default. Left out, or {}: the component at its defaults. A mistake in any of it, a picture, clip or text style the game has not loaded, a shape the physics cannot make or a Tween that names no number field puts nothing on."),
    ],
    result: &[
        field("entity", Kind::Text, "The entity's id, the one it had."),
        field("component", Kind::Text, "The component's name."),
        field("fields", Kind::Record, "Each field of the component with its value now, as world.get gives them."),
    ],
    run: edit::world_insert,
};

pub(super) const WORLD_APPLY: Command = Command {
    name: "world.apply",
    summary: "Use when several live world edits must all succeed together or leave the game unchanged. Does not edit scene files.",
    about: "Makes several writes to the running game as one: each in order, as its own command makes it (world.spawn, world.insert, world.set, world.remove, world.despawn), and all of them or none. When one is refused the world is as it was before the first, checksum and all, and the error is that write's, its code kept, naming its place: writes[N]. A write names the entity of an earlier one as \"$N\" (N from 0): spawn a thing, then put a part on \"$0\". One answer and one entry in session.hands; blame.value names this client as the writer of every field written. For an editor's one undoable step (\"Paint tiles\") or an agent's change that must not stop half way. No file is written, and game.reset puts back what the scene file has.",
    trust: Trust::Write,
    read_only: false,
    params: &[field(
        "writes",
        Kind::Records,
        "The writes, in order. Each is {\"op\": \"spawn\" | \"insert\" | \"set\" | \"remove\" | \"despawn\"} with the parameters of that command: {\"op\": \"set\", \"entity\": \"$0\", \"component\": \"Transform\", \"field\": \"x\", \"value\": 10}.",
    )],
    result: &[field("writes", Kind::Records, "Each write's answer, in order, as its own command answers.")],
    run: edit::world_apply,
};

pub(super) const WORLD_REMOVE: Command = Command {
    name: "world.remove",
    summary: "Use to remove a component from a living entity for a trial. Refuses removal when another part needs it; does not edit files.",
    about: "Takes a component off an entity of the running game, which keeps its id: for an editor's \"Remove\". A tween of one of the component's fields goes with it. What needs the component refuses the remove, with the code that says why and the world as it was: a joint that holds the entity by its Collider (E1111), a TileCollider beside its Tilemap (E1107), a node that is in this one (E1301). A script then sees the entity as any that lacks the component: has() is false, each() leaves it out, and get or set of it stops the step with E0003. No file is written, and game.reset puts back what the scene file has; a replay of input.history does not repeat it.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        field("entity", Kind::Text, ENTITY),
        field("component", Kind::Text, "The component's name. An entity that does not have it is refused (E0003)."),
    ],
    result: &[
        field("entity", Kind::Text, "The entity's id, the one it had."),
        field("component", Kind::Text, "The component's name."),
        field("gone", Kind::Texts, "The ids of the tweens that went with it: each changed one of the component's fields. Usually empty."),
    ],
    run: edit::world_remove,
};

pub(super) const WORLD_COMPONENTS: Command = Command {
    name: "world.components",
    summary: "Use to discover the game's component schemas, field types, defaults and meanings before reading or writing entities.",
    about: "Lists every component the game has, with its fields, their types and defaults, and what each is in a sentence.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: &[field(
    "components",
    Kind::Records,
    "One {name, about, fields, declared} per component; each field is {name, type, default, role, range, words, names, about}. type is f32, f64, i32, u32, bool or str; floating defaults and values that are not finite are null in JSON. about is what it is, in a sentence, or null: for the engine's components and their fields what the reference says (each has one), and for the game's own components and their fields the comment lines right above their declaration in the project file (a field has a line of its own only under `[components.Name]`). A comment is documentation: nothing checks it. role says what the value means beyond its type: \"color\" for a whole number that is a colour as 0xRRGGBB, \"entity\" for a text that is the name of an entity (empty for none), null for nothing more. range is {min, max, step} for a number meant to stay inside it (step may be null), null otherwise; nothing enforces it. words is the words a text field is meant to hold (a collider's shapes, a joint's kinds), null otherwise. names is [{name, number}], the names this game gives a whole-number field's values, lowest number first: the project's [layers] for the `layer` of Rect, Sprite, Text, Tilemap, Shape and Emitter, [] for every other field and in a game with none; a scene may write the name for the number, the value read and set (world.get, world.set) is the number. declared is {file, line}, where the project file declares the component, null for the engine's own.",
    )],
    run: run::world_components,
};

pub(super) const WORLD_BONE: Command = Command {
    name: "world.bone",
    summary: "Use to read a named model joint's world position, rotation and scale from the current pose, without drawing.",
    about: "Reads a named model joint's world pose from the live components, without drawing.",
    trust: Trust::Read,
    read_only: true,
    params: &[field("entity", Kind::Text, ENTITY), field("joint", Kind::Text, "A unique model node name.")],
    result: &[
        field("at", Kind::Numbers, "World x, y, z."),
        field("turn", Kind::Numbers, "World quaternion x, y, z, w."),
        field("scale", Kind::Numbers, "World scale x, y, z."),
    ],
    run: crate::bones::read,
};

pub(super) const STREAM_READ: Command = Command {
    name: "stream.read",
    summary: "Use to inspect resident cells, explicit holds and dormant cell changes.",
    about: "Reads streaming state at this step. Coordinates are grid x,z (x,y in 2D). active lists resident cells and their owned handles; saved holds dormant rows and tombstones; escaped lists promoted world things. ready says whether required cells are all in and physics may step.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: &[
        field("step", Kind::Number, "Current step."),
        field("stream", Kind::Record, "Streaming state, null without a grid of cells in [stream]."),
        field("view", Kind::Record, "The view ring, which is never in the world: {cpu_bytes, device_bytes, budgets: {memory, device}, pending, by_kind: {picture: {count, device_bytes, levels_loaded, loaded_bytes}}, whole}. cpu_bytes is what is decoded and waits for the graphics device, device_bytes what the ring's pictures take on it with what is on its way there, a budget its bytes (the default where the game leaves the key out) or null: \"all\", or a game with no view ring, pending how many pictures are not yet as decided, whole whether every level of every picture is there. Null in a program that draws nothing."),
    ],
    run: crate::stream::read,
};

pub(super) const STREAM_AWAIT: Command = Command {
    name: "stream.await",
    summary: "Use before reading a picture or a measurement that must not see a level still on its way.",
    about: "Settles the view ring for the frame as it would be drawn now, and answers when it is: every picture a model is painted with is on the graphics device at the level this view reads it at, within the game's budgets, the eye still and nothing kept from before (what a capture is drawn from). Opens the graphics device when none is open (E0201 without one). A view not settled in timeout_ms is E0598, which names a picture still to come; what had arrived stays.",
    trust: Trust::Read,
    read_only: true,
    params: &[optional("timeout_ms", Kind::Integer, "How long to wait. Left out: 10000.")],
    result: &[
        field("whole", Kind::Scalar, "Whether every level of every picture is on the device."),
        field("loaded_bytes", Kind::Number, "The bytes of levels this call put there."),
        field("ms", Kind::Number, "How long it took."),
    ],
    run: crate::stream::awaited,
};
