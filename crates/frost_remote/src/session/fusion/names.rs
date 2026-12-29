//! A name of a script's is a name, whatever word it is: the text of Fusion's trees knows a form
//! by its first word (`frost_script`'s `fusion/read.rs`), and a parameter or a field begins a
//! list there too. Every word that reader knows is given here to a parameter, a local, a field, a
//! static field, a coroutine's and a struct's own, and the game plays as under .NET.
use super::{bytes_of, exported_natively, tool};
use crate::Session;
use std::{fmt::Write, path::Path};

/// Every word in the reader's own source that is a name in C# (with `@` where C# has it as a
/// word too), so that a new form comes in with its name case; and the names the engine itself
/// gives in a method's trees or once had there.
fn words() -> Vec<&'static str> {
    let reader = include_str!("../../../../frost_script/src/fusion/read.rs");
    let mut words: Vec<&str> = reader.split('"').skip(1).step_by(2).collect();
    words.extend(["state", "made", "called", "this", "given", "live", "locals", "yield"]);
    words.retain(|word| {
        word.starts_with(|c: char| c.is_ascii_lowercase())
            && word.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    });
    words.sort_unstable();
    words.dedup();
    words
}

/// Those of the reader's words C# has as its own: written with `@`, and left out of what the
/// world keeps (`[State]` and static fields), whose generated code writes a name as it is.
const SHARP: [&str; 22] = [
    "as",
    "bool",
    "break",
    "char",
    "class",
    "continue",
    "do",
    "for",
    "if",
    "new",
    "null",
    "out",
    "params",
    "ref",
    "return",
    "stackalloc",
    "static",
    "struct",
    "this",
    "throw",
    "try",
    "while",
];

/// The game of these words: each method gives a number of its own, summed into the world.
fn script(words: &[&str]) -> String {
    let list = |between: &str, one: &dyn Fn(usize, &str) -> String| -> String {
        words.iter().enumerate().map(|(at, word)| one(at, word)).collect::<Vec<_>>().join(between)
    };
    let mut said = String::from("using System;\nusing System.Collections;\nusing Coldwave;\n\n");
    let fields = list(" ", &|_, w| format!("public int @{w};"));
    let kept = |w: &str| if SHARP.contains(&w) { format!("{w}_") } else { w.to_owned() };
    let state = list(" ", &|_, w| format!("public int {};", kept(w)));
    writeln!(said, "[State] public struct Kept {{ public float Sum; {state} }}").unwrap();
    writeln!(said, "public struct Held {{ {fields} }}\npublic sealed class Thinged {{ {fields} }}").unwrap();
    // And a struct of that name, and an object's class.
    let types = list(" ", &|_, w| {
        format!("public struct @{w} {{ public int N; }} public sealed class Of{w} {{ public @{w} It; }}")
    });
    writeln!(said, "public static class Types {{ {types} }}\n[FusionCompile] public static class Go\n{{")
        .unwrap();
    writeln!(said, "    {}", list(" ", &|_, w| format!("static int {};", kept(w)))).unwrap();
    let mut calls = String::new();
    for (at, word) in words.iter().enumerate() {
        let held = kept(word);
        // The word first among the parameters, a local, a struct's and an object's field, a
        // static field, a lambda's own and one it holds.
        writeln!(
            said,
            "    static int Take{at}(int @{word}) => @{word} * 3 + {at};
    static int Local{at}(int n) {{ int @{word} = n + {at}; @{word} *= 5; return @{word}; }}
    static int Field{at}(int n) {{ var held = new Held {{ @{word} = n }}; var thing = new Thinged {{ @{word} = held.@{word} + 1 }}; thing.@{word}++; return thing.@{word}; }}
    static int Static{at}(int n) {{ Go.{held} += n; return Go.{held}; }}
    static int Type{at}(int n) {{ var one = new Types.Of{word} {{ It = new Types.@{word} {{ N = n * 7 }} }}; return one.It.N; }}
    static int Lambda{at}(int n) {{ int @{word} = n; Func<int, int> f = m => m * @{word}; Func<int, int> g = @{word} => @{word} + 1; return f(3) + g(n); }}"
        )
        .unwrap();
        writeln!(
            calls,
            "        kept.{held} += Take{at}(n) + Local{at}(n) + Field{at}(n) + Static{at}(n) + Type{at}(n) + Lambda{at}(n); kept.Sum += kept.{held} % 1000;"
        )
        .unwrap();
    }
    // A coroutine whose parameters, and one whose locals, are all of them.
    writeln!(
        said,
        "    static IEnumerator Walk(Thing thing, {})\n    {{\n        yield return null;\n        World.Set(thing, \"Transform\", \"x\", {});\n    }}",
        list(", ", &|_, w| format!("int @{w}")),
        list(" + ", &|at, w| format!("@{w} * {}", at + 1)),
    )
    .unwrap();
    writeln!(
        said,
        "    static IEnumerator Stand(Thing thing)\n    {{\n        {}\n        yield return null;\n        World.Set(thing, \"Transform\", \"y\", {});\n    }}",
        list(" ", &|at, w| format!("int @{w} = {at};")),
        list(" + ", &|at, w| format!("@{w} * {}", at + 2)),
    )
    .unwrap();
    writeln!(
        said,
        "    public static void Step(float dt, TransformColumns area, ref Kept kept)\n    {{\n        int n = (int)(kept.Sum % 17f) + 1;\n{calls}        for (int row = 0; row < area.Rows; row++) area.X[row] += kept.Sum;\n        if (n == 1) {{ Coroutine.Start(Walk(area.Thing(0), {})); Coroutine.Start(Stand(area.Thing(0))); }}\n    }}\n}}",
        list(", ", &|at, _| (at * 2 + 1).to_string()),
    )
    .unwrap();
    said
}

#[test]
fn a_name_that_is_a_word_of_fusion_s_trees_is_a_name_and_plays_as_under_dotnet() {
    use frost_script::fusion_machine::{Machine, Target};
    if !tool("dotnet") {
        return;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipping the names' parity: {why}"),
    };
    let words = words();
    for word in ["bits", "addr", "as", "area", "let", "set", "ref", "cols", "i32", "own", "entry"] {
        assert!(words.contains(&word), "`{word}` is not among {words:?}");
    }
    let folder = frost_platform::test_folder().join(format!("frost-fusion-words-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    for (name, text) in [
        ("game.toml", "scene = \"scene.toml\"\nscripts = [\"names.cs\"]\nseed = 7\n"),
        ("scene.toml", "[mote]\nTransform = { x = 1.0, y = 2.0 }\n"),
        ("names.cs", &script(&words)),
    ] {
        std::fs::write(folder.join(name), text).unwrap();
    }
    let mut dotnet = Session::load(Path::new(&game)).unwrap();
    let module = dotnet.fusion().unwrap();
    let exported = exported_natively(&game, &module, &machine);
    let mut native = Session::load(&exported).unwrap();
    for step in 1..=12 {
        dotnet.step_recorded().unwrap();
        native.step_recorded().unwrap();
        assert_eq!(bytes_of(dotnet.world()), bytes_of(native.world()), "every byte after step {step}");
    }
    let mote = dotnet.world().component("Transform").unwrap();
    assert_ne!(dotnet.world().column_f32(mote, "y").unwrap().at(0), 2.0, "the coroutines ran");
    std::fs::remove_dir_all(exported.parent().unwrap()).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
}
