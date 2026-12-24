//! Copies: the game's files in a folder of their own and a game of their own, one per
//! agent, in the same engine (`copies.rs`).

use super::*;

pub(super) const COPY_MAKE: Command = Command {
    name: "copy.make",
    summary: "Use to isolate work in a copy of the game and its files, optionally assigning an agent hand. Only the session owner may create one.",
    about: "Makes a copy of the game, from the session's owner only (its standard streams or its own token; E0474 from anyone else): every file of the game copied into .frost/copies/NAME/ beside the project file (a folder whose name starts with a dot is left out, as the game's own listing leaves it out), and that folder loaded as a game of its own on a thread of its own, started from the person's game as it stands (put in as game.restore puts a moment back) or at a step of the recording. With for, a hand is made for it with a token of its own, written to a join file beside the session's as session.token writes one: a connection that comes by that token is in the copy, and every command it sends (game.step, world.set, frame.capture, blame.value, project.rename, ...) acts on the copy with no new parameter; the owner sends copy: NAME on any command instead. A file saved in the copy's folder is taken in at the copy's next command, as frost dev takes in a save: a script is swapped and keeps its state, a picture is shown as it is now, anything else loads the copy's game again. Nothing a copy does moves the person's game, its step, checksum, snapshots, keyframes, log, hands or files; a copy has no debugger (E0475) and no place for saves. Refused in words (E0476), with nothing left behind: a game handed to the program, a name taken or a folder of that name there from before (never reused or removed: copy.list lists it), a copy that does not load. Refused (E0480), with nothing made, for a tag whose hand works in another copy already, naming that copy: a hand is in one copy, as copy.give holds it. When 16 copies are live, the one idle longest that is not busy is parked first (copy.park); with 256 kept, live and parked, another is refused naming the one idle longest (E0479). Its base and what it is about are kept on disk beside its folder (.frost/copies/NAME.json, which holds no token), so the game served again finds it, parked.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        optional("name", Kind::Text, "The copy's name: 1 to 64 letters, digits, - and _. Left out: copy1, copy2, ..., the first free."),
        optional("for", Kind::Text, "The tag of the hand the copy is for, 1 to 64 characters, as session.token takes one: the hand is made (or found, for a tag given before) with a token of its own and a join file, and is in this copy from then on; refused (E0480) when that hand works in another copy, which the refusal names. Needs a session that writes join files (frost serve --join-file). Left out: no hand; the owner reaches the copy with copy: NAME."),
        optional("mode", Kind::Text, "The hand's mode: \"plan\" (it only reads, in its copy too), \"ask\", \"trial\" or \"free\". Left out: \"trial\"."),
        optional("at", Kind::Integer, "A step of the recording: the copy is played there on its own files, as game.seek plays it. Left out: the person's game as it stands now."),
        optional("about", Kind::Text, "What the copy was made to do, at most 200 characters: kept and given back by copy.list, never read."),
        optional("follow", Kind::Scalar, "true: the copy follows the Stage (copy.stage). Before each command that reaches it, what other copies changed and the Stage's game has taken in comes into its folder and its game, which goes on from its step, in the things its own hand made too: of one field the later change shows, whoever's it is. copy.list, change.test and copy.land see its own changes alone. A file saved from a text read before others' changes takes none of them back: they are kept, and copy.events tells (kept, and over when a later change of another shows in place of its own). One made on another copy's change that has not landed is refused (E0477) until that one lands. Left out: its folder changes by its own hand alone. Not with of.").compact("true: other copies' changes flow into its folder between its commands; of one field the later shows, and copy.events tells whose. Its test and landing hold its own changes alone."),
        optional("of", Kind::Texts, "Copies to see together: a together copy, the game as it stands with each one's changes since its base merged on top in this order, as copy.land merges them (a scene or project file by thing, part and field), refused (E0477) naming what two changed two ways. It is read with copy: NAME as any copy; it has no hand and is never landed, rebased, queued or given (E0552); it is parked like any copy, keeps no record and goes with the session; it goes as soon as one of its copies changes: a request for it looks first and is refused naming that copy (E0552), and copy.list and copy.events find it gone within a few requests. Not with for or at.").compact("Ordered copy names to merge into a temporary, read-only together copy; conflicts refuse it. No hand, landing, rebase, queue or assignment; expires when a source copy changes or the session ends. Not with for or at."),
    ],
    result: &[
        field("copy", Kind::Text, "The copy's name."),
        field("hand", Kind::Integer, "The hand made for it, or null without for."),
        field("file", Kind::Text, "The hand's join file, for frost mcp --join-file, or null without for."),
        field("folder", Kind::Text, "The copy's folder: a whole game, for the hand's own file tools to read, search and change."),
        field("base", Kind::Record, "What the copy started from: {landing, step, checksum}, the number of the game's last landing (0 before any; copy.landed), and the step and the world's checksum its game started at (the person's, when it was made from the game as it stood)."),
        field("bytes", Kind::Integer, "The bytes of the files copied."),
        field("parked", Kind::Text, "The copy parked to make room for it, or null."),
        field("ms", Kind::Number, "How long making it took in the engine: the files copied, the game loaded and started."),
        crate::next::NEXT,
    ],
    run: crate::copies::make,
};

pub(super) const COPY_LIST: Command = Command {
    name: "copy.list",
    summary: "Use to find live or parked copies, their owners, changes, claims and queued landings.",
    about: "Lists the copies of the game, live and parked, for everyone: each with its hand, where its game stands and what it changed against what it was made from. The copies kept in the game's folder by an earlier session are found and listed too, parked, with their bases; a folder there with no record of its base is listed with base, files and behind null, and is never woken, landed or rebased (E0481) until copy.drop takes it away.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("summary", Kind::Scalar, "true: counts and groups, no rows, from what the session holds (no folder read): {landing, queued, count, states: {live, parked, busy}, behind: {\"0\", \"1-9\", \"10+\"}, tests: {passes, failed, none}, groups: [{group, count, live, behind}], claims: the copies that claim anything}, a group a hand's tag up to a / (red/a is in red), else the first word of about, behind in a group the copies behind any landing. For an editor showing hundreds of agents. Left out: false."),
        optional("group", Kind::Text, "Only the copies of this group, as summary names groups. Left out: all."),
        optional("after", Kind::Text, "Only the copies made after this one: the next of the page before it. Left out: from the first."),
        optional("limit", Kind::Integer, "At most this many copies; next then names the last listed, to ask after it. Left out: 100, and next when there are more."),
    ],
    result: &[field("landing", Kind::Integer, "The number of the game's last landing: 0 before any."), field("queued", Kind::Texts, "The copies whose landings are in the landing queue (copy.queue), in the order asked."), field("next", Kind::Text, "With limit, the last copy listed when more come after it: ask with after: next. Else null."), field("copies", Kind::Records, "One {copy, hand, who, for, about, mode, state, busy, held, moment, shared, step, checksum, base, behind, files, says, test, tests, last_change, last_run, bytes, idle_s, folder, follows} per copy, in the order they were made. hand, who and mode are its hand's (null for a copy made without for); for is the tag it was made for or last given to, kept in its record with the name its hand said it goes by: served again, it is listed by them with no hand, and session.token for that tag gives its hand the copy again, never the game; follows is whether others' changes come into its folder (copy.make {follow}); state is \"live\" or \"parked\" (its game let go: the next command that reaches it wakes it); held is, for a parked copy, the bytes it holds beyond its folder (its moment, and what it knows of its files by hash), null for a live one; shared is, for a parked copy with a moment, how many parked copies share that one moment (copies made from one moment of the game share it while they have not moved; held then counts its share), null for a live one; moment is, for a parked copy, whether it keeps a moment of its game (false for one found again after the game was served again: it wakes at its step, played on the recording), null for a live one. busy is true while its game is carrying out a command: the copy is listed without waiting for it, step, checksum, last_change and last_run as they were when it last finished one. step and checksum are where its game stands. base is copy.make's, its landing moved by copy.rebase (to the game's last) and by its own landing (whose changes are then no longer its own to land); behind counts the landings of other copies since, which it does not play until its copy.rebase. files is what its folder changed from what was copied (what a picture check leaves beside a kept picture, shots/NAME.new.png and NAME.diff.png, is never a copy's change, and never lands): one {path, line, added, removed} per file changed, added or taken away, line the first line, from 1, that is not as it was, added and removed the lines it adds and takes away (all three null for a file that is not text). says and test are what its last change.test said and came to: test {passes, on, line, first: [{part, step}], n}, first the step each said part first differs at, or null before any test; tests {run, failed} counts its tests, a landing's among them. last_change is the last file it took in: {what: \"file\", name, line, step, n, error}, line the first line of it that is not as it was before, error why it could not be taken in (the copy runs on as it was) or null. last_run is its last game.step, game.seek or game.try that left its game at the end of the recording: {to_step, checksum, n}. n counts the copy's changes, runs and tests, so a run whose n is above the last change's is a run after it, and a test whose n is below it is of an older change. claims is its claim (copy.claim), {things, files, about}, or null. of is, for a together copy (copy.make {of}), the copies it is of, null for any other. bytes is what its folder holds (files and bytes are read again only when the copy's folder, by each file's length and time, or its base is not as when last listed); idle_s the seconds since anything was asked of it; folder where it is.")],
    run: crate::copies::list,
};

pub(super) const COPY_DROP: Command = Command {
    name: "copy.drop",
    summary: "Use to discard a copy and delete its folder and record. Only the owner or the copy's own hand may drop it.",
    about: "Drops a copy, live or parked: its game stops and its folder and record are removed. A copy busy with a command is not waited for: it is gone from the list at once, and its folder is removed when that command ends. The owner drops any copy; a hand in a copy drops its own (E0474 for another). The hand stays the copy's: what it sends from then on is refused (E0473), never carried out in the person's game.",
    trust: Trust::Write,
    read_only: false,
    params: &[optional("copy", Kind::Text, "The copy to drop. Left out: the hand's own.")],
    result: &[
        field("dropped", Kind::Text, "The copy dropped."),
        field("copies", Kind::Integer, "How many copies are kept now, live and parked."),
        field("busy", Kind::Scalar, "Whether it was busy with a command: its folder is then removed when that command ends."),
        field("bytes", Kind::Integer, "The bytes its folder held."),
        field("problem", Kind::Text, "Null, or why its folder could not all be removed."),
    ],
    run: crate::copies::drop_copy,
};

pub(super) const COPY_LAND: Command = Command {
    name: "copy.land",
    summary: "Use to merge a copy's changes into the person's game after replay checks. Conflicts or unexpected changes hold the landing; an agent needs free mode.",
    about: "Lands a copy's changes in the person's game. What the copy changed since its base (copy.list's files) is merged onto the game's files as they are now: a scene or project file (.toml) by thing, part and field, so changes to other things, other parts or other fields of one part all land (things and parts added or taken away as a set, the order of things kept by name; a value written over lines, a tilemap's rows, merged by its lines; the run frost test --write writes, replay and checkpoints, the game's, written again by the landing), and any other text, or a .toml that cannot be read so, line by line. The same field changed on both sides in two ways (or lines, or touching lines, of another text) is refused naming the file and, for a field, its thing, part and field and the base's value and each side's (E0477, each clash in data.clashes as {path, thing, part, field, base, ours, theirs, lines: {ours, theirs}, by}), nothing written. The merged files are played over the game beside it on the recording and held to what the copy says, as change.test {copy} holds them; when a landing since the copy's base said a part this one says too (one thing's part, mark_3.Rect.color, and another thing's never overlap), a third game plays the copy alone (its whole folder), and that part must be in the merged game what it is there, from its step on, or the landing is held saying where, with both values and that landing. A change that passes is written as one change of the session's journal (project.undo takes it back byte for byte), with the recorded run it now comes to in the project file and each shot it changed as said in shots/, so frost test passes after; each saved test of the game (another project file beside it that records a run, its test_of this game's or none) is held the same way on its own recording, and the run it now comes to is written in the same change, so it passes after too; a saved test that moves where the copy did not say holds the landing, naming it; one whose run did not hold before is left as it was; the game is loaded again from its files. The owner lands any copy; a copy's hand lands its own in the mode free only, and otherwise is told it waits for the person, with the test, and nothing is written. Every landing and every one held is kept in the landing log (copy.landed). Other copies play it only at their own copy.rebase. E0478: nothing to land, or a file that could not be written (nothing is).",
    trust: Trust::Write,
    read_only: false,
    params: &[
        optional("copy", Kind::Text, "The copy to land. Left out: the hand's own."),
        optional("says", Kind::Texts, "What the change changes, as change.test's says. Left out: what the copy's last change.test said."),
    ],
    result: &[
        field("landed", Kind::Scalar, "Whether it was written."),
        field("landing", Kind::Integer, "The landing's number, from 1, or null."),
        field("change", Kind::Integer, "The change of the session's journal it made (project.undo), or null."),
        field("wrote", Kind::Records, "One {path, sha256} per file written, sha256 null for one taken away: the merged files, the project file when the run moved, each saved test whose run moved, and the shots it changed."),
        field("waits", Kind::Text, "\"the person\" when the test passes and the hand may not land by itself; else null."),
        field("line", Kind::Text, "What became of it, in a sentence: landed, held (the test's sentence, and for two that fail together the landing it is on top of and copy.rebase), or waiting."),
        field("test", Kind::Record, "The test, as change.test {copy} answers it, on: {landing} the game it was played on; with the stage tests and saved, one {run, passes, held, wrote, line} per saved test of the game: run its project file, passes whether it differs only where the copy said on its recording, held whether its run held before (one that did not is not held to the change), wrote whether its new run is written."),
        field("reloaded", Kind::Scalar, "When landed: whether the game loaded again from its files."),
        field("problem", Kind::Text, "When landed: null, or why the game did not load again (it runs on as it was)."),
        field("claimed", Kind::Records, "When landed: other copies' claims (copy.claim) on the things or files it landed, {thing | file, copy, about} each; it landed all the same."),
        field("ms", Kind::Number, "How long the landing took in the engine."),
        crate::next::NEXT,
    ],
    run: crate::copies::land,
};

pub(super) const COPY_REBASE: Command = Command {
    name: "copy.rebase",
    summary: "Use to bring landed changes into a copy while preserving its own edits. Conflicts leave its files unchanged.",
    about: "Puts a copy on what has landed: the game's files as they are now, with the copy's changes since its base merged onto them as copy.land merges them (a scene or project file by thing, part and field), are written into the copy's folder, and taken in by its game at its next command, as a save is. Its base is then the game's files and its landing the last (behind 0). A field (or lines of another text) changed on both sides in two ways is refused naming it, as copy.land refuses it (E0477, data.clashes), nothing written. A copy never takes a landing in by itself. The owner rebases any copy; a copy's hand its own.",
    trust: Trust::Write,
    read_only: false,
    params: &[optional("copy", Kind::Text, "The copy to rebase. Left out: the hand's own.")],
    result: &[
        field("copy", Kind::Text, "The copy."),
        field("base", Kind::Record, "{landing}: the landing it is on now."),
        field("merged", Kind::Texts, "The files of its folder written: the game's changes, merged with its own where it had any."),
        field("untouched", Kind::Texts, "The files it changed that the game did not: its own as they were."),
        field("ms", Kind::Number, "How long it took in the engine."),
    ],
    run: crate::copies::rebase,
};

pub(super) const COPY_LANDED: Command = Command {
    name: "copy.landed",
    summary: "Use to inspect the persistent history of successful and held landings.",
    about: "The landing log of the game, for everyone: each landing and each one held, oldest first. It is kept on disk (.frost/landings.json beside the project file), so the game served again goes on numbering its landings; an entry of an earlier session has change and undone null, since the journal project.undo takes changes back from is the session's.",
    trust: Trust::Read,
    read_only: true,
    params: &[optional("after", Kind::Integer, "Only the entries after this n. Left out: all.")],
    result: &[
        field("landing", Kind::Integer, "The number of the game's last landing: 0 before any."),
        field("entries", Kind::Records, "One {n, landing, copy, who, about, files, says, first, verdict, line, by, at, tests, change, undone, stages} per landing or landing held: n its place in the log, landing its number (null when held), files the lines it changed of the game ({path, from, to, added, removed}, added and removed its lines, as copy.diff counts them), says what it said, first the step each said part first differed at ({part, step}), verdict \"landed\" or \"held\", line the sentence, by \"the person\" (the owner's) or \"itself\" (a free hand's own), at the seconds since 1970 it was asked, tests {run, failed} the copy's tests until then, change the journal's change and undone whether project.undo took it back (kept for this session even after the inverse leaves the 64-change journal), stages each stage its test answered ({name, passes, line})."),
    ],
    run: crate::copies::landed,
};

pub(super) const COPY_PARK: Command = Command {
    name: "copy.park",
    summary: "Use to release a copy's running game while retaining its files and moment for the next command. A busy copy cannot be parked.",
    about: "Parks a copy: its game is let go, and its folder, its base and one moment of its game are kept (under 100 KB beyond its folder); the next command that reaches it wakes it from that moment, its game loaded again from its folder, as making one does, so it goes on as it would have. A copy is parked by itself too: idle ten minutes (looked at as each request is taken in), or the one idle longest when a seventeenth would be live. A copy busy with a command is not parked (E0481). The owner parks any copy; a copy's hand its own.",
    trust: Trust::Write,
    read_only: false,
    params: &[optional("copy", Kind::Text, "The copy to park. Left out: the hand's own.")],
    result: &[
        field("copy", Kind::Text, "The copy."),
        field("parked", Kind::Scalar, "true."),
        field("was", Kind::Text, "\"live\", or \"parked\" when it was parked already."),
        field("step", Kind::Integer, "The step its game stood at."),
        field("checksum", Kind::Text, "The world's checksum there."),
        field("held", Kind::Integer, "The bytes it holds parked beyond its folder: the moment, and what it knows of its files, by hash."),
        field("ms", Kind::Number, "How long parking it took in the engine."),
    ],
    run: crate::copies::park,
};

pub(super) const COPY_GIVE: Command = Command {
    name: "copy.give",
    summary: "Use as the session owner to assign a copy to an agent hand and issue its join file. The former hand loses access to that game.",
    about: "Gives a copy to the hand of a tag, from the session's owner only (E0474 from anyone else): the hand is made (or found, for a tag given before) with a token of its own and a join file, as copy.make {for} makes one, and is in the copy from then on. The hand the copy had is in no game from then on: what it sends is refused (E0480), never carried out in the person's game. Refused (E0480) for a hand that is in another copy, and (E0481) for a copy found with no record. A copy found again after the game was served again has no hand until it is given one.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        field("copy", Kind::Text, "The copy to give."),
        field("to", Kind::Text, "The tag of the hand to give it to, 1 to 64 characters."),
        optional("mode", Kind::Text, "The hand's mode: \"plan\", \"ask\", \"trial\" or \"free\". Left out: \"trial\"."),
    ],
    result: &[
        field("copy", Kind::Text, "The copy."),
        field("hand", Kind::Integer, "The hand it is given to."),
        field("file", Kind::Text, "That hand's join file, for frost mcp --join-file."),
        field("from", Kind::Integer, "The hand it had, or null."),
        field("mode", Kind::Text, "The hand's mode."),
    ],
    run: crate::copies::give,
};

pub(super) const COPY_QUEUE: Command = Command {
    name: "copy.queue",
    summary: "Use to queue a copy for a batch landing without merging or testing yet. An agent needs free mode.",
    about: "Puts a copy's landing in the landing queue, at its end: the queue keeps the order landings were asked in, and copy.flush lands them, many at a time, each test run shared by a batch. The owner queues any copy; a copy's hand its own in the mode free only (E0550 otherwise). A copy already in the queue is refused (E0550). Nothing is merged or tested until copy.flush; copy.list's queued lists the queue.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        optional("copy", Kind::Text, "The copy whose landing to queue. Left out: the hand's own."),
        optional("says", Kind::Texts, "What the change changes, as copy.land's says. Left out: what the copy's last change.test said."),
    ],
    result: &[
        field("copy", Kind::Text, "The copy."),
        field("place", Kind::Integer, "Its place in the queue, from 1."),
        field("queued", Kind::Integer, "How many landings the queue holds now."),
    ],
    run: crate::copies::queue,
};

pub(super) const COPY_FLUSH: Command = Command {
    name: "copy.flush",
    summary: "Use as the session owner to test and land queued copies in batches.",
    about: "Lands the landing queue, the session's owner only (E0550 otherwise), in the order it was asked. From its head, a batch is the longest run of queued landings, up to max, that merge onto the game and onto each other as copy.land merges (by thing, part and field) and whose parts said overlap no other member's (one thing's part and another thing's never do); the batch is merged in queue order and tested once over the game, as copy.land tests one copy, saying every part its members say, with the saved tests once. Passing, each member is written as a change of its own in the session's journal and a landing of its own in the log (copy.landed), with its own lines, in queue order (the last also carries the run and the shots the test wrote), so project.undo takes back the last member alone, as after landings one by one; each copy is on what it landed. Failing, the batch is cut in two and each half tested on the game as it is then, the first half landed before the second is tried, down to the landing that fails, which is held with its test's sentence: a batch of K with one landing that fails costs at most 1 + 2 log2(K) runs. A landing that clashes with the game is refused (E0477, its sentence in refused), one with nothing to land too (E0478); one that another landing since its base said a part of is played alone too, so it lands by itself, as copy.land lands it. The same requests in the same order land the same way.",
    trust: Trust::Write,
    read_only: false,
    params: &[optional("max", Kind::Integer, "The most landings one batch holds, 1 to 256. Left out: 64, a chosen number, not a measured one: a batch of 64 with one landing that fails costs at most 13 runs. Each flush answers its runs and what it held, so a real party's rate of failure can set it.")],
    result: &[
        field("landed", Kind::Records, "One {copy, landing, change} per landing written, in the order landed."),
        field("held", Kind::Records, "One {copy, line} per landing whose test failed: what it differs in that it did not say."),
        field("refused", Kind::Records, "One {copy, code, line} per landing not tried: a clash with the game (E0477), nothing to land (E0478), a copy that is gone (E0473)."),
        field("batches", Kind::Records, "One {copies, runs, split} per batch: its members in queue order, the test runs it took, and split the sentence of each test of more than one landing that failed, after which they were cut in two."),
        field("runs", Kind::Integer, "How many test runs the flush took in all."),
        field("max", Kind::Integer, "The most landings a batch held in this flush (max, or 64)."),
        field("line", Kind::Text, "What it came to, in a sentence."),
        field("ms", Kind::Number, "How long the flush took in the engine."),
    ],
    run: crate::copies::flush,
};

pub(super) const COPY_EVENTS: Command = Command {
    name: "copy.events",
    summary: "Use to follow copy activity and landing results since the last poll.",
    about: "What the party did, in order, for an editor's Party column and anyone watching it work: one event per copy made, working, asked to land, tested, landed, held, refused, queued, rebased, parked, given or dropped. working is found as the events are asked: a copy whose folder was saved since it was last seen, with the files, things and fields it changed of its base. A copy that follows the Stage (copy.make {follow}) is told two things more, {place, by, yours, theirs, line} each, the newest alone of each place: kept, that its file was saved with an old text there, so the change of by stays and is back in the file (saved so again once this is read, it is the copy's word), and over, that by changed the place later than the copy did, which shows, the copy's own still being what it lands. Ask with after: the n of the last event seen, to have only what came since. The session keeps the last 10,000, in memory: served again, the stream starts again from n 0 with a later started, so a client that sees started change (or n below the after it asked with) lists afresh (copy.list {summary}).",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("after", Kind::Integer, "Only the events after this n. Left out: from the first kept."),
        optional("limit", Kind::Integer, "At most this many events, up to 500; next then says where to go on. Left out: 500."),
    ],
    result: &[
        field("n", Kind::Integer, "The number of the last event: ask after it next."),
        field("started", Kind::Number, "When this session's stream began, in seconds since 1970: another than before means the game was served again and the stream started again."),
        field("next", Kind::Integer, "When more events come after these: the n of the last given, to ask after it. Else null."),
        field("events", Kind::Records, "One {n, at, copy, who, what, ...} per event, oldest first: at the seconds since 1970, who the copy's hand's tag or null, what one of made {about}, working {files, things, fields}, asked {says}, tested {passes, line}, landed {landing, change, things, fields, claimed; batch when a queue landed it}, held {line}, refused {code, line, clashes}, queued {place}, rebased {landing, merged}, parked, given {hand, from, mode}, dropped, claimed {things, files, about}, released, kept and over {place, by, yours, theirs, line} (place {file, thing, part, field} or {file, function}; by the other copies; yours and theirs the two texts, at most 200 characters). things are the scene things it changed, fields each as thing.part.field (thing.part for a value that is not an inline table's field)."),
    ],
    run: crate::copies::events,
};

pub(super) const COPY_STAGE: Command = Command {
    name: "copy.stage",
    summary: "Use to see every copy's changes at once on one live world, the Stage, and who made each. Name copy \"stage\" on a command to read or play it.",
    about: "The Stage: one live world with every copy's changes on it at once, landed or not, made at the first ask and kept up with every save. Any hand names copy: \"stage\" on a command that reads or plays (frame.capture, world.get, game.step); before it is answered every copy's folder is looked at, and what each changed of its base is on the Stage. Changes merge by themselves: of a scene or project file by thing, part and field, of a script by function and then by line, of another text by line. Of one field two copies changed, or of the same lines, the later change shows and under names both. A thing taken away is away unless another copy has a change in it. The Stage's game goes on from the step it stood at; a change it does not load with, or fails one of its next 60 steps with, waits with the reason, and what stood before stays. Nothing lands by being on it: copy.land tests and lands as ever, and the Stage is never landed, rebased, queued or given, nor sent a command that writes files (E0615). A copy landed or dropped leaves nothing of its own there. It goes with the session.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("after", Kind::Integer, "Only the edits after this n. Left out: from the first kept."),
        optional("limit", Kind::Integer, "At most this many edits, up to 500; next then says where to go on. Left out: 500."),
    ],
    result: &[
        field("n", Kind::Integer, "The number of the last edit: ask after it next. Below the after you asked with: the Stage was made again, so read it from 0."),
        field("edits", Kind::Records, "One {n, copy, hand, who, at, what, to} per edit, in the order they came: who made it (copy, its hand or null, and who that is or null), at {file, thing, part, field} or {file, function} (the names that apply), what one of made, changed, gone, back (as the game has it: taken back, landed, or its copy dropped), to its text now, at most 200 characters, or null. The last 10,000 are kept."),
        field("next", Kind::Integer, "When more edits come after these: the n of the last given, to ask after it. Else null."),
        field("waits", Kind::Records, "What is not on the Stage: {copy, path, why} each; copy null for a file of the game itself."),
        field("under", Kind::Records, "Each place where the edits of several copies stand: {at, copies, shows}, shows the copy whose edit shows there."),
        STEP,
        field("checksum", Kind::Text, "The Stage's world's checksum at that step."),
    ],
    run: crate::copies::stage,
};

pub(super) const COPY_CLAIM: Command = Command {
    name: "copy.claim",
    summary: "Use to tell collaborators which scene things or files a copy is working on. Claims are advisory and do not lock edits.",
    about: "Puts a light claim of a copy on scene things and files, so two agents do not build the same thing: advisory. Everyone sees it (copy.list's claims, copy.events' claimed); a landing that touches a thing or file another copy claims lands as ever and says whose it was (copy.land's claimed); nothing waits on a claim, so a party cannot deadlock. Each call adds to the copy's claim; release ends it. It ends too when the copy lands what it claimed (that thing or file), or is dropped. In memory: the session's: served again, every claim is gone while the copies stay, and a client that sees copy.events' started change claims again. The owner claims for any copy; a copy's hand for its own.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        optional("copy", Kind::Text, "The copy that claims. Left out: the hand's own."),
        optional("things", Kind::Texts, "Scene things, by name, added to its claim."),
        optional("files", Kind::Texts, "Files, by their path from the project file's folder, added to its claim."),
        optional("about", Kind::Text, "What it is doing with them, in a few words."),
        optional("release", Kind::Scalar, "true: ends the copy's claim."),
    ],
    result: &[
        field("copy", Kind::Text, "The copy."),
        field("claims", Kind::Record, "Its claim now, {things, files, about}, or null when it has none."),
        field("others", Kind::Records, "Other copies' claims on the same things or files: {thing | file, copy, about} each. Nothing is refused for them."),
    ],
    run: crate::copies::claim,
};

pub(super) const COPY_DIFF: Command = Command {
    name: "copy.diff",
    summary: "Use to review a copy's changes or a landing's edits as bounded file diffs.",
    about: "What a copy changed, or what a landing wrote, line by line, for everyone (an editor's Landing panel): for copy, each file it changed, added or took away against its base, the files copy.list's files counts; for landing, each file that landing wrote against the files just before it, read from the texts the landing log keeps (.frost/copies/.texts, by hash), so it is answered after the game is served again too, with undone when project.undo took it back. Bounded: 400 lines in all and 400 characters a line, a line cut marked cut and truncated true when anything was left out (added and removed always count every line); a file that is not text gives its sizes, in bytes, and no hunks. Nothing is written. The texts of the most recent 256 landings are kept (about 27 KB a landing of Ballast: a chosen number); an older landing's diff, its texts let go as later ones landed, is refused in words saying so (E0551), its copy.landed entry with its counts and stages staying. A landing that is not there, or whose kept texts are gone (an older engine's, or removed), is refused in words (E0551), never guessed.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("copy", Kind::Text, "The copy whose changes to show. Left out with no landing: the hand's own."),
        optional("landing", Kind::Integer, "The landing whose writes to show, as copy.landed numbers them: in place of copy."),
        optional("context", Kind::Integer, "Lines kept as they were shown around each change, 0 to 3. Left out: 0."),
    ],
    result: &[
        field("files", Kind::Records, "One {path, added, removed, binary, hunks} per file: added and removed its lines (bytes for one that is not text), hunks [{old_from, new_from, lines: [{op, text, cut?}]}] with op \"+\", \"-\" or \" \" and old_from, new_from the first line of each side, from 1."),
        field("truncated", Kind::Scalar, "Whether lines, or the end of a line, were left out."),
        field("copy", Kind::Text, "The copy, or the copy whose landing it was."),
        field("landing", Kind::Integer, "For a landing: its number."),
        field("undone", Kind::Scalar, "For a landing: whether project.undo took it back, retained in this session after journal eviction; null for one of an earlier session."),
    ],
    run: crate::copies::diff,
};
