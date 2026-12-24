//! A step that joins two components' columns (`Row`, `Slot`): which thing has what of the
//! world's own lists, against the same join worked out by hand.

use super::*;

const JOIN: &str = r#"
using Coldwave;

[State]
public struct Herd
{
    public Thing Lead;
    public int Lit;
    public float Reach;
}

[FusionCompile]
public static class Join
{
    // Every mote moves its own transform, wherever that row is, and the one furthest
    // right is kept as the lead.
    public static void Step(float dt, ref Herd herd, TransformColumns transform, MoteColumns mote)
    {
        herd.Lit = 0;
        for (int i = 0; i < mote.Rows; i++)
        {
            int row = transform.Row(mote.Slot(i));
            if (row < 0) continue;
            transform.X[row] += mote.Vx[i] * dt;
            mote.Lit[i] = transform.X[row] > 1f;
            if (mote.Lit[i]) herd.Lit += 1;
            mote.Kind[i] += mote.SrcX[i];
            int lead = transform.Row(herd.Lead);
            if (lead < 0 || transform.X[row] > transform.X[lead]) herd.Lead = mote.Thing(i);
        }
        int at = transform.Row(herd.Lead);
        herd.Reach = at < 0 ? -1f : transform.X[at];
        if (herd.Lead.Is(Thing.None)) herd.Reach = -2f;
    }
}
"#;

/// The number a script has for a thing, in Luau and in what a C# script keeps.
fn number(thing: Option<Entity>) -> f64 {
    thing.map_or(-1.0, |thing| f64::from(thing.generation()) * 4_294_967_296.0 + f64::from(thing.index()))
}

/// What `JOIN` does in a step, asked of the world a thing at a time.
fn join_by_hand(
    world: &mut World,
    transform: ComponentId,
    mote: ComponentId,
    lead: &mut Option<Entity>,
    dt: f32,
) {
    let f32_of = |world: &World, thing, part, field| match world.get(thing, part, field) {
        Ok(Value::F32(value)) => value,
        other => panic!("{other:?}"),
    };
    let mut lit = 0.0;
    for thing in world.entities(mote).collect::<Vec<_>>() {
        if !world.has(thing, transform) {
            continue;
        }
        let x = f32_of(world, thing, transform, "x") + f32_of(world, thing, mote, "vx") * dt;
        world.set(thing, transform, "x", Value::F32(x)).unwrap();
        world.set(thing, mote, "lit", Value::Bool(x > 1.0)).unwrap();
        lit += f64::from(u8::from(x > 1.0));
        let (Ok(Value::I32(kind)), Ok(Value::I32(by))) =
            (world.get(thing, mote, "kind"), world.get(thing, mote, "src_x"))
        else {
            panic!("a mote has whole numbers")
        };
        world.set(thing, mote, "kind", Value::I32(kind + by)).unwrap();
        let ahead = lead.filter(|lead| world.has(*lead, transform));
        if ahead.is_none_or(|lead| x > f32_of(world, lead, transform, "x")) {
            *lead = Some(thing);
        }
    }
    let reach = match *lead {
        None => -2.0,
        Some(lead) if world.has(lead, transform) => f32_of(world, lead, transform, "x"),
        Some(_) => -1.0,
    };
    let field = |name: &str, value: f64| (DataKey::Text(name.into()), Data::Number(value));
    let kept = vec![field("Lead", number(*lead)), field("Lit", lit), field("Reach", f64::from(reach))];
    world.set_state("join.cs", Data::Table(kept.into()));
}

#[test]
fn a_step_asks_which_thing_has_what_of_the_worlds_own_lists() {
    let mut world = World::new();
    let transform = world
        .declare(Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0)))
        .unwrap();
    let mote = Schema::new("Mote").field("kind", Value::I32(0)).field("vx", Value::F32(0.0));
    let mote = world.declare(mote.field("lit", Value::Bool(false)).field("src_x", Value::I32(0))).unwrap();
    // Things in no order a row could follow: some with one part, some with the other,
    // the parts put on in either order.
    let make = |world: &mut World, at: u32| {
        let thing = world.spawn();
        let (first, second) = if at.is_multiple_of(2) { (mote, transform) } else { (transform, mote) };
        for part in [first, second] {
            let only_one = (at.is_multiple_of(5) && part == transform) || (at % 3 == 1 && part == mote);
            if !only_one {
                world.insert(thing, part).unwrap();
            }
        }
        if world.has(thing, transform) {
            world.set(thing, transform, "x", Value::F32(0.1 * at as f32)).unwrap();
        }
        if world.has(thing, mote) {
            world.set(thing, mote, "vx", Value::F32(0.5 * at as f32 - 2.0)).unwrap();
            world.set(thing, mote, "src_x", Value::I32(at as i32)).unwrap();
        }
        thing
    };
    let mut things: Vec<Entity> = (0..14).map(|at| make(&mut world, at)).collect();

    let mut host = CsharpHost::new();
    host.load("join.cs", JOIN).unwrap();
    host.settle(&mut world).unwrap();
    assert_eq!(kept(&world, "join.cs"), "Lead=-1 Lit=0 Reach=0", "no thing, before any step");
    // The world keeps a thing as a number, and the host says which kept numbers are one.
    assert_eq!(host.kinds("join.cs"), [("Lead", "thing")]);
    assert!(host.kinds("not-loaded.cs").is_empty());

    let (mut by_hand, mut lead) = (world.clone(), None);
    for step in 0..12u32 {
        // Between steps the world changes under both: a thing goes (the lead, once), a
        // slot is used again, a part is taken off.
        let gone = match step {
            3 => lead,
            5 => Some(things[6]),
            _ => None,
        };
        for world in [&mut world, &mut by_hand] {
            if let Some(gone) = gone {
                assert!(world.despawn(gone));
            }
            if step == 7 {
                assert!(world.remove(things[11], mote));
            }
        }
        if step == 4 || step == 6 {
            let (made, same) = (make(&mut world, 20 + step), make(&mut by_hand, 20 + step));
            assert_eq!(made, same);
            things.push(made);
        }
        host.step(&mut world, 0.125).unwrap();
        join_by_hand(&mut by_hand, transform, mote, &mut lead, 0.125);
        assert_eq!(kept(&world, "join.cs"), kept(&by_hand, "join.cs"), "step {step}");
        assert_eq!(world.checksum(), by_hand.checksum(), "step {step}");
    }
    // It did something worth comparing: a thing was kept, truths and whole numbers written.
    let lead = lead.expect("some mote has a transform");
    assert!(kept(&world, "join.cs").starts_with(&format!("Lead={} Lit=", number(Some(lead)))));
    assert!(world.column_bool(mote, "lit").unwrap().iter().any(|lit| lit));
    assert!(world.column_i32(mote, "kind").unwrap().iter().any(|kind| kind > 100));
    assert!(host.warnings().is_empty(), "{:?}", host.warnings());

    // A row no thing is at stops the step on the script's own line, not on a line of what
    // the engine wrote into the script.
    let beyond = JOIN.replace("transform.Row(mote.Slot(i));", "transform.Row(mote.Slot(i + 1000));");
    let mut stops = world.clone();
    host.reload("join.cs", &beyond).unwrap();
    let error = host.step(&mut stops, 0.125).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0302", Some(22)), "{error}");
    host.reload("join.cs", JOIN).unwrap();

    // A list is lent for the step and no longer: C# will not compile a script that keeps one.
    let keeps = JOIN.replace(
        "public static void Step",
        "static System.ReadOnlySpan<int> seen;\n    public static void Step",
    );
    let error = host.reload("join.cs", &keeps).unwrap_err();
    assert_eq!(error.code(), "E0309", "{error}");
    assert!(error.to_string().contains("CS8345"), "{error}");
    // What a `[FusionCompile]` class keeps starts at zeros, and a struct that starts otherwise is refused.
    let starts = JOIN.replace("public int Lit;", "public int Lit = 5;\n    public Herd() { }");
    let error = host.reload("join.cs", &starts).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0309", Some(8)), "{error}");
    assert!(
        error.to_string().contains("CW100: `Lit` of `Herd` is given a value where it is declared (`Lit = 5`), and what a `[FusionCompile]` class keeps starts at zeros"),
        "{error}"
    );
    // What a method is given is worked out in the order written, so naming it out of the
    // method's own order is refused for now.
    let named = JOIN.replace(
        "int row = transform.Row(mote.Slot(i));",
        "int row = TransformThings.Row(slot: mote.Slot(i), part: transform);",
    );
    let error = host.reload("join.cs", &named).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0309", Some(22)), "{error}");
    assert!(error.to_string().contains("CW100: naming what a method is given out of its order"), "{error}");
}
