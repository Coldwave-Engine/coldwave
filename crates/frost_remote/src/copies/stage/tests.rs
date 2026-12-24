//! The proof that every order of the same edits shows the same files, and each rule of what
//! shows where hands meet.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;

use super::edits::{Edit, State};
use super::pieces::{changes, split};
use super::view::{show, Shown};

type Files = BTreeMap<String, Vec<u8>>;

const PROJECT: &str = "scene = \"room.toml\"
scripts = [\"main.luau\"]
libraries = [
    \"kit.luau\",
]

[window]
size = [960, 540]
";

const ROOM: &str = "# The room.
[ball]
Transform = { x = 0, y = 270 }
Rect = { w = 64, h = 64, color = 0x203040 }

# Where it goes.
[gate]
Transform = { x = 1000, y = 0 }

[wall]
Rect = { w = 8, h = 540 }

[room.Tilemap]
legend = \"#.\"
rows = \"\"\"
########
#......#
#......#
#......#
########
\"\"\"

[lamp]
Light = { reach = 40 }
Transform = { x = 5, y = 5 }
";

const MAIN: &str = "-- The rules.
local kit = library(\"kit.luau\")
local SPEED = 5
local JUMP = 300

local function place(e, x, y)
    set(e, \"Transform\", \"x\", x)
    set(e, \"Transform\", \"y\", y)
end

-- What the ball does.
local function ball()
    local e = find(\"ball\")
    place(e, SPEED, JUMP)
    place(e, SPEED + 1, JUMP)
end

local LAMPS = 3

function step(dt)
    ball()
    place(find(\"lamp\"), LAMPS, 0)
end
";

const HERO: &str = "using Coldwave;

public static class Main
{
    const int Speed = 5;

    static int Twice(int n) => n * 2;

    // One step.
    public static void Step(float dt)
    {
        Go(Twice(Speed));
    }

    static void Go(int by)
    {
        World.Set(World.Find(\"ball\"), \"Transform\", \"x\", by);
    }
}
";

fn game() -> Files {
    let texts = [("game.toml", PROJECT), ("room.toml", ROOM), ("main.luau", MAIN), ("Hero.cs", HERO)];
    let mut files: Files = texts.map(|(path, text)| (path.to_owned(), text.into())).into();
    files.insert("notes.txt".into(), (1..30).map(|n| format!("line {n}\n")).collect::<String>().into());
    files.insert("art/ball.png".into(), vec![0x89, b'P', 0xff, 0]);
    files
}

/// A party in memory: a game, a folder for each hand, and what the hands said.
#[derive(Default)]
pub(super) struct Party {
    pub(super) game: Files,
    pub(super) folders: BTreeMap<String, Files>,
    counts: BTreeMap<String, u64>,
    clock: u64,
    state: State,
    said: Vec<Arc<Edit>>,
}

impl Party {
    pub(super) fn new() -> Party {
        Party { game: game(), ..Party::default() }
    }

    /// Saves a file in a hand's folder (none: takes it away), which it was made from the game.
    fn save(&mut self, hand: &str, path: &str, now: Option<&[u8]>) {
        let folder = self.folders.entry(hand.to_owned()).or_insert_with(|| self.game.clone());
        match now {
            Some(now) => folder.insert(path.to_owned(), now.to_owned()),
            None => folder.remove(path),
        };
        let was = self.game.get(path);
        let found = match was.map(Vec::as_slice) == now {
            true => Vec::new(),
            false => changes(path, was.and_then(|was| std::str::from_utf8(was).ok()), now),
        };
        self.clock += 1;
        let n = self.counts.entry(hand.to_owned()).or_default();
        for edit in self.state.told(hand, path, found, (self.clock, 0), n) {
            assert!(self.state.join(&edit), "a hand's new edit is news");
            self.said.push(edit);
        }
    }

    /// Changes a text of a hand's folder, `from` made `to`.
    fn edit(&mut self, hand: &str, path: &str, from: &str, to: &str) {
        let had = self.folders.get(hand).unwrap_or(&self.game)[path].clone();
        let had = String::from_utf8(had).unwrap();
        assert!(had.contains(from), "{hand} has no {from} in {path}");
        self.save(hand, path, Some(had.replacen(from, to, 1).as_bytes()));
    }

    pub(super) fn shown(&self, path: &str) -> Shown {
        shown(&self.game, &self.state, path)
    }

    fn text(&self, path: &str) -> String {
        String::from_utf8(self.shown(path).bytes.expect("there")).unwrap()
    }

    /// Whose edits stand together in a file, and whose shows: `ball.Rect.w of room.toml: a b, b`.
    fn under(&self, path: &str) -> Vec<String> {
        let shown = self.shown(path).under;
        shown
            .iter()
            .map(|one| format!("{}: {}, {}", super::pieces::said(&one.at), one.hands.join(" "), one.shows))
            .collect()
    }
}

fn shown(game: &Files, state: &State, path: &str) -> Shown {
    let edits: Vec<&Edit> = state.of(path).map(AsRef::as_ref).collect();
    show(path, game.get(path).map(Vec::as_slice), &edits)
}

/// Numbers that look like chance and are the same every time (splitmix64).
pub(super) struct Chance(pub(super) u64);

impl Chance {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub(super) fn below(&mut self, most: usize) -> usize {
        (self.next() % most as u64) as usize
    }

    pub(super) fn of<'t, T>(&mut self, all: &'t [T]) -> &'t T {
        &all[self.below(all.len())]
    }
}

/// One save of one hand: a number of the scene, a thing or a function made or taken away, a line
/// of a script or a text, a name in the project's lists, a whole file, or all of it taken back.
pub(super) fn work(party: &mut Party, hand: &str, chance: &mut Chance) {
    let folder = party.folders.get(hand).unwrap_or(&party.game).clone();
    let text = |path: &str| folder.get(path).map(|bytes| String::from_utf8(bytes.clone()).unwrap());
    let n = chance.below(90) + 10;
    let mine = format!("{hand}{}", chance.below(3));
    let (path, now) = match chance.below(14) {
        0..=3 => {
            // A number of the scene, any of them: hands meet on some.
            let Some(room) = text("room.toml") else { return };
            let starts = |at: &usize| room[*at..].starts_with(|c: char| c.is_ascii_digit());
            let numbers: Vec<usize> =
                room.match_indices(" = ").map(|(at, _)| at + 3).filter(starts).collect();
            let Some(at) = (!numbers.is_empty()).then(|| *chance.of(&numbers)) else { return };
            let end = at + room[at..].find([',', ' ', '}', '\n']).unwrap();
            ("room.toml", Some(format!("{}{n}{}", &room[..at], &room[end..])))
        }
        4 => {
            let Some(room) = text("room.toml").filter(|room| !room.contains(&format!("[{mine}]"))) else {
                return;
            };
            // Before a thing, or last.
            let things: Vec<usize> =
                room.match_indices("\n[").map(|(at, _)| at + 1).chain([room.len()]).collect();
            let at = *chance.of(&things);
            (
                "room.toml",
                Some(format!("{}[{mine}]\nRect = {{ w = {n}, h = 1 }}\n\n{}", &room[..at], &room[at..])),
            )
        }
        5 => {
            let Some(room) = text("room.toml") else { return };
            let things: Vec<usize> = room.match_indices("\n[").map(|(at, _)| at + 1).collect();
            if things.is_empty() {
                return;
            }
            let from = chance.below(things.len());
            let to = things.get(from + 1).copied().unwrap_or(room.len());
            ("room.toml", Some(format!("{}{}", &room[..things[from]], &room[to..])))
        }
        6 => {
            let Some(room) = text("room.toml") else { return };
            (
                "room.toml",
                Some(room.replacen(
                    "#......#",
                    &format!("#{:.<6}#", chance.below(9999)),
                    1 + chance.below(2),
                )),
            )
        }
        7 | 8 => {
            // A line of a script, under one of its own.
            let path = *chance.of(&["main.luau", "Hero.cs", "notes.txt"]);
            let Some(now) = text(path) else { return };
            let ends: Vec<usize> = now.match_indices('\n').map(|(at, _)| at + 1).collect();
            let at = *chance.of(&ends);
            (path, Some(format!("{}// {hand} {n}\n{}", &now[..at], &now[at..])))
        }
        9 => {
            let path = *chance.of(&["main.luau", "notes.txt"]);
            let Some(now) = text(path) else { return };
            let ends: Vec<usize> = now.match_indices('\n').map(|(at, _)| at + 1).collect();
            if ends.len() < 2 {
                return;
            }
            let at = chance.below(ends.len() - 1);
            (path, Some(format!("{}{hand} = {n}\n{}", &now[..ends[at]], &now[ends[at + 1]..])))
        }
        10 => {
            let Some(main) = text("main.luau").filter(|main| !main.contains(&format!("function {mine}(")))
            else {
                return;
            };
            let functions: Vec<usize> = main.match_indices("\nend\n").map(|(at, _)| at + 5).collect();
            let Some(at) = (!functions.is_empty()).then(|| *chance.of(&functions)) else { return };
            (
                "main.luau",
                Some(format!(
                    "{}\nlocal function {mine}()\n    return {n}\nend\n{}",
                    &main[..at],
                    &main[at..]
                )),
            )
        }
        11 => {
            let Some(project) = text("game.toml") else { return };
            ("game.toml", Some(project.replacen("scripts = [", &format!("scripts = [\"{mine}.luau\", "), 1)))
        }
        12 => {
            let path = *chance.of(&["art/ball.png", "notes.txt", "enemy.luau", "room.toml"]);
            let bytes: Option<Vec<u8>> = (chance.below(3) > 0).then(|| match path {
                "art/ball.png" => vec![0xff, n as u8],
                _ => format!("-- {hand}\nlocal n = {n}\n").into_bytes(),
            });
            return party.save(hand, path, bytes.as_deref());
        }
        // Taken back, or as it was before: the game's.
        _ => {
            let path = chance.of(&["room.toml", "main.luau", "game.toml", "notes.txt"]).to_string();
            let game = party.game[&path].clone();
            return party.save(hand, &path, Some(&game));
        }
    };
    let now = now.map(String::into_bytes);
    party.save(hand, path, now.as_deref());
}

#[test]
fn ten_hands_edits_show_the_same_files_in_every_order() {
    let hands: Vec<String> = ('a'..='j').map(String::from).collect();
    let mut chance = Chance(1222);
    let mut party = Party::new();
    while party.said.len() < 400 {
        let hand = chance.of(&hands).clone();
        work(&mut party, &hand, &mut chance);
    }
    let paths: BTreeSet<&str> = party.said.iter().map(|edit| edit.at.path.as_str()).collect();
    let files = |state: &State| {
        let all = paths.iter().map(|path| (path.to_string(), shown(&party.game, state, path).bytes));
        all.collect::<BTreeMap<_, _>>()
    };
    let truth = files(&party.state);
    for order in 0..1000 {
        // Every edit, some of them twice, in an order of its own, one of them kept back to the end.
        let mut edits = party.said.clone();
        edits.extend(party.said.iter().filter(|_| chance.below(2) == 0).cloned().collect::<Vec<_>>());
        for at in (1..edits.len()).rev() {
            edits.swap(at, chance.below(at + 1));
        }
        let late = edits.remove(chance.below(edits.len()));
        edits.push(late);
        // They come in a few at a time, and only the files they touch are made again.
        let mut state = State::default();
        let mut stage: BTreeMap<String, Option<Vec<u8>>> = BTreeMap::new();
        let mut rest = &edits[..];
        while !rest.is_empty() {
            let (some, left) = rest.split_at((1 + chance.below(60)).min(rest.len()));
            rest = left;
            let touched: BTreeSet<&str> =
                some.iter().filter(|edit| state.join(edit)).map(|edit| edit.at.path.as_str()).collect();
            for path in touched {
                stage.insert(path.to_owned(), shown(&party.game, &state, path).bytes);
            }
        }
        assert!(state == party.state, "order {order}: another state");
        assert!(stage == truth, "order {order}: other files");
    }
    // The hands did meet: on one place, on a thing taken away, in one script.
    let under: usize = paths.iter().map(|path| party.shown(path).under.len()).sum();
    let waits: usize = paths.iter().map(|path| party.shown(path).waits.len()).sum();
    let standing = party.state.standing().count();
    println!(
        "{} edits of 10 hands, {standing} standing, {under} places with several hands' edits, {waits} waiting: 1,000 orders, one result",
        party.said.len()
    );
    assert!(under > 10 && waits > 0 && standing > 60, "{under} {waits} {standing}");
}

/// Every file of every game of the repository is read by its pieces and put together again.
#[test]
fn a_file_with_nobody_s_edits_is_the_game_s_byte_for_byte() {
    fn again(path: &str, keys: &mut Vec<String>, text: &str, places: &mut usize) {
        let Some(level) = split(path, keys, text) else { return };
        assert_eq!(level.with(&HashMap::<&str, Option<&str>>::new(), &[]), text, "{path} at {keys:?}");
        for piece in level.pieces() {
            *places += 1;
            keys.push(piece.key.clone());
            again(path, keys, piece.text, places);
            keys.pop();
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let (mut files, mut places, mut whole) = (0, 0, Vec::new());
    for path in super::super::files::listed(&root) {
        let bytes = std::fs::read(root.join(&path)).unwrap();
        assert!(show(&path, Some(&bytes), &[]).bytes.as_ref() == Some(&bytes), "{path}");
        files += 1;
        let read = ["toml", "luau", "cs"].iter().any(|kind| path.ends_with(kind));
        if let Some(text) = std::str::from_utf8(&bytes).ok().filter(|_| read) {
            let before = places;
            again(&path, &mut Vec::new(), text, &mut places);
            if places == before && !text.is_empty() {
                whole.push(path);
            }
        }
    }
    println!("{files} files, {places} places; by their lines: {}", whole.join(", "));
    assert!(places > 10_000, "{places}");
}

#[test]
fn the_latest_edit_of_a_field_shows_and_under_names_the_hands() {
    let mut party = Party::new();
    party.edit("ada", "room.toml", "y = 270", "y = 100");
    party.edit("bo", "room.toml", "y = 270", "y = 200");
    party.edit("cy", "room.toml", "w = 64", "w = 32");
    let both = ROOM.replace("y = 270", "y = 200").replace("w = 64", "w = 32");
    assert_eq!(party.text("room.toml"), both);
    assert_eq!(party.under("room.toml"), ["ball.Transform.y of room.toml: ada bo, bo"]);
    // Ada again: the later. And taken back: Bo's.
    party.edit("ada", "room.toml", "y = 100", "y = 50");
    assert_eq!(party.text("room.toml"), both.replace("y = 200", "y = 50"));
    party.edit("ada", "room.toml", "y = 50", "y = 270");
    assert_eq!(party.text("room.toml"), both);
    assert_eq!(party.under("room.toml"), [""; 0]);
}

#[test]
fn a_thing_taken_away_stays_away_unless_another_hand_works_on_it() {
    let gate = "\n# Where it goes.\n[gate]\nTransform = { x = 1000, y = 0 }\n";
    let mut party = Party::new();
    party.edit("ada", "room.toml", gate, "");
    party.edit("bo", "room.toml", "w = 8", "w = 9");
    assert_eq!(party.text("room.toml"), ROOM.replace(gate, "").replace("w = 8", "w = 9"));
    party.edit("bo", "room.toml", "x = 1000", "x = 900");
    assert_eq!(party.text("room.toml"), ROOM.replace("w = 8", "w = 9").replace("x = 1000", "x = 900"));
    assert_eq!(party.under("room.toml"), ["gate of room.toml: ada bo, bo"]);
    // Bo's taken back, it is away again.
    party.edit("bo", "room.toml", "x = 900", "x = 1000");
    assert_eq!(party.text("room.toml"), ROOM.replace(gate, "").replace("w = 8", "w = 9"));
}

#[test]
fn new_things_stand_after_what_each_was_put_after_in_the_order_they_came() {
    let new = |name: &str| format!("\n[{name}]\nRect = {{ w = 1 }}\n");
    let mut party = Party::new();
    party.edit("bo", "room.toml", "\n[wall]", &format!("{}{}\n[wall]", new("one"), new("two")));
    party.edit("ada", "room.toml", "\n[wall]", &format!("{}\n[wall]", new("three")));
    let all = format!("{}{}{}\n[wall]", new("one"), new("two"), new("three"));
    assert_eq!(party.text("room.toml"), ROOM.replace("\n[wall]", &all));
    // Changed again, one keeps its place.
    party.edit("bo", "room.toml", "[one]\nRect = { w = 1 }", "[one]\nRect = { w = 2 }");
    assert_eq!(party.text("room.toml"), ROOM.replace("\n[wall]", &all.replacen("w = 1", "w = 2", 1)));
    // What it was put after goes: it stays where it was.
    let gate = "\n# Where it goes.\n[gate]\nTransform = { x = 1000, y = 0 }\n";
    party.edit("cy", "room.toml", gate, "");
    assert_eq!(
        party.text("room.toml"),
        ROOM.replace(gate, "").replace("\n[wall]", &all.replacen("w = 1", "w = 2", 1))
    );
}

#[test]
fn names_two_hands_add_to_one_list_are_both_in_it() {
    let mut party = Party::new();
    party.edit("ada", "game.toml", "[\"main.luau\"]", "[\"main.luau\", \"enemy.luau\"]");
    party.edit("bo", "game.toml", "[\"main.luau\"]", "[\"main.luau\", \"boss.luau\"]");
    party.edit("cy", "game.toml", "    \"kit.luau\",\n", "    \"kit.luau\",\n    \"look.luau\",\n");
    let both = PROJECT
        .replace("[\"main.luau\"]", "[\"main.luau\", \"enemy.luau\", \"boss.luau\"]")
        .replace("    \"kit.luau\",\n", "    \"kit.luau\",\n    \"look.luau\",\n");
    assert_eq!(party.text("game.toml"), both);
}

#[test]
fn hands_in_a_script_show_by_function_and_the_same_lines_are_the_later_hand_s() {
    let mut party = Party::new();
    party.edit("ada", "main.luau", "place(e, SPEED, JUMP)", "place(e, SPEED, 0)");
    party.edit("bo", "main.luau", "    ball()\n", "    ball()\n    lamp()\n");
    party.edit("bo", "main.luau", "\nfunction step", "\nlocal function lamp()\nend\n\nfunction step");
    party.edit("cy", "main.luau", "\nfunction step", "\nlocal function wind()\nend\n\nfunction step");
    party.edit("cy", "main.luau", "SPEED = 5", "SPEED = 6");
    let all = MAIN
        .replace("place(e, SPEED, JUMP)", "place(e, SPEED, 0)")
        .replace("    ball()\n", "    ball()\n    lamp()\n")
        .replace(
            "\nfunction step",
            "\nlocal function lamp()\nend\n\nlocal function wind()\nend\n\nfunction step",
        )
        .replace("SPEED = 5", "SPEED = 6");
    assert_eq!(party.text("main.luau"), all);
    assert_eq!(party.shown("main.luau").waits, []);
    // Dee, later, in the line Ada changed: Dee's shows, and Ada's waits, named.
    party.edit("dee", "main.luau", "place(e, SPEED, JUMP)", "place(e, 1, JUMP)");
    let shown = party.shown("main.luau");
    assert_eq!(party.text("main.luau"), all.replace("place(e, SPEED, 0)", "place(e, 1, JUMP)"));
    assert_eq!(party.under("main.luau"), ["ball of main.luau: ada dee, dee"]);
    assert_eq!(shown.waits.len(), 1, "{:?}", shown.waits);
    assert_eq!(
        (shown.waits[0].hand.as_str(), shown.waits[0].why.as_str()),
        ("ada", "its change to ball of main.luau, in lines dee changed too, later: that change shows")
    );
}

#[test]
fn a_landing_under_a_hand_s_change_keeps_both_and_what_it_took_away_waits() {
    let mut party = Party::new();
    party.edit("ada", "main.luau", "place(e, SPEED, JUMP)", "place(e, SPEED, 0)");
    party.edit("ada", "room.toml", "x = 1000", "x = 900");
    party.edit("bo", "notes.txt", "line 20\n", "line twenty\n");
    // Meanwhile others landed: in the same function, the thing's end, and the same line.
    let landed = |path: &str, from: &str, to: &str, party: &mut Party| {
        let text = String::from_utf8(party.game[path].clone()).unwrap();
        assert!(text.contains(from));
        party.game.insert(path.into(), text.replace(from, to).into());
    };
    landed("main.luau", "    place(e, SPEED + 1, JUMP)\n", "", &mut party);
    landed("room.toml", "\n# Where it goes.\n[gate]\nTransform = { x = 1000, y = 0 }\n", "", &mut party);
    landed("notes.txt", "line 20\n", "line XX\n", &mut party);
    let main = MAIN
        .replace("place(e, SPEED, JUMP)", "place(e, SPEED, 0)")
        .replace("    place(e, SPEED + 1, JUMP)\n", "");
    assert_eq!(party.text("main.luau"), main);
    let shown = party.shown("room.toml");
    assert_eq!(shown.bytes.as_deref(), Some(&party.game["room.toml"][..]));
    assert_eq!(
        shown.waits[0].why,
        "its change to gate.Transform.x of room.toml, which the game no longer has"
    );
    assert!(party.text("notes.txt").contains("line twenty\n"), "a hand's own line is over the landed one");
}
