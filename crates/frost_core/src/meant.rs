//! What a mistyped name most likely meant: the one helper every "no such name" error
//! uses (components, fields, keys, files, sounds, pictures, templates, commands,
//! entities, protocol parameters), so each says it the same way: the suggestion first,
//! then the whole list where the error gives one.

/// How many letters must be put in, taken out, changed or swapped with the next to
/// make `one` into `other`, ignoring case: `Transfrom` is one from `Transform`.
pub fn distance(one: &str, other: &str) -> usize {
    let one: Vec<char> = one.chars().flat_map(char::to_lowercase).collect();
    let other: Vec<char> = other.chars().flat_map(char::to_lowercase).collect();
    // Three rows of the table: two back, one back, and this one.
    let mut before: Vec<usize> = vec![0; other.len() + 1];
    let mut last: Vec<usize> = (0..=other.len()).collect();
    for i in 1..=one.len() {
        let mut row = vec![i; other.len() + 1];
        for j in 1..=other.len() {
            let changed = usize::from(one[i - 1] != other[j - 1]);
            row[j] = (last[j - 1] + changed).min(last[j] + 1).min(row[j - 1] + 1);
            if i > 1 && j > 1 && one[i - 1] == other[j - 2] && one[i - 2] == other[j - 1] {
                row[j] = row[j].min(before[j - 2] + 1);
            }
        }
        before = std::mem::replace(&mut last, row);
    }
    last[other.len()]
}

/// The name of `known` that `name` most likely meant: the same name in other case, or
/// the nearest within a quarter of its letters (at least one, at most two). `None` when
/// nothing is that near, or when `name` is itself one of `known`.
pub fn nearest<'a>(name: &str, known: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let letters = name.chars().count();
    let most = (letters / 4).clamp(1, 2);
    let mut best: Option<(usize, &str)> = None;
    for other in known {
        if other == name {
            return None;
        }
        let far = distance(name, other);
        // Two letters are too few to be a name mistyped, unless only the case differs.
        if (far <= most && letters > 2 || far == 0) && best.is_none_or(|(least, _)| far < least) {
            best = Some((far, other));
        }
    }
    best.map(|(_, other)| other)
}

/// ` Did you mean "X"?` for the name of `known` that `name` most likely meant, with a
/// space before it to follow a sentence; empty when none is near (see [`nearest`]).
pub fn did_you_mean<'a>(name: &str, known: impl IntoIterator<Item = &'a str>) -> String {
    nearest(name, known).map_or_else(String::new, |meant| format!(" Did you mean \"{meant}\"?"))
}

/// A name another engine has for something Coldwave calls otherwise: what to write in
/// Luau and in C#, and the reference page that says how (`frost reference PAGE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Habit {
    /// The name in a Luau script.
    pub luau: &'static str,
    /// The name in a C# script.
    pub csharp: &'static str,
    /// The page of `frost reference` for it.
    pub page: &'static str,
}

const fn habit_of(luau: &'static str, csharp: &'static str, page: &'static str) -> Habit {
    Habit { luau, csharp, page }
}

/// Names other engines taught (Unity, Roblox, LÖVE, Defold, Godot), each with what it
/// is here: what `frost reference --search` finds them by. A script's error is told them by
/// `frost_script::guesses`, the one table of what to write instead. Measured: what models write for this API before they read its reference.
const HABITS: &[(&[&str], Habit)] = &[
    (&["destroy", "Destroy", "queue_free"], habit_of("despawn", "World.Despawn", "despawn")),
    (&["Instantiate", "instantiate"], habit_of("spawn", "World.Spawn", "spawn")),
    (
        &["Debug.Log", "Console.WriteLine", "console.log", "print_debug"],
        habit_of("print", "World.Print", "print"),
    ),
    (
        &["Time.deltaTime", "deltaTime", "delta_time"],
        habit_of("the `dt` parameter of `step(dt)`", "the `dt` parameter of `Step`", "step"),
    ),
    (
        &[
            "GetKeyDown",
            "Input.GetKeyDown",
            "isKeyPressed",
            "input.isKeyPressed",
            "wasPressed",
            "input.wasPressed",
            "is_action_just_pressed",
        ],
        habit_of("input.just_pressed", "Input.JustPressed", "input"),
    ),
    (&["GetAxis", "Input.GetAxis", "getAxis", "input.getAxis"], habit_of("input.get", "Input.Get", "input")),
    (
        &["Raycast", "raycast", "Physics.Raycast", "physics.raycast"],
        habit_of("physics.raycast", "Physics.Raycast", "physics"),
    ),
    (
        &["LoadScene", "SceneManager.LoadScene", "change_scene"],
        habit_of("scene.load", "Scene.Load", "scene.load"),
    ),
    (&["GetComponent", "getComponent"], habit_of("get", "World.Get or a component's columns", "get")),
    (
        &["OnCollisionEnter", "onCollisionEnter", "on_collision"],
        habit_of("events(\"contact_enter\")", "Events.Read(\"contact_enter\")", "physics"),
    ),
    (
        &["OnTriggerEnter", "onTriggerEnter"],
        habit_of("events(\"sensor_enter\")", "Events.Read(\"sensor_enter\")", "physics"),
    ),
    (
        &["audio.play", "Audio.Play", "PlayOneShot", "love.audio.play"],
        habit_of("sound.play", "Sound.Play", "sound.play"),
    ),
    (&["vibrate", "Vibrate", "vibrate_handheld"], habit_of("haptic.play", "Haptic.Play", "haptic.play")),
    (&["timer.after", "task.delay", "Invoke"], habit_of("timer", "World.Timer", "timer")),
    (
        &["findByTag", "FindGameObjectsWithTag", "FindObjectsWithTag", "findWithTag", "get_nodes_in_group"],
        habit_of("tagged", "World.Tagged", "tags"),
    ),
    (&["Update", "update", "_process", "_physics_process"], habit_of("step", "Step", "step")),
    (&["Start", "_ready", "Awake"], habit_of("on_scene", "OnScene", "on_scene")),
    (&["require"], habit_of("library", "a library", "library")),
];

/// What `name`, a name another engine has, is called here, when the table of such names
/// has it: by the whole name (`Debug.Log`) or its last part (`GetKeyDown`).
pub fn habit(name: &str) -> Option<Habit> {
    let last = name.rsplit(['.', ':']).next().unwrap_or(name);
    let known = |names: &&[&str]| names.contains(&name) || names.contains(&last);
    HABITS.iter().find(|(names, _)| known(names)).map(|(_, habit)| *habit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_name_is_said_first_and_case_does_not_count() {
        let components = ["Transform", "Rect", "Sprite", "Player"];
        assert_eq!(nearest("Transfrom", components), Some("Transform"));
        assert_eq!(nearest("Rectt", components), Some("Rect"));
        assert_eq!(nearest("rect", components), Some("Rect"));
        assert_eq!(nearest("Rect", components), None, "a known name means nothing else");
        assert_eq!(nearest("Banana", components), None);
        assert_eq!(nearest("ab", ["AB", "ac"]), Some("AB"));
        assert_eq!(nearest("ab", ["ac"]), None, "two letters are too few");
        assert_eq!(did_you_mean("sped", ["speed", "vy"]), " Did you mean \"speed\"?");
        assert_eq!(did_you_mean("zzzz", ["speed"]), "");
        assert_eq!((distance("", "ab"), distance("kitten", "Sitting")), (2, 3));
        assert_eq!((distance("Transfrom", "Transform"), distance("pnog", "pong")), (1, 1));
        assert_eq!(nearest("pnog", ["pong", "arena"]), Some("pong"));
        assert_eq!(habit("Debug.Log").map(|habit| habit.csharp), Some("World.Print"));
        assert_eq!(habit("other:destroy").map(|habit| habit.luau), Some("despawn"));
        assert_eq!(habit("audio.play").map(|habit| habit.page), Some("sound.play"));
        assert_eq!(habit("sound.play"), None);
    }
}
