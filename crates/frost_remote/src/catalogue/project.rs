//! The project: what the game is made of, as files.

use super::*;

pub(super) const PROJECT_ADD: Command = Command {
    name: "project.add",
    summary: "Use to create a scene or script stub and register it in the project file. Writes files and reloads trusted project code.",
    about: "Adds a scene or a script to the game: writes the file from the engine's own stub (a scene with nothing in it; a script with an empty on_scene and step) and names it in the project file's `scenes` or `scripts`, after the last one, every comment and line of the project file kept as written. With `from`, a new scene starts as a copy of a scene of the game instead: that scene's file byte for byte, its things, their parts and its comments as written. With `empty: true`, a new script is a file with nothing in it. It is one change, numbered by `change`: project.undo takes the new file and the project file's line back together, and project.redo makes them again (a project.remove of the same kind and name also takes back a stub or an empty script, and then there is no change left to undo). The running game is not changed: game.reset loads it with the new file, and frost dev, which watches the project file, does that by itself. Refused (E0446), with nothing written, when the name is taken (the project names it, or a file is there), is not a plain path, or is outside the project; when `from` is not a scene the project file names (`scene` or `scenes`) or cannot be read; for `from` with a script, `empty` with a scene, or both at once; and for a game a web page handed to the server.",
    trust: Trust::Trusted,
    read_only: false,
    params: &[
        field("kind", Kind::Text, "\"scene\" or \"script\"."),
        field("name", Kind::Text, "Its path from the project file's folder, `/` between folders, of letters, digits, `-`, `_` and `.`, with or without `.toml` or `.luau`: \"level2\", \"ai/boss\"."),
        optional("from", Kind::Text, "For a scene: the scene of the game to start as a copy of, as the project file names it, with or without `.toml`: \"room1\". Left out: the stub."),
        optional("empty", Kind::Scalar, "For a script, true: write a file with nothing in it, in place of the stub's on_scene and step. Left out: the stub."),
    ],
    result: &[
        field("file", Kind::Text, "The file written, by its path from the project file's folder: \"level2.toml\"."),
        field("project", Kind::Text, "The project file that now names it."),
        field("change", Kind::Integer, "The change's number, for project.undo."),
    ],
    run: crate::add::project_add,
};

pub(super) const PROJECT_REMOVE: Command = Command {
    name: "project.remove",
    summary: "Use to remove a game file or unregister a scene or script. Writes project files and reloads trusted code; file removal refuses remaining uses unless forced.",
    about: "Given `file`, removes any file of the game: it leaves every list of the project file that names it (`scenes`, `scripts`, `libraries`, `data`, `images`, `sounds`, `fonts`, `models`; every other comment and line kept as written) and is taken out of the game. It is one change, numbered by `change`, as a project.rename is: the file is moved into `.frost/removed/N/` beside the game (answered as `kept`), so project.undo puts it and the project file back byte for byte and project.redo removes it again; the folder is the engine's own and may be deleted to let the file go for good. Refused (E0446), with nothing changed, while anything else names it for certain (another key of the project file, a saved test, a scene, a script: the places project.refs lists with followed true), and for the project file itself. `unlist: true` also takes it out of the project file's other keys and lists in the same change (a key's whole line, as `recording = \"run.toml\"` under `[input]`; an item of a list), every other line and comment kept; refused in words for the scene the game starts in (`scene`), for a place that is not a line of its own, and when the project file would no longer load without it. A place that only may name it (a script's call whose name is made as it runs, followed false) refuses too, unless `maybe: true` says to remove it although those remain; the answer lists them. Given `kind` and `name`, takes back a project.add: the scene or script leaves the project file's `scenes` or `scripts` (every other comment and line kept as written) and its file is deleted. Only while the file is still exactly the engine's stub and nothing else in the game names it, so nothing a person wrote is lost: an editor's undo of adding one, not a delete. The running game is not changed. Refused (E0446), with nothing changed, when the project does not name it, it is the scene the game starts in, its file has changed since it was added, or a scene, script or library names it; and for a game a web page handed to the server.",
    trust: Trust::Trusted,
    read_only: false,
    params: &[
        optional("file", Kind::Text, "Any file of the game, by its path from the project file's folder with `/`: \"art/old.png\". Given it, leave out `kind` and `name`."),
        optional("maybe", Kind::Scalar, "With `file`, true: remove it although places that only may name it remain (project.refs's followed false); they are answered as `maybe`. A place that names it for certain still refuses. Left out: such a place refuses."),
        optional("unlist", Kind::Scalar, "With `file`, true: take its name out of the project file's keys and lists beyond the eight lists, in the same change. Left out: such a place refuses."),
        optional("kind", Kind::Text, "\"scene\" or \"script\", with `name`: the undo of a project.add."),
        optional("name", Kind::Text, "Its path from the project file's folder, as project.add was given it or answered it: \"level2\", \"ai/boss.luau\"."),
    ],
    result: &[
        field("file", Kind::Text, "The file deleted, by its path from the project file's folder."),
        field("project", Kind::Text, "The project file that no longer names it."),
        field("unlisted", Kind::Texts, "The project file's lists it was taken out of, once for each time it was named: [\"images\"]; with unlist, the other keys too, each by its path: [\"input.recording\"]."),
        field("wrote", Kind::Records, "{path, sha256} of the project file when it was rewritten, else empty."),
        field("maybe", Kind::Records, "With `file`: {path, line, column, text, followed, why}, as project.refs gives them: the places that may name the file and were left as they are; empty when there is none. Left out with `kind` and `name`."),
        field("change", Kind::Integer, "With `file`: the change's number, for project.undo. Left out with `kind` and `name`, which is no change of its own."),
        field("kept", Kind::Text, "With `file`: where the removed file is kept for project.undo, from the project file's folder: \".frost/removed/1/art/old.png\"."),
    ],
    run: crate::add::project_remove,
};

#[cfg(feature = "script")]
pub(super) const PROJECT_REFS: Command = Command {
    name: "project.refs",
    summary: "Use before moving or deleting an asset, scene or script to locate references to its path in game files.",
    about: "Lists every place in the game that names one of its files: the project file's lists, a scene's fields that hold a path (a picture, a sound, a font), a saved test's scene and test_of, and a script's library, data, scene.load, sound.play and music.play, and any other plain string a script or a file of values (`data`) writes that is the file's path. A name is the file however it is spelled (`./art/hero.png`, and another case of its letters on a disk that takes both for one file). A script's call whose argument is not a literal string cannot be followed without running it: it is listed with followed false, never guessed at. What an editor asks before it renames or removes a file. Changes nothing.",
    trust: Trust::Read,
    read_only: true,
    params: &[field("file", Kind::Text, "The file, by its path from the project file's folder with `/`: \"art/hero.png\". Refused (BadParams) when it is not in the game's folder, or is in .frost or export.")],
    result: &[
        field("file", Kind::Text, "The file, as named."),
        field("refs", Kind::Records, "{path, line, column, text, followed, why}: each place, by its file from the project file's folder, its line and the UTF-16 column the name's text begins at (both from 1), the line's text trimmed, and followed false for a script's call whose file is made as it runs; why says in a word why a place is not followed (\"made\": the name is made as the script runs, so this place may name the file or may not), and is null for one that is. In the order: the game's project file, the other project files beside it (saved tests), its scenes, its scripts."),
        field("read", Kind::Text, "\"text\": the files were read as text, not run."),
        field("columns", Kind::Text, "\"utf16\": how columns are counted."),
    ],
    run: crate::refs::project_refs,
};

#[cfg(feature = "script")]
pub(super) const PROJECT_RENAME: Command = Command {
    name: "project.rename",
    summary: "Use to rename or move a game file and update its references together. Writes files and reloads trusted project code.",
    about: "Renames or moves one file of the game and writes its new name over the old at every place project.refs lists: the project file's lists and keys, the saved tests beside it, the scenes' fields, the files of values, and the plain strings of the scripts (library, data, scene.load, sound.play, music.play and any other), each between its own quotes and in the spelling it had (`./art/hero.png` becomes `./art/knight.png`), every comment and line kept as written; an atlas's `sheet` too. The file's source note and terms (`NAME.from.toml`, `NAME.terms.txt`) go with it. It is one change, numbered by `change`: project.undo puts every file back byte for byte, and project.redo makes it again. The session then loads the game again from its files, as game.reset does (step 0). `dry: true` answers the same and changes nothing. One file at a time: a folder is not renamed. Refused in words, with nothing changed: `to` is taken (E0463); there is no file `from`, or it is a folder (E0464); a path leaves the game's folder, is not plain, or `to` has a part that is not letters, digits, `-`, `_` and `.` (E0465); the ending would change, which says what the file is (E0466); a place names the file and cannot be written over (E0467): a script's call whose argument is made as it runs, a string written with an escape, an atlas's pattern, a model's `uri`, a line of C#, each named in the sentence, unless `force` is true, which renames and answers them as `left`; the game's project file, or a saved test into another folder (E0468); a game a web page handed to the server (E0469). A hand that is planning is refused as for every write (E0447), a dry run too. A renamed scene leaves a recorded run's checksum as it was. A renamed script keeps its recorded runs: a script's `state` is kept under its file's name, which the checksum covers, so each project file at the top of the game's folder that plays the script and records a run (the game's, its saved tests) is played once before anything is written, its run summed as it is and as it is with the new name; when the first is what the file records, the second is written over it in the same change (only the digits of each sum), and the game as accepted beside it (`.frost/accepted/NAME`) is carried too while it is the game on disk, so frost test passes after and project.undo takes all of it back. A run that did not hold before the rename is left as it was (`written: false`). A dry run plays none. A script renamed by hand still fails its test, saying it was renamed. A renamed picture (any file but a script or a scene) keeps its recorded runs the same way: the world holds its name as a text (a `Sprite`'s `image`), so each run is summed with every text the rename writes over read as it is written now, unless a place was left as it was (`force`), when no run is carried and frost test --write accepts it again.",
    trust: Trust::Trusted,
    read_only: false,
    params: &[
        field("from", Kind::Text, "The file, by its path from the project file's folder with `/`: \"art/hero.png\"."),
        field("to", Kind::Text, "Its new path, the same way, each part of letters, digits, `-`, `_` and `.`, with the ending `from` has: \"art/knight.png\". Folders that are not there are made."),
        optional("dry", Kind::Scalar, "true: answer what would be done and change nothing."),
        optional("force", Kind::Scalar, "true: rename although places that name the file cannot be written over, and answer them as `left`."),
    ],
    result: &[
        field("from", Kind::Text, "The file as the disk names it."),
        field("to", Kind::Text, "Its new path."),
        field("rewrote", Kind::Records, "{file, line, was, now}: each name written over, by the file it is in (as it was named before the change), its line from 1, and the name as it was spelled and as it is now."),
        field("left", Kind::Records, "{file, line, text, why}: each place that names the file and was not written over, with the line's text and why; empty unless `force` (or `dry`) let them be."),
        field("moved", Kind::Records, "{from, to}: the file, then its source note and terms when it has them."),
        field("runs", Kind::Records, "{file, was, now, written, accepted}: each project file whose recorded run keeps the renamed script's state, or holds the renamed picture's name, with the run's checksum before the rename and after it, whether the new one was written (false when the run did not hold before the rename), and whether the game as accepted beside it was carried; empty for a scene, a file no world holds and a dry run."),
        field("change", Kind::Integer, "The change's number, for project.undo; null for a dry run."),
        field("dry", Kind::Scalar, "Whether nothing was changed."),
        field("reloaded", Kind::Scalar, "Whether the game was loaded again from its files; false for a dry run, and when it no longer loads (it then runs on as it was)."),
        field("problem", Kind::Text, "Why the game did not load again, as its error says it; null when it did."),
    ],
    run: crate::rename::project_rename,
};

#[cfg(feature = "script")]
pub(super) const PROJECT_UNDO: Command = Command {
    name: "project.undo",
    summary: "Use to undo the last journalled file change from this session. Restores files and reloads trusted project code; refuses conflicting outside edits.",
    about: "Takes back the latest change of the project's files this session made and has not undone (a project.rename, a project.add, or a project.remove of a file): every file it wrote is put back byte for byte, every file it moved goes back to its place, and a folder it made is taken away when empty. The session then loads the game again from its files. Refused (E0470), with nothing changed, when there is no such change, when `change` names another than the latest, or when a file is no longer as the change left it (the sentence names it): nothing written since is lost. The session keeps its latest 64 changes; they are not kept past the session. Instead of change, landing selects one landing from that journal to reverse around later independent edits, using the landing field/line merge and testing against its original says before any project file is written. Its replay sums and changed shots are accepted together; a game with shots requires a graphics adapter. A clash, a failed test, an unknown, expired or already-undone landing, or both selectors is E0470. The inverse is a new journal change (change in the answer), so ordinary undo/redo takes back/makes again the inverse; copy.landed and copy.diff report the original landing as undone while the inverse stands, even after it leaves the 64-change journal. Shots added by that landing are removed with their entries; temporary undo staging is removed after success or refusal. copy.events emits undone with landing and change. See docs/party.md for a headless example.",
    trust: Trust::Trusted,
    read_only: false,
    params: &[
        optional("change", Kind::Integer, "The number the change answered, to be sure which is undone; left out: the latest."),
        optional("landing", Kind::Integer, "Instead of change: reverse this landing while preserving later independent edits, as a new tested change. E0470 on a clash or a landing outside this session's journal."),
    ],
    result: &[
        field("change", Kind::Integer, "The change undone."),
        field("landing", Kind::Integer, "For a selective undo, the landing reversed; change is the new inverse, which ordinary undo/redo takes back/makes again."),
        field("from", Kind::Text, "The file the change renamed, as it is named again; for a project.add, the scene it copied, or \"\"."),
        field("to", Kind::Text, "The name the change gave it; for a project.add, the file it made, now taken away."),
        field("wrote", Kind::Texts, "The files whose text was put back."),
        field("moved", Kind::Records, "{from, to}: each file moved back."),
        field("reloaded", Kind::Scalar, "Whether the game was loaded again from its files."),
        field("problem", Kind::Text, "Why it did not load again; null when it did."),
    ],
    run: crate::rename::project_undo,
};

#[cfg(feature = "script")]
pub(super) const PROJECT_REDO: Command = Command {
    name: "project.redo",
    summary: "Use to reapply the last undone file change if no new change intervened. Writes files and reloads trusted project code.",
    about: "Makes again the change project.undo took back last, while no other change was made since: the same files written and moved. The session then loads the game again from its files. Refused (E0470), with nothing changed, when nothing is undone, when `change` names another, or when a file is no longer as the undo left it.",
    trust: Trust::Trusted,
    read_only: false,
    params: &[optional("change", Kind::Integer, "The number of the change to make again; left out: the one undone last.")],
    result: &[
        field("change", Kind::Integer, "The change made again."),
        field("from", Kind::Text, "The file the change renames."),
        field("to", Kind::Text, "The name it has again."),
        field("wrote", Kind::Texts, "The files whose text was written again, as they are named now."),
        field("moved", Kind::Records, "{from, to}: each file moved."),
        field("reloaded", Kind::Scalar, "Whether the game was loaded again from its files."),
        field("problem", Kind::Text, "Why it did not load again; null when it did."),
    ],
    run: crate::rename::project_redo,
};
