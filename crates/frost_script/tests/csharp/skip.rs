//! A step that changed nothing kept but the library's counters is handed over without a
//! walk under .NET (`Fusion.Kept.cs`, `Keep`): no frame ran, no list or number of the
//! library's changed, and the script's own fields walk as they did. Debug builds run the
//! checking mode, which walks every such step all the same and stops it on any difference;
//! these tests hold each path that changes what is kept otherwise, by the counters of what
//! each step was (`csharp/statics.rs`, `HANDED`).

use super::*;

const SLEEPY: &str = r#"
using System.Collections;
using System.Collections.Generic;
using Coldwave;

[State] public struct Seen { public int Steps; public int Done; }

[FusionCompile]
public static class Sleepy
{
    public static int done;
    public static readonly List<int> marks = new List<int>();

    public static IEnumerator Sleep(int i)
    {
        yield return Wait.Steps(25 + i);
        done += i;
        yield return Wait.Steps(1000);
    }
}

// Not marked: its static field is kept by no route, and holds the marked class's list.
public static class Go
{
    static List<int>? held;

    public static void Step(float dt, TransformColumns transform, ref Seen seen)
    {
        seen.Steps++;
        if (seen.Steps == 1) for (int i = 0; i < 20; i++) Coroutine.Start(Sleepy.Sleep(i));
        held ??= Sleepy.marks;
        if (seen.Steps % 10 == 0) held.Add(seen.Steps);
        if (transform.X[0] == 3f) transform.X[transform.X.Length + 5] = 0f;
        seen.Done = Sleepy.done;
    }
}
"#;

/// How many hand-overs of each kind since the last time asked, on this thread: not walked,
/// then walked as the first, for the library, for the script's fields, for a frame, for no
/// version of a list.
fn handed() -> [u64; 6] {
    let frame = frost_profile::take();
    let names = [
        "csharp.kept.quiet",
        "csharp.kept.walked.first",
        "csharp.kept.walked.library",
        "csharp.kept.walked.script",
        "csharp.kept.walked.frame",
        "csharp.kept.walked.unversioned",
    ];
    names.map(|name| {
        frame.counters.iter().filter(|counter| counter.name == name).map(|counter| counter.value).sum()
    })
}

fn steps(host: &mut CsharpHost, world: &mut World, count: usize) {
    for _ in 0..count {
        host.step(world, 1.0 / 60.0).unwrap();
    }
}

/// Sleeping coroutines: quiet steps. Woken ones, the list written through a static no route
/// keeps, a world put back, a step that throws and new code: walked, and the same as the walk.
#[test]
fn a_step_that_changed_nothing_but_the_counters_is_not_walked_and_every_other_is() {
    let (mut world, transform, thing) = world();
    let mut host = CsharpHost::new();
    host.load("sleepy.cs", SLEEPY).unwrap();
    host.settle(&mut world).unwrap();
    handed();
    steps(&mut host, &mut world, 24);
    let [quiet, first, library, script, frame, unversioned] = handed();
    assert_eq!(
        (first, library, frame, unversioned),
        (1, 0, 0, 0),
        "the first step, which started them, is walked as the first"
    );
    assert_eq!(script, 2, "steps 10 and 20 wrote the kept list through the static no route keeps");
    assert_eq!(quiet, 21, "every other step");

    // The coroutines wake one a step, twenty of them: walked for the library each time.
    steps(&mut host, &mut world, 25);
    let [quiet, first, library, script, frame, _] = handed();
    assert_eq!((first, library, frame), (0, 20, 0));
    assert_eq!(quiet + script, 5);
    let then = world.clone();
    steps(&mut host, &mut world, 10);
    assert_eq!(handed()[0], 9, "asleep again, but step 50's write");

    // Put back: the first step after is walked, then quiet again.
    world = then;
    steps(&mut host, &mut world, 5);
    let [quiet, first, ..] = handed();
    assert_eq!((quiet, first), (4, 1));

    // A step that throws: the next is walked as the first.
    world.set(thing, transform, "x", Value::F32(3.0)).unwrap();
    assert!(host.step(&mut world, 1.0 / 60.0).is_err());
    world.set(thing, transform, "x", Value::F32(0.0)).unwrap();
    steps(&mut host, &mut world, 3);
    let [quiet, first, ..] = handed();
    assert_eq!((quiet, first), (2, 1));
}

/// New code while the coroutines sleep: the kept fields added, taken away, of another type,
/// and a coroutine's body changed. Each new code's first step is walked whole, and every step
/// after is held to the walk (the checking mode), so what the walk keeps of the old code's
/// types (shapes, getters, the last run) goes with it.
#[test]
fn new_code_is_walked_whole_first_whatever_its_fields_became() {
    let (mut world, _, _) = world();
    let mut host = CsharpHost::new();
    host.load("sleepy.cs", SLEEPY).unwrap();
    host.settle(&mut world).unwrap();
    steps(&mut host, &mut world, 30);
    let changes = [
        ("public static int done;", "public static int done;\n    static int more = 7;"),
        ("public static int done;", "public static double done;"),
        ("    public static readonly List<int> marks = new List<int>();\n", ""),
        ("done += i;", "done += 2 * i;"),
    ];
    for (was, now) in changes {
        let mut code =
            SLEEPY.replace(was, now).replace("seen.Done = Sleepy.done;", "seen.Done = (int)Sleepy.done;");
        if now.is_empty() {
            code = code.replace("held ??= Sleepy.marks;", "held ??= new List<int>();");
        }
        host.reload("sleepy.cs", &code).unwrap();
        handed();
        steps(&mut host, &mut world, 12);
        let [quiet, first, ..] = handed();
        assert_eq!(first, 1, "{now}: the first step of new code is walked whole");
        assert!(quiet >= 8, "{now}: then quiet again ({quiet} of 12)");
        host.reload("sleepy.cs", SLEEPY).unwrap();
        steps(&mut host, &mut world, 2);
    }
}

/// A coroutine that holds an object across a wait: whatever else can reach the object can
/// change it with no frame run, so every step is walked.
#[test]
fn a_frame_that_holds_an_object_is_walked_every_step() {
    let holding = SLEEPY.replace(
        "for (int i = 0; i < 20; i++) Coroutine.Start(Sleepy.Sleep(i));",
        "Coroutine.Start(Sleepy.Holds(Sleepy.marks));",
    )
    .replace("    public static IEnumerator Sleep(int i)", "    public static IEnumerator Holds(List<int> held)\n    {\n        yield return Wait.Steps(1000);\n        held.Add(1);\n    }\n\n    public static IEnumerator Sleep(int i)");
    let (mut world, _, _) = world();
    let mut host = CsharpHost::new();
    host.load("holding.cs", &holding).unwrap();
    host.settle(&mut world).unwrap();
    handed();
    steps(&mut host, &mut world, 30);
    let [quiet, _, _, _, frame, _] = handed();
    assert_eq!(quiet, 0);
    assert!(frame >= 25, "{frame}");
}
