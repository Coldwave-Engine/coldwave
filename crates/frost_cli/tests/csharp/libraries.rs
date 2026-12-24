//! A game's own C# libraries beside its script: a `Step` of a library is a method
//! like any other, a second `Step` in the script's own file is an error on its line, every
//! error of one compile is said at its own file and line and in the same order every run,
//! and an error raised inside a library while the game runs names the library.
use super::*;

/// A game in a folder of its own: one script, `go.cs`, and one library, `lib/kit.cs`.
fn game(name: &str, go: &str, kit: &str) -> std::path::PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("lib")).unwrap();
    let project = "scene = \"s.toml\"\nscripts = [\"go.cs\"]\nlibraries = [\"lib/kit.cs\"]\n";
    fs::write(folder.join("game.toml"), project).unwrap();
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
    fs::write(folder.join("go.cs"), go).unwrap();
    fs::write(folder.join("lib/kit.cs"), kit).unwrap();
    folder.join("game.toml")
}

/// What `frost check --json` found: each problem's code, file, line and message.
fn problems(game: &Path) -> Vec<(String, String, u64, String)> {
    let output = frost(&["check", "--json", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    let report: serde_json::Value = serde_json::from_str(said.trim()).expect(&said);
    let text = |value: &serde_json::Value| value.as_str().unwrap_or_default().to_owned();
    let each = report["problems"].as_array().unwrap().iter();
    each.map(|p| (text(&p["code"]), text(&p["file"]), p["line"].as_u64().unwrap_or(0), text(&p["message"])))
        .collect()
}

const GO: &str = "using Coldwave;\n\n[State]\npublic struct Count\n{\n    public int N;\n}\n\npublic static class Goer\n{\n    public static void Step(float dt, ref Count count)\n    {\n        count.N += (int)Kit.Step(1.0);\n    }\n}\n";

#[test]
fn a_step_in_a_library_is_a_method_and_a_second_in_the_script_is_an_error_on_its_line() {
    // Every name the engine calls a script by, in a library: none of them is the script's.
    let kit = "public static class Kit\n{\n    public static double Step(double x) { return x + 1; }\n}\n\npublic static class Other\n{\n    public static void Step(float dt) { throw new System.Exception(\"the library's Step was called\"); }\n    public static void OnScene(string scene) { throw new System.Exception(\"the library's OnScene was called\"); }\n    public static void OnRestore(int wrong) { }\n}\n";
    let game = game("frost_test_library_step", GO, kit);
    let output = frost(&["run", "--headless", "--steps", "3", "--state", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    assert!(output.status.success(), "{said}{}", text(&output.stderr));
    // The script's own step ran, three times, with the library's method under it.
    assert!(said.contains("state: {\"go.cs\":{\"N\":6}}"), "{said}");
    assert_eq!(problems(&game), []);

    // A second `Step` in the script's own file is refused where it is, and says where the first is.
    let second = "\npublic static class Late\n{\n    public static void Step(float dt)\n    {\n    }\n}\n";
    fs::write(game.with_file_name("go.cs"), format!("{GO}{second}")).unwrap();
    let found = problems(&game);
    assert_eq!(found.len(), 1, "{found:?}");
    let (code, file, line, message) = &found[0];
    assert_eq!((code.as_str(), file.as_str(), *line), ("E0309", "go.cs", 19), "{message}");
    assert!(
        message.contains("CW001: a script has one `Step`, which the engine calls each step, and this file has another at line 11 (`Goer.Step`)"),
        "{message}"
    );
}

#[test]
fn every_error_of_a_compile_is_said_at_its_own_file_and_line_the_same_every_run() {
    // One in the script and three in the library: the compiler writes them in whichever
    // order its threads end.
    let go = GO.replace("Kit.Step(1.0)", "Kit.Step(1.0) + Frame.Now");
    let kit = "public static class Kit\n{\n    public static double Step(double x) { return x + 1; }\n    public static double Wrong(double x) { return Missing.One(x); }\n    public static double Worse(double x) { Tally t = null; return 0; }\n    public static int Third(double x) { return \"three\"; }\n}\n";
    let game = game("frost_test_library_errors", &go, kit);
    let found = problems(&game);
    let places: Vec<(&str, &str, u64)> =
        found.iter().map(|(code, file, line, _)| (code.as_str(), file.as_str(), *line)).collect();
    assert_eq!(
        places,
        [
            ("E0309", "go.cs", 13),
            ("E0309", "lib/kit.cs", 4),
            ("E0309", "lib/kit.cs", 5),
            ("E0309", "lib/kit.cs", 6)
        ],
        "{found:?}"
    );
    for (at, code) in ["CS0117", "CS0103", "CS0246", "CS0029"].iter().enumerate() {
        assert!(found[at].3.contains(code), "{:?}", found[at]);
    }
    for _ in 0..3 {
        assert_eq!(problems(&game), found, "the same list every run");
    }
    // Where one error is all that can be said (a run that stops), the others follow it.
    let output = frost(&["run", "--headless", "--steps", "1", game.to_str().unwrap()]);
    // Another test's `go.cs` may be compiling in this cache, and `frost` says it waits first.
    let waits = |line: &&str| line.starts_with("frost: waiting for another `frost` that compiles `go.cs`");
    let errors: String = text(&output.stderr).split_inclusive('\n').skip_while(waits).collect();
    assert_eq!(output.status.code(), Some(2), "{errors}");
    assert!(
        errors.starts_with("frost run: E0309 go.cs line 13: the script did not compile: CS0117: "),
        "{errors}"
    );
    assert!(
        errors.contains(" The same compile found 3 more errors: lib/kit.cs line 4: CS0103: The name 'Missing' does not exist in the current context; lib/kit.cs line 5: CS0246: ")
            && errors.contains("; lib/kit.cs line 6: CS0029: Cannot implicitly convert type 'string' to 'int'.\n"),
        "{errors}"
    );
}

#[test]
fn an_error_raised_in_a_library_names_the_library_and_its_line() {
    // Further down its file than the script is long, and kept a function of its own (the
    // runtime may otherwise put so small a one into the script's step, where it has no line).
    let kit = format!(
        "using System.Runtime.CompilerServices;\n\npublic static class Kit\n{{\n{}    [MethodImpl(MethodImplOptions.NoInlining)]\n    public static double Step(double x)\n    {{\n        int[] few = new int[2];\n        return few[(int)x + 2];\n    }}\n}}\n",
        "    //\n".repeat(20)
    );
    let game = game("frost_test_library_thrown", GO, &kit);
    let output = frost(&["run", "--headless", "--steps", "2", game.to_str().unwrap()]);
    let errors = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{errors}");
    let line = errors
        .split("E0302 lib/kit.cs line ")
        .nth(1)
        .and_then(|rest| rest.split(':').next()?.parse::<u64>().ok());
    // The function is lines 26 to 30 of the library, which the script (15 lines) has not.
    assert!(line.is_some_and(|line| (26..=30).contains(&line)), "{errors}");
    assert!(errors.contains(": IndexOutOfRangeException: "), "{errors}");
    assert!(
        errors.contains(&format!("/lib/kit.cs:{}:", line.unwrap_or(0))),
        "the place of the step that failed: {errors}"
    );
    let found = problems(&game);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].0.as_str(), found[0].1.as_str()), ("E0302", "lib/kit.cs"), "{found:?}");
    assert_eq!(Some(found[0].2), line, "{found:?}");
}
