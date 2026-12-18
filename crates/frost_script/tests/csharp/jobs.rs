//! Jobs under .NET (`lib/Job.cs`, `Fusion.Coroutines.cs`): an `async Job` method waits across
//! steps by the engine's own pass, and where each waits is kept in the world, so a game put
//! back mid-job goes on as it went, with .NET's Release and Debug builds alike.

use super::*;

pub(crate) const JOBS: &str = r#"
using Coldwave;

[State] public struct Game { public int Steps; }

public static class Go
{
    public static void Step(float dt, TransformColumns transform, ref Game game)
    {
        game.Steps++;
        Thing thing = transform.Thing(0);
        if (game.Steps == 1)
        {
            Job walk = Walk(thing, 3);
            Job count = Count(thing);
            Both(walk, count, thing);
            Guard(thing).For(transform.Thing(1));
        }
        if (game.Steps == 30) World.Despawn(transform.Thing(1));
    }

    static async Job Walk(Thing thing, int laps)
    {
        float x = 0;
        for (int lap = 0; lap < laps; lap++)
        {
            int pause = lap + 1;
            for (int i = 0; i < 4; i++)
            {
                x += 1.5f;
                World.Set(thing, "Transform", "x", x + i);
                await Wait.Steps(1);
            }
            await Wait.Steps(pause * 2);
            x -= pause;
        }
        // `k` is kept in the field `lap` had: a Release build hands it on.
        for (int k = 0; k < 3; k++)
        {
            await Wait.Steps(1);
            x += k;
        }
        {
            float y = x * 2;
            await Wait.Seconds(0.1f);
            World.Set(thing, "Transform", "y", y);
        }
    }

    static async Job Count(Thing thing)
    {
        int n = 0;
        while (true)
        {
            n++;
            if (n % 5 == 0)
            {
                World.Set(thing, "Transform", "y", n);
                await Wait.Steps(3);
            }
            else await Wait.Steps(1);
            if (n > 12) return;
        }
    }

    static async Job Both(Job a, Job b, Thing thing)
    {
        await Job.Any(a, b);
        World.Set(thing, "Transform", "y", a.Done ? 100 : 200);
        await Job.All(a, b);
        World.Set(thing, "Transform", "y", 300);
        Job quick = Quick(thing);
        // Ended already: goes on at once.
        await quick;
        World.Set(thing, "Transform", "x", quick.Done ? -1 : -2);
    }

    static async Job Quick(Thing thing)
    {
        World.Set(thing, "Transform", "x", 7);
        if (thing.Place < 0) await Wait.Steps(1);
    }

    static async Job Guard(Thing thing)
    {
        int ticks = 0;
        while (true)
        {
            ticks++;
            World.Set(thing, "Transform", "y", 1000 + ticks);
            await Wait.Steps(1);
        }
    }
}
"#;

/// A world of two things with a `Transform`.
fn two() -> (World, ComponentId, Entity) {
    let (mut world, transform, thing) = world();
    let other = world.spawn();
    world.insert(other, transform).unwrap();
    (world, transform, thing)
}

/// The checksum after each of `steps` steps, the world put back to step `back` after step
/// `at` when asked, compiled with the optimiser or without; and the first thing's x and y.
fn run(optimised: bool, steps: usize, put: Option<(usize, usize)>) -> (Vec<u64>, Vec<(Value, Value)>) {
    let (mut world, transform, thing) = two();
    let mut host = CsharpHost::new();
    host.optimised(optimised);
    host.load("go.cs", JOBS).unwrap();
    host.settle(&mut world).unwrap();
    let (mut sums, mut seen, mut kept) = (Vec::new(), Vec::new(), Vec::new());
    let mut step = 0;
    let mut put = put;
    while step < steps {
        kept.push(world.clone());
        host.step(&mut world, 1.0 / 60.0).unwrap();
        step += 1;
        sums.truncate(step - 1);
        seen.truncate(step - 1);
        sums.push(world.checksum());
        seen.push((world.get(thing, transform, "x").unwrap(), world.get(thing, transform, "y").unwrap()));
        if let Some((at, back)) = put {
            if step == at {
                world = kept[back].clone();
                kept.truncate(back);
                step = back;
                put = None;
            }
        }
    }
    (sums, seen)
}

#[test]
fn a_job_is_kept_in_the_world_and_goes_on_where_it_was_put_back() {
    let (straight, _) = run(false, 60, None);
    for (at, back) in [(9, 3), (20, 11), (35, 28), (55, 54)] {
        assert_eq!(run(false, 60, Some((at, back))).0, straight, "put back to step {back} after step {at}");
    }
    // .NET's Release build keeps other fields than its Debug build: the same world.
    assert_eq!(run(true, 60, None).0, straight);
    assert_eq!(run(true, 60, Some((35, 28))).0, straight);
}

#[test]
fn what_a_job_does_is_seen_step_by_step() {
    let (_, seen) = run(false, 60, None);
    let f = |v: f32| Value::F32(v);
    let xs: Vec<Value> = seen.iter().map(|(x, _)| x.clone()).collect();
    let ys: Vec<Value> = seen.iter().map(|(_, y)| y.clone()).collect();
    // Step 1 runs Walk at once to its first wait (x 1.5), then on in each step's pass.
    assert_eq!(&xs[..6], &[f(1.5), f(4.0), f(6.5), f(9.0), f(9.0), f(9.0)]);
    assert_eq!(xs[6], f(6.5));
    // The guard writes its y after the others each step, while its owner is there (step
    // 30 despawns it, so the pass of step 31 stops the guard).
    assert_eq!(ys[0], f(1001.0));
    assert_eq!(ys[29], f(1030.0));
    assert_eq!(ys[30], f(1030.0), "the guard is stopped once its owner is gone");
    // Count ends first (n 13 at step 17), so `Any` goes on with 200; Walk ends at step 32,
    // `All` then, and `Quick` has ended as it is awaited.
    let last = seen.last().unwrap();
    assert_eq!(last, &(f(-1.0), f(300.0)), "{seen:?}");
}

#[test]
fn what_the_world_cannot_keep_is_refused_with_what_to_write() {
    let (mut world, _, _) = two();
    let mut refused = |source: String| host_error(&mut world, &source);
    let said = refused(JOBS.replace("await Wait.Steps(3);", "await System.Threading.Tasks.Task.Delay(3);"));
    assert!(said.contains("CW108") && said.contains("never .NET's"), "{said}");
    let said = refused(JOBS.replace(
        "            await Wait.Seconds(0.1f);",
        "            try { await Wait.Seconds(0.1f); } finally { x = 0; }",
    ));
    assert!(said.contains("CW108: an `await` inside a `try`"), "{said}");
    let said = refused(format!(
        "{JOBS}\npublic static class Late {{ public static async void Go() {{ await Wait.Steps(1); }} }}\n"
    ));
    assert!(said.contains("CW111: `async void`"), "{said}");
    let said = refused(format!("{JOBS}\npublic static class Late {{ public static async System.Threading.Tasks.Task Go() {{ await System.Threading.Tasks.Task.Yield(); }} }}\n"));
    assert!(said.contains("CW111: `async` and `await`") && said.contains("write a job"), "{said}");
    let said = refused(JOBS.replace("Job.Any(a, b);", "Job.Any(a, b).ConfigureAwait(false);"));
    assert!(!said.is_empty(), "ConfigureAwait: {said}");
    let said = refused(format!("{JOBS}\npublic class Walker {{ public int At; public async Job Go() {{ At++; await Wait.Steps(1); }} }}\n"));
    assert!(said.contains("a job is a `static async Job` method"), "{said}");
    let said = refused(JOBS.replace("int n = 0;", "int n = 0; System.Func<int> seen = () => n;"));
    assert!(said.contains("a function inside the job `Count` uses its `n`"), "{said}");
}

/// What loading a script says when it does not compile; nothing when it does.
fn host_error(world: &mut World, source: &str) -> String {
    let mut host = CsharpHost::new();
    match host.load("go.cs", source).and_then(|_| host.settle(world)) {
        Ok(_) => String::new(),
        Err(error) => error.to_string(),
    }
}
