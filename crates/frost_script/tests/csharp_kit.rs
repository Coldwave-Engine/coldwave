//! The kit for code brought from another engine (`dotnet/kit/`), a library a game takes in:
//! every member against a value worked out by hand or by .NET's own `System.Numerics`
//! (`csharp_kit/checks.cs`, which runs under the .NET the SDK has), and what a script keeps
//! of it. Built and run only with the `dotnet` feature, on a machine that has the .NET SDK:
//! `cargo test -p frost_script --features dotnet --test csharp_kit`.
#![cfg(feature = "dotnet")]

use std::collections::BTreeMap;

use frost_core::{Data, DataKey, World};
use frost_script::{CsharpHost, ScriptError};

/// The kit's files that are the same for a 2D and a 3D game.
const KIT: [(&str, &str); 5] = [
    ("kit/Mathf.cs", include_str!("../dotnet/kit/Mathf.cs")),
    ("kit/Vectors.cs", include_str!("../dotnet/kit/Vectors.cs")),
    ("kit/Quaternion.cs", include_str!("../dotnet/kit/Quaternion.cs")),
    ("kit/Color.cs", include_str!("../dotnet/kit/Color.cs")),
    ("kit/Play.cs", include_str!("../dotnet/kit/Play.cs")),
];
const CHECKS: &str = include_str!("csharp_kit/checks.cs");

/// A host with the kit and `source` as `name`, in an empty world: compiled, or why not.
fn settled(name: &str, source: &str) -> Result<(CsharpHost, World), ScriptError> {
    let mut world = World::new();
    let mut host = CsharpHost::new();
    for (library, text) in KIT {
        host.add_library(library, text);
    }
    host.load(name, source)?;
    host.settle(&mut world)?;
    Ok((host, world))
}

/// The numbers the world keeps under a script's name.
fn numbers(world: &World, script: &str) -> BTreeMap<String, f64> {
    let Some(Data::Table(fields)) = world.state(script) else { panic!("`{script}` keeps nothing") };
    // A struct of numbers is a table under its field's name: each of its numbers here as
    // `Field.inner`.
    let mut found = BTreeMap::new();
    for (key, value) in fields {
        match (key, value) {
            (DataKey::Text(key), Data::Number(number)) => drop(found.insert(key.clone(), *number)),
            (DataKey::Text(key), Data::Table(inside)) => {
                for (inner, value) in inside {
                    if let (DataKey::Text(inner), Data::Number(number)) = (inner, value) {
                        found.insert(format!("{key}.{inner}"), *number);
                    }
                }
            }
            _ => {}
        }
    }
    found
}

/// The world after `steps` steps of the checks.
fn checked(steps: usize) -> World {
    let (mut host, mut world) = settled("checks.cs", CHECKS).unwrap_or_else(|error| panic!("{error}"));
    for _ in 0..steps {
        host.step(&mut world, 1.0 / 60.0).unwrap_or_else(|error| panic!("{error}"));
    }
    world
}

#[test]
fn every_member_of_the_kit_is_the_value_worked_out_by_hand_or_by_system_numerics() {
    let kept = numbers(&checked(1), "checks.cs");
    assert_eq!(
        kept["Failed"], 0.0,
        "check {} was the first of {} to fail: got {:?}, wanted {:?}",
        kept["First"], kept["Failed"], kept["Got"], kept["Want"]
    );
    // Every check ran: a count that falls says a part of the file was not reached.
    assert!(kept["Checks"] >= 1900.0, "{} checks", kept["Checks"]);
}

#[test]
fn chance_is_the_worlds_seeded_source_and_one_run_draws_what_another_does() {
    let (one, other) = (numbers(&checked(1), "checks.cs"), numbers(&checked(1), "checks.cs"));
    assert_eq!(one["Drawn"].to_bits(), other["Drawn"].to_bits());
    assert!((0.0..=1.0).contains(&one["Drawn"]), "{}", one["Drawn"]);
}

#[test]
fn a_struct_of_numbers_in_what_a_script_keeps_is_kept_as_a_table_of_its_numbers() {
    let world = checked(4);
    // In the world it is a table under the field's name, as a Luau script's is, its keys
    // in the order a table has them.
    let Some(Data::Table(fields)) = world.state("checks.cs") else { panic!("nothing kept") };
    let place = fields.iter().find(|(key, _)| *key == DataKey::Text("Place".to_owned())).unwrap();
    let three = |name: &str, number: f64| (DataKey::Text(name.to_owned()), Data::Number(number));
    assert_eq!(place.1, Data::Table(vec![three("x", 104.0), three("y", 2.0), three("z", -1.0)]));
    let keys: Vec<&DataKey> = fields.iter().map(|(key, _)| key).collect();
    assert!(keys.windows(2).all(|pair| pair[0].order(pair[1]).is_lt()), "{keys:?}");
    let kept = numbers(&world, "checks.cs");
    // A vector, a colour, a clock and a sequence, each field of each by its own name.
    let place = ["Place.x", "Place.y", "Place.z"].map(|field| kept[field]);
    assert_eq!(place, [104.0, 2.0, -1.0], "{kept:?}");
    assert_eq!(["Tint.r", "Tint.g", "Tint.b", "Tint.a"].map(|field| kept[field]), [1.0; 4]);
    assert_eq!((kept["Clock.frameCount"], kept["Clock.deltaTime"]), (4.0, f64::from(1.0_f32 / 60.0)));
    // The sequence waited two steps, did its one thing in the third and ended.
    assert_eq!(["Intro.Stage", "Intro.Waited", "Intro.At"].map(|field| kept[field]), [0.0, 0.0, 2.0]);
    assert!(!kept.contains_key("Place") && !kept.contains_key("Intro"), "{kept:?}");
    // A step earlier it was still waiting: where it has got to is in the world.
    let before = numbers(&checked(2), "checks.cs");
    assert_eq!((before["Intro.Stage"], before["Intro.Waited"], before["Place.x"]), (1.0, 2.0, 2.0));
}

#[test]
fn a_struct_that_holds_more_than_numbers_is_not_kept_and_the_sentence_says_what_is() {
    let own = "using Coldwave;

public struct Named { public float X; public string Name; }

[State]
public struct Game
{
    public Named Hero;
}

public static class Main
{
    public static void Step(float dt, ref Game game) { }
}
";
    let error = settled("named.cs", own).err().expect("it is refused");
    assert_eq!((error.code(), error.line()), ("E0309", Some(8)), "{error}");
    let said = "CW001: `Hero` of `Game` is a `Named`, and a script keeps only `bool`, `int`, `uint`, `float`, `double` and `Thing` between steps, a `List<>` of `bool`, `int`, `uint`, `float` or `double`, and a struct whose every field is a public `bool`, `int`, `uint`, `float` or `double`";
    assert!(error.to_string().contains(said), "{error}");
    // A field that is not public is no better: the engine reads and writes each by name.
    let hidden = own.replace("public string Name;", "float y;");
    assert!(settled("hidden.cs", &hidden).err().expect("it is refused").to_string().contains(said));
}
