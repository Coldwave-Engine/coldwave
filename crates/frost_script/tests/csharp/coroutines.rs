//! Coroutines under .NET (`lib/Coroutine.cs`, `Fusion.Coroutines.cs`): where each has got
//! to is kept in the world, so a game put back mid-coroutine goes on as it went.

use super::*;

pub(crate) const COROUTINES: &str = r#"
using System.Collections;
using Coldwave;

[State] public struct Game { public int Started; public int Walker; }

public static class Go
{
    public static void Step(float dt, TransformColumns transform, ref Game game)
    {
        if (game.Started == 0)
        {
            game.Started = 1;
            Thing thing = transform.Thing(0);
            game.Walker = Coroutine.Start(Walk(thing, 3));
            Coroutine.Start(Count(thing));
        }
        if (game.Started == 1 && !Coroutine.Running(game.Walker)) game.Started = 2;
    }

    static IEnumerator Walk(Thing thing, int laps)
    {
        float x = 0;
        for (int lap = 0; lap < laps; lap++)
        {
            int pause = lap + 1;
            for (int i = 0; i < 4; i++)
            {
                x += 1.5f;
                World.Set(thing, "Transform", "x", x + i);
                yield return null;
            }
            yield return Wait.Steps(pause * 2);
            x -= pause;
        }
        // `k` is kept in the field `lap` had: a Release build hands it on.
        for (int k = 0; k < 3; k++)
        {
            yield return null;
            x += k;
        }
        {
            float y = x * 2;
            yield return Wait.Seconds(0.1f);
            World.Set(thing, "Transform", "y", y);
        }
    }

    static IEnumerator Count(Thing thing)
    {
        int n = 0;
        while (true)
        {
            n++;
            if (n % 5 == 0)
            {
                World.Set(thing, "Transform", "y", n);
                yield return Wait.Steps(3);
            }
            else yield return null;
            if (n > 12) yield break;
        }
    }
}
"#;

/// The checksum after each of `steps` steps, the world put back to step `back` after step
/// `at` when asked, compiled with the optimiser or without.
fn run(optimised: bool, steps: usize, put: Option<(usize, usize)>) -> Vec<u64> {
    let (mut world, _, _) = world();
    let mut host = CsharpHost::new();
    host.optimised(optimised);
    host.load("go.cs", COROUTINES).unwrap();
    host.settle(&mut world).unwrap();
    let mut sums = Vec::new();
    let mut kept = Vec::new();
    let mut step = 0;
    let mut put = put;
    while step < steps {
        kept.push(world.clone());
        host.step(&mut world, 1.0 / 60.0).unwrap();
        step += 1;
        sums.truncate(step - 1);
        sums.push(world.checksum());
        if let Some((at, back)) = put {
            if step == at {
                world = kept[back].clone();
                kept.truncate(back);
                step = back;
                put = None;
            }
        }
    }
    sums
}

#[test]
fn a_coroutine_is_kept_in_the_world_and_goes_on_where_it_was_put_back() {
    let straight = run(false, 60, None);
    // Put back mid-coroutine, from several moments, it goes on as it went.
    for (at, back) in [(9, 3), (20, 11), (40, 25), (55, 54)] {
        assert_eq!(run(false, 60, Some((at, back))), straight, "put back to step {back} after step {at}");
    }
    // .NET's Release build keeps other fields than its Debug build: the same world.
    assert_eq!(run(true, 60, None), straight);
    assert_eq!(run(true, 60, Some((40, 25))), straight);
}

/// Code saved again while its coroutines are kept, fifty times, the body changed each time:
/// the walk made shapes, and where .NET compiles as it runs getters, for the old code's
/// frames, which go with it, so every old code is let go (`W0311` says when one is not). In a
/// debug build every step is also held to the reflection walk, after each reload too.
#[test]
fn code_saved_fifty_times_while_its_coroutines_wait_is_let_go_each_time() {
    let (mut world, _, _) = world();
    let mut host = CsharpHost::new();
    host.load("go.cs", COROUTINES).unwrap();
    host.settle(&mut world).unwrap();
    for round in 0..50 {
        for _ in 0..3 {
            host.step(&mut world, 1.0 / 60.0).unwrap();
        }
        let again = COROUTINES.replace("x += 1.5f;", &format!("x += 1.5f + {round};"));
        host.reload("go.cs", &again).unwrap();
    }
    host.step(&mut world, 1.0 / 60.0).unwrap();
    let held: Vec<String> = host.warnings().into_iter().filter(|said| said.starts_with("W0311")).collect();
    assert!(held.is_empty(), "{held:?}");
}

#[test]
fn what_a_coroutine_does_is_seen_step_by_step() {
    let (mut world, transform, thing) = world();
    let mut host = CsharpHost::new();
    host.load("go.cs", COROUTINES).unwrap();
    host.settle(&mut world).unwrap();
    let mut xs = Vec::new();
    for _ in 0..30 {
        host.step(&mut world, 1.0 / 60.0).unwrap();
        xs.push(world.get(thing, transform, "x").unwrap());
    }
    let x = |v: f32| Value::F32(v);
    // Step 1 runs Walk at once (x 1.5 written when the step returns), then one a step.
    assert_eq!(&xs[..6], &[x(1.5), x(4.0), x(6.5), x(9.0), x(9.0), x(9.0)]);
    // A wait of 2 steps from step 5, then the next lap from x 6 - 1 = 5.
    assert_eq!(xs[6], x(6.5));
}

#[test]
fn what_the_world_cannot_keep_is_refused_with_what_to_write() {
    let (mut world, _, _) = world();
    let mut refused = |source: String| host_error(&mut world, &source);
    let said = refused(COROUTINES.replace("yield return Wait.Steps(3);", "yield return 3;"));
    assert!(said.contains("CW108: `yield return 3`"), "{said}");
    let said = refused(
        COROUTINES.replace("Coroutine.Start(Count(thing));", "var c = Count(thing); Coroutine.Start(c);"),
    );
    assert!(said.contains("CW108: `Count` is a coroutine, made here and not started"), "{said}");
    let said = refused(COROUTINES.replace(
        "for (int k = 0; k < 3; k++)\n        {\n            yield return null;",
        "foreach (int k in new[] { 0, 1, 2 })\n        {\n            yield return null;",
    ));
    assert!(said.contains("CW108: a `yield` inside a `foreach`"), "{said}");
    let said = refused(COROUTINES.replace("int pause = lap + 1;", "int pause = lap + 1; int n = 0;"));
    assert!(said.is_empty(), "a name in another coroutine is its own: {said}");
    let said = refused(COROUTINES.replace("float y = x * 2;", "float i = x * 2; float y = i;"));
    assert!(said.contains("CW108: a second local named `i`"), "{said}");
    let said = refused(COROUTINES.replace(
        "            yield return Wait.Seconds(0.1f);",
        "            using (var held = new System.IO.MemoryStream()) { yield return Wait.Seconds(0.1f); }",
    ));
    assert!(said.contains("CW108: a `yield` inside a `using`"), "{said}");
    let said = refused(format!("{COROUTINES}\npublic class Walker {{ public int At; public IEnumerator Go() {{ At++; yield return null; }} }}\n"));
    assert!(said.contains("a coroutine is a `static` method"), "{said}");
    let said = refused(COROUTINES.replace("int n = 0;", "int n = 0; System.Func<int> seen = () => n;"));
    assert!(said.contains("uses its `n`"), "{said}");
    let said2 = refused(
        COROUTINES
            .replace("int n = 0;", "int n = 0; Thing kept = thing;")
            .replace("if (n > 12) yield break;", "if (n > 12 && kept.Place > 1) yield break;"),
    );
    assert!(said2.is_empty(), "a thing kept across a wait: {said2}");
}

/// What loading a script says when it does not compile; nothing when it does.
fn host_error(world: &mut World, source: &str) -> String {
    let mut host = CsharpHost::new();
    match host.load("go.cs", source).and_then(|_| host.settle(world)) {
        Ok(_) => String::new(),
        Err(error) => error.to_string(),
    }
}
