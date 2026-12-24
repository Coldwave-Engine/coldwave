//! What the static fields of a `[FusionCompile]` class hold, kept in the world under .NET
//! (docs/fusion-native.md, "Static fields").

use super::*;

const STATICS: &str = r#"
using System.Collections.Generic;
using Coldwave;

[State] public struct Seen { public int Count; public int Sum; }

[FusionCompile]
public static class Counter
{
    static int count;
    static readonly List<int> all = new List<int>();

    public static void Step(float dt, ref Seen seen, TransformColumns transform)
    {
        count++;
        all.Add(count);
        // The thing's place says to stop, after the static fields were written.
        if (transform.X[0] == 3f)
        {
            transform.X[0] = 4f;
            transform.X[transform.X.Length + 5] = 0f;
        }
        int sum = 0;
        foreach (int one in all) sum += one;
        seen.Count = count;
        seen.Sum = sum;
    }
}
"#;

/// What the static fields of a `[FusionCompile]` class hold is in the world under .NET
/// too (docs/fusion-native.md, "Static fields"): kept by value after every step, put back
/// when the world is, and as it was before a step that throws.
#[test]
fn the_static_fields_of_a_marked_class_are_in_the_world_and_put_back_with_it() {
    let (mut world, transform, thing) = world();
    let mut host = CsharpHost::new();
    host.load("counter.cs", STATICS).unwrap();
    host.settle(&mut world).unwrap();
    let seen = |world: &World| {
        let Some(Data::Table(fields)) = world.state("counter.cs") else { return "nothing".to_owned() };
        let field = |(key, value): &(DataKey, Data)| match (key, value) {
            (DataKey::Text(key), Data::Number(number)) => format!("{key}={number}"),
            (DataKey::Text(key), Data::Text(_) | Data::Numbers(_)) => key.to_string(),
            other => format!("{other:?}"),
        };
        fields.iter().map(field).collect::<Vec<_>>().join(" ")
    };
    host.step(&mut world, 0.25).unwrap();
    host.step(&mut world, 0.25).unwrap();
    assert_eq!(seen(&world), "Count=2 Sum=3 static fields", "the fields are a key of the script's state");

    // The world put back is the game put back: the class's own fields with it.
    let then = world.clone();
    for _ in 0..3 {
        host.step(&mut world, 0.25).unwrap();
    }
    assert_eq!(seen(&world), "Count=5 Sum=15 static fields");
    world = then;
    host.step(&mut world, 0.25).unwrap();
    assert_eq!(seen(&world), "Count=3 Sum=6 static fields", "not 6 and 21: the list is as it was at step 2");
    let sum = world.checksum();

    // A step that throws after writing them leaves them as they were before it.
    world.set(thing, transform, "x", Value::F32(3.0)).unwrap();
    let error = host.step(&mut world, 0.25).unwrap_err();
    assert_eq!(error.line(), Some(21), "{error}");
    assert_eq!(seen(&world), "Count=3 Sum=6 static fields");
    host.step(&mut world, 0.25).unwrap();
    assert_eq!(seen(&world), "Count=4 Sum=10 static fields", "not 5 and 19");
    assert_ne!(world.checksum(), sum, "the checksum covers what the static fields hold");
}

/// New code with other static fields starts from its own (a run of other fields is not
/// put back), and the same code loaded again goes on from what the world keeps.
#[test]
fn new_code_starts_from_its_own_static_fields_and_the_same_code_goes_on() {
    let (mut world, _, _) = world();
    let mut host = CsharpHost::new();
    host.load("counter.cs", STATICS).unwrap();
    host.settle(&mut world).unwrap();
    let seen = |world: &World| {
        let Some(Data::Table(fields)) = world.state("counter.cs") else { return "nothing".to_owned() };
        let field = |(key, value): &(DataKey, Data)| match (key, value) {
            (DataKey::Text(key), Data::Number(number)) => format!("{key}={number}"),
            (DataKey::Text(key), Data::Text(_) | Data::Numbers(_)) => key.to_string(),
            other => format!("{other:?}"),
        };
        fields.iter().map(field).collect::<Vec<_>>().join(" ")
    };
    for _ in 0..4 {
        host.step(&mut world, 0.25).unwrap();
    }
    assert_eq!(seen(&world), "Count=4 Sum=10 static fields");

    let other = STATICS.replace("static int count;", "static int count = 100;\n    static int more;");
    host.reload("counter.cs", &other).unwrap();
    host.step(&mut world, 0.25).unwrap();
    assert_eq!(seen(&world), "Count=101 Sum=101 static fields");
    // And the same code loaded again goes on from what the world keeps.
    host.reload("counter.cs", &other).unwrap();
    host.step(&mut world, 0.25).unwrap();
    assert_eq!(seen(&world), "Count=102 Sum=203 static fields");
}

/// Another script's code let go (which collects, and may move what the runtime keeps of a
/// script) leaves a script's static fields whole: they are read and written where they are.
#[test]
fn a_script_let_go_beside_another_leaves_the_other_s_static_fields_whole() {
    let (mut world, _, _) = world();
    let mut host = CsharpHost::new();
    host.load("counter.cs", STATICS).unwrap();
    host.load("mover.cs", RIGHT).unwrap();
    host.settle(&mut world).unwrap();
    let count = |world: &World| match world.state("counter.cs") {
        Some(Data::Table(fields)) => fields.iter().find_map(|(key, value)| match (key, value) {
            (DataKey::Text(key), Data::Number(number)) if key == "Count" => Some(*number),
            _ => None,
        }),
        _ => None,
    };
    // What the world keeps of the static fields: the count is the fourth number of the run,
    // kept as numbers handed out as their bits (`Calls.Hand`), as Fusion keeps them; its
    // text is made only when read.
    let held = |world: &World| match world.state("counter.cs") {
        Some(Data::Table(fields)) => fields.iter().find_map(|(key, value)| match (key, value) {
            (DataKey::Text(key), Data::Numbers(_)) if key == "static fields" => {
                value.text()?.split(' ').nth(3).map(str::to_owned)
            }
            _ => None,
        }),
        _ => None,
    };
    for round in 1..=20 {
        host.step(&mut world, 0.01).unwrap();
        assert_eq!(count(&world), Some(f64::from(round)), "round {round}");
        assert_eq!(held(&world), Some(round.to_string()), "what the world keeps, round {round}");
        let other = RIGHT.replace("60f", &format!("{round}f"));
        host.reload("mover.cs", &other).unwrap();
    }
    // And put back after all that: written where the fields are.
    let then = world.clone();
    host.step(&mut world, 0.01).unwrap();
    host.reload("mover.cs", RIGHT).unwrap();
    world = then;
    host.step(&mut world, 0.01).unwrap();
    assert_eq!((count(&world), held(&world)), (Some(21.0), Some("21".to_owned())));
}
