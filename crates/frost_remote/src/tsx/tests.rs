//! The guide's own screens compile, as written there (docs/guide/guides/ui2.md).

use super::*;

/// The game the guide's examples are written for.
pub(crate) fn game() -> Game {
    let n = |name: &str| (name.to_owned(), Ty::Number);
    Game {
        components: vec![
            ("Health".into(), vec![n("value"), n("max")]),
            ("Wallet".into(), vec![n("coins")]),
            ("Settings".into(), vec![n("music"), ("shake".into(), Ty::Truth)]),
            ("Game".into(), vec![("paused".into(), Ty::Truth)]),
        ],
        actions: ["pause", "bag", "ui_x", "ui_y", "ui_accept", "ui_back", "ui_prev", "ui_next"]
            .map(String::from)
            .to_vec(),
        tuning: Vec::new(),
        fonts: vec!["title".into(), "body".into()],
        fit: 180,
    }
}

/// The `tsx` and `css` blocks of the guide, each with the file its first line names.
pub(crate) fn blocks(page: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut lines = page.lines();
    while let Some(line) = lines.next() {
        if line != "```tsx" && line != "```css" {
            continue;
        }
        let body: Vec<&str> = lines.by_ref().take_while(|l| *l != "```").collect();
        let first = body.first().copied().unwrap_or("");
        let file = first.trim_start_matches("//").trim_start_matches("/*").trim();
        let file = file.split([':', ' ']).next().unwrap_or("").to_owned();
        if file.starts_with("ui/") {
            found.push((file, body.join("\n")));
        }
    }
    found
}

#[test]
fn every_screen_of_the_guide_compiles() {
    let page = include_str!("../../../../docs/guide/guides/ui2.md");
    let files = blocks(page);
    let theme =
        files.iter().rev().find(|(f, _)| f == "ui/theme.css").map(|(_, t)| t.clone()).expect("a theme");
    let read =
        |path: &str| if path == "ui/theme.css" { Ok(theme.clone()) } else { Err("not there".to_owned()) };
    let mut compiled = 0;
    for (file, text) in &files {
        if !file.ends_with(".tsx") {
            continue;
        }
        let screen = Screen { file: file.clone(), text: text.clone() };
        match compile(std::slice::from_ref(&screen), &read, &game()) {
            Ok(_) => compiled += 1,
            Err(faults) => {
                let said: Vec<String> = faults
                    .iter()
                    .map(|(f, fault)| {
                        let (line, column) = place(text, fault.at);
                        format!("{f}:{line}:{column}: {} {}", fault.code, fault.said)
                    })
                    .collect();
                panic!("{}", said.join("\n"));
            }
        }
    }
    assert!(compiled >= 5, "{compiled}");
}

/// The game the corpus of first-try screens was written for.
pub(crate) fn road() -> Game {
    let n = |name: &str| (name.to_owned(), Ty::Number);
    Game {
        components: vec![
            ("Health".into(), vec![n("value"), n("max")]),
            ("Wallet".into(), vec![n("coins")]),
            ("Stamina".into(), vec![n("value")]),
            ("Quest".into(), vec![("text".into(), Ty::Text)]),
            ("Settings".into(), vec![n("music"), n("sound"), ("shake".into(), Ty::Truth)]),
        ],
        actions: ["accept", "back", "pause", "ui_x", "ui_y", "ui_accept", "ui_back", "ui_prev", "ui_next"]
            .map(String::from)
            .to_vec(),
        tuning: Vec::new(),
        fonts: Vec::new(),
        fit: 540,
    }
}

/// Screens written on a first try from the guide (fixtures/ui2/corpus): each compiles, or
/// says every error with its code, at a line of its file and with a sentence. None is
/// skipped, none panics. Prints the tally, which `--nocapture` shows.
#[test]
fn the_corpus_compiles_or_says_why() {
    let corpus = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ui2/corpus");
    let mut tally = (0, 0, 0);
    let mut sets: Vec<_> =
        std::fs::read_dir(&corpus).expect("the corpus").flatten().map(|e| e.path()).collect();
    sets.sort();
    for set in sets {
        let theme = std::fs::read_to_string(set.join("ui/theme.css")).unwrap_or_default();
        let read =
            |path: &str| if path == "ui/theme.css" { Ok(theme.clone()) } else { Err("not there".to_owned()) };
        for name in ["menu", "hud", "shop"] {
            let text = std::fs::read_to_string(set.join(format!("ui/{name}.tsx"))).expect("a screen");
            let screen = Screen { file: format!("ui/{name}.tsx"), text: text.clone() };
            match compile(std::slice::from_ref(&screen), &read, &road()) {
                Ok(_) => tally.0 += 1,
                Err(faults) => {
                    tally.1 += 1;
                    for (file, fault) in &faults {
                        tally.2 += 1;
                        assert!(fault.code.starts_with("E049"), "{file}: {fault:?}");
                        assert!(!fault.said.is_empty());
                        let source = if file.ends_with(".css") { &theme } else { &text };
                        let (line, _) = place(source, fault.at);
                        assert!(line <= source.lines().count().max(1), "{file}: {fault:?}");
                        println!(
                            "{}/{file}:{line}: {} {}",
                            frost_platform::slashed(&set),
                            fault.code,
                            fault.said
                        );
                    }
                }
            }
        }
    }
    println!("corpus: {} compile, {} refused with {} errors", tally.0, tally.1, tally.2);
}

/// What a web author writes by reflex is taken: words to one side of a button, a
/// paragraph's lines to one side, an inset of any size on one axis.
#[test]
fn a_reflex_of_the_web_is_taken() {
    let text = r#"// ui/reflex.tsx
export default function Reflex() {
  return (
    <div className="absolute inset-0">
      <button className="absolute inset-x-6 top-4 h-[18] px-2 text-left bg-black">Go</button>
      <p className="absolute left-4 bottom-4 w-[80] text-left">Two lines of words that wrap in the box.</p>
      <span className="absolute right-4 top-4">{[1, 2, 3].reduce((sum, n) => sum + n, 0)}</span>
    </div>
  );
}"#;
    let screen = Screen { file: "ui/reflex.tsx".into(), text: text.into() };
    let made = one(&screen, &|_| Err("not there".to_owned()), &game(), "").expect("it compiles");
    let (_, block) = made.expect("a screen made");
    assert!(format!("{block:?}").contains("Lib(Reduce"), "a list summed by `reduce`");
    assert!(lowered::piece(&block).is_ok(), "its form");
    let compiled = compile(&[screen], &|_| Err("not there".to_owned()), &game()).expect("it compiles");
    let toml = &compiled.parts[0].1;
    assert!(toml.contains("stretch_x = true") && toml.contains("dx = 6"), "{toml}");
    assert!(toml.contains("align = 0"), "the button's words stand at the left: {toml}");
    assert!(toml.contains("Wrap = { w = 80") && toml.contains("align = 0,"), "{toml}");
}

/// A string never meets arithmetic: Luau would make `"5" + 1` six where a browser makes
/// it `"51"`, so each side of `-`, `*`, `/`, `%` and a number's `+` must be a number.
#[test]
fn a_string_in_arithmetic_is_refused() {
    for (body, said) in [
        (r#"const [n] = useState("5"); return <span>{`${n - 1}`}</span>;"#, "Number(text)"),
        (r#"const [n] = useState("5"); return <span>{`${n * 2}`}</span>;"#, "Number(text)"),
        (r#"const [n] = useState("5"); return <span>{`${-n}`}</span>;"#, "Number(text)"),
        (r#"const [n] = useState("5"); return <span>{`${1 + n}`}</span>;"#, "template string"),
        (
            r#"const [n, setN] = useState(0); return <button onClick={() => setN("5")}>Go</button>;"#,
            "Number(text)",
        ),
        (r#"const [n] = useState("5"); return <span hidden={n < 3}>Go</span>;"#, "Number(text)"),
        (
            r#"const [n, setN] = useState(0); useEvent<string>("go", e => setN(e.value)); return <span>{n}</span>;"#,
            "Number(text)",
        ),
    ] {
        let text = format!("// ui/sums.tsx\nimport {{ useState }} from \"preact/hooks\";\nimport {{ useEvent }} from \"frost\";\nexport default function Sums() {{\n  {body}\n}}");
        let screen = Screen { file: "ui/sums.tsx".into(), text };
        let faults = compile(&[screen], &|_| Err("not there".to_owned()), &game()).expect_err("refused");
        assert!(faults.iter().any(|(_, f)| f.said.contains(said)), "{body}: {faults:?}");
    }
}

/// Text written there that `Number` cannot read, and a radix that is not written there,
/// are said when the screen compiles (at run time `Number` reads such text as 0).
#[test]
fn a_conversion_that_cannot_hold_is_refused() {
    for (body, said) in [
        (r#"return <span>{`${Number("abc")}`}</span>;"#, "is no number"),
        (r#"const [r] = useState(16); return <span>{`${parseInt("ff", r)}`}</span>;"#, "radix"),
    ] {
        let text = format!("// ui/conv.tsx\nimport {{ useState }} from \"preact/hooks\";\nexport default function Conv() {{\n  {body}\n}}");
        let screen = Screen { file: "ui/conv.tsx".into(), text };
        let faults = compile(&[screen], &|_| Err("not there".to_owned()), &game()).expect_err("refused");
        assert!(faults.iter().any(|(_, f)| f.said.contains(said)), "{body}: {faults:?}");
    }
}

/// What is kept from one compile to the next is kept by what it was made from: a screen's
/// text, its theme's text and the game changed one at a time, and back, each compile
/// makes the same bytes as a compile with nothing kept.
#[test]
fn a_compile_that_keeps_makes_what_a_cold_one_makes() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ui2");
    let text = std::fs::read_to_string(folder.join("game.toml")).expect("game.toml");
    let mut project = crate::project::parse(&text).expect("a project").expect("a project");
    let source = crate::source::Source::disk();
    let files = crate::screens::of(&project, &folder, &source);
    crate::screens::furnish(&mut project);
    let game = crate::screens::game_of(&project);
    let read_file = |file: &str| std::fs::read_to_string(folder.join(file)).expect("a file");
    let screens: Vec<String> = files.iter().map(|file| read_file(file)).collect();
    let theme = read_file("ui/theme.css");
    let mut wider = game.clone();
    wider.components.retain(|(name, _)| name != "Wallet");
    let hud = files.iter().position(|file| file.ends_with("hud.tsx")).expect("a hud");
    let mut changed = screens.clone();
    changed[hud] =
        changed[hud].replacen("right-2 top-2", "right-3 top-2", 1).replacen("`Coins ", "`Gold ", 1);
    let other_theme = theme.replace("#f2a53b", "#f2a53c");
    let steps: [(&[String], &str, &Game); 7] = [
        (&screens, &theme, &game),
        (&screens, &theme, &game),
        (&changed, &theme, &game),
        (&screens, &theme, &game),
        (&screens, &other_theme, &game),
        (&screens, &theme, &wider),
        (&screens, &theme, &game),
    ];
    let said = |made: Result<Compiled, Faults>| match made {
        Ok(made) => format!("{:?}\n{}", made.parts, made.form),
        Err(faults) => format!("{faults:?}"),
    };
    let mut seen = Vec::new();
    forget();
    for (texts, theme, game) in steps {
        let inputs: Vec<Screen> = files
            .iter()
            .zip(texts)
            .map(|(file, text)| Screen { file: file.clone(), text: text.clone() })
            .collect();
        let read =
            |path: &str| if path == "ui/theme.css" { Ok(theme.to_owned()) } else { Err("not there".into()) };
        let kept = said(compile(&inputs, &read, game));
        forget();
        let cold = said(compile(&inputs, &read, game));
        assert_eq!(kept, cold, "a kept compile differs from a cold one");
        seen.push(cold);
        // Kept again from the cold compile, as a load after it would be.
        let again = said(compile(&inputs, &read, game));
        assert_eq!(again, seen[seen.len() - 1]);
        forget();
        let _ = compile(&inputs, &read, game);
    }
    // Each change changed what was made, so the test would see one kept wrongly.
    assert_ne!(seen[0], seen[2]);
    assert_ne!(seen[0], seen[4]);
    assert_ne!(seen[0], seen[5]);
}

/// Each screen's logic is kept as its piece of the form, numbered alone and renumbered as
/// the pieces are put together: after any order of saves of any screens, the form is the
/// one a cold compile makes. The screens share strings, numbers and looks, and each has a
/// `Key`, which the form names `SCREEN/Key` in every file after the first and whose look
/// table (a `?:` between class lists) is one constant where two screens' are equal. The
/// form is assembled from what the last assembly placed (`form::Assembled`), so this
/// holds that too.
#[test]
fn saves_in_any_order_make_what_a_cold_compile_makes() {
    let screen = |name: &str, words: &str, look: &str, keys: usize| {
        let keys: String = (0..keys).map(|at| format!("<Key k=\"{words} {at}\" />")).collect();
        let title = format!("{}{}", name[..1].to_uppercase(), &name[1..]);
        format!(
            "function Key(props: {{ k: string }}) {{\n  return <span className={{props.k === \"go 0\" ? \"absolute top-{top} bg-black\" : \"absolute top-{top} {look}\"}}>{{props.k}}</span>;\n}}\nexport default function {title}() {{\n  return <div className=\"absolute inset-0 {look}\">{keys}</div>;\n}}\n",
            top = words.len() % 4
        )
    };
    let names = ["alpha", "beta", "gamma"];
    // Each step: every screen's words, look and number of keys.
    let steps: &[[(&str, &str, usize); 3]] = &[
        [("go", "bg-black", 1), ("go", "bg-black", 2), ("stop", "bg-white", 1)],
        [("go", "bg-black", 1), ("go", "bg-white", 2), ("stop", "bg-white", 1)],
        [("new", "bg-white", 3), ("go", "bg-white", 2), ("stop", "bg-white", 1)],
        [("new", "bg-white", 3), ("go", "bg-white", 2), ("go", "bg-black", 2)],
        [("go", "bg-black", 1), ("go", "bg-black", 2), ("go", "bg-black", 2)],
        [("stop", "bg-white", 2), ("new", "bg-black", 1), ("go", "bg-black", 2)],
        // Gamma's look table is beta's constant, then (beta's another) a constant of its own.
        [("go", "bg-black", 1), ("go", "bg-white", 2), ("go", "bg-white", 2)],
        [("go", "bg-black", 1), ("go", "bg-white opacity-50", 2), ("go", "bg-white", 2)],
        [("go", "bg-black", 1), ("go", "bg-black", 2), ("stop", "bg-white", 1)],
    ];
    let said = |made: Result<Compiled, Faults>| match made {
        Ok(made) => format!("{:?}\n{}", made.parts, made.form),
        Err(faults) => format!("{faults:?}"),
    };
    let read = |_: &str| Err("not there".to_owned());
    let inputs = |step: &[(&str, &str, usize); 3]| -> Vec<Screen> {
        names
            .iter()
            .zip(step)
            .map(|(name, (words, look, keys))| Screen {
                file: format!("ui/{name}.tsx"),
                text: screen(name, words, look, *keys),
            })
            .collect()
    };
    let cold: Vec<String> = steps
        .iter()
        .map(|step| {
            forget();
            said(compile(&inputs(step), &read, &game()))
        })
        .collect();
    assert!(cold.iter().all(|made| made.contains("beta/Key") && made.contains("gamma/Key")), "{}", cold[0]);
    // Saved one after another, each step from the last: one screen, two, or all three.
    forget();
    for (step, cold) in steps.iter().zip(&cold) {
        assert_eq!(&said(compile(&inputs(step), &read, &game())), cold, "saves differ from a cold compile");
    }
    // And in the other order.
    for (step, cold) in steps.iter().zip(&cold).rev() {
        assert_eq!(&said(compile(&inputs(step), &read, &game())), cold, "saves differ from a cold compile");
    }
    // Each step changed what was made, so the test would see a piece kept wrongly.
    assert!(cold.windows(2).all(|two| two[0] != two[1]));
    assert_eq!(cold[0], cold[cold.len() - 1]);
}

/// A helper that calls itself, at once or through others, is refused where it is written:
/// the engine keeps no limit on how deep calls go.
#[test]
fn a_helper_that_calls_itself_is_refused() {
    for (helpers, name, said) in [
        ("function count(n: number) {\n  return count(n);\n}\n", "count", "`count` calls itself:"),
        (
            "function ping(n: number) {\n  return pong(n);\n}\nfunction pong(n: number) {\n  return ping(n);\n}\n",
            "ping",
            "`ping` calls itself (through `pong`):",
        ),
    ] {
        let text = format!("// ui/loop.tsx\n{helpers}export default function Loop() {{\n  return <div>{{String({name}(1))}}</div>;\n}}\n");
        let screen = Screen { file: "ui/loop.tsx".into(), text: text.clone() };
        let faults = compile(&[screen], &|_| Err("not there".to_owned()), &game()).expect_err("refused");
        let (_, fault) = &faults[0];
        assert_eq!(fault.code, "E0493");
        assert!(fault.said.starts_with(said), "{fault:?}");
        assert_eq!(place(&text, fault.at).0, 2, "at the helper: {fault:?}");
    }
}

/// A made file another program put in its place (a rename over it) with the same size
/// and the same time is seen and made again: the compiler keeps when each file it made
/// was made, not only its size and time.
#[test]
fn a_made_file_put_back_by_another_program_is_made_again() {
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ui2");
    let folder = std::env::temp_dir().join(format!("tsx-made-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    for dir in ["", "ui", "fonts"] {
        std::fs::create_dir_all(folder.join(dir)).unwrap();
        for entry in std::fs::read_dir(from.join(dir)).unwrap().flatten() {
            if entry.path().is_file() {
                std::fs::copy(entry.path(), folder.join(dir).join(entry.file_name())).unwrap();
            }
        }
    }
    let text = std::fs::read_to_string(folder.join("game.toml")).expect("game.toml");
    let mut project = crate::project::parse(&text).expect("a project").expect("a project");
    let source = crate::source::Source::disk();
    let screens = crate::screens::of(&project, &folder, &source);
    crate::screens::furnish(&mut project);
    forget();
    let (_, faults) = crate::screens::compile(&project, &folder, &source, &screens);
    assert!(faults.is_empty(), "{faults:?}");
    let made = folder.join(".frost/ui/menu.toml");
    let was = std::fs::read(&made).unwrap();
    let time = std::fs::metadata(&made).unwrap().modified().unwrap();
    // Another file of the same size and time, renamed over the made one.
    let other = folder.join(".frost/ui/other");
    std::fs::write(&other, vec![b'#'; was.len()]).unwrap();
    std::fs::File::options().write(true).open(&other).unwrap().set_modified(time).unwrap();
    std::fs::rename(&other, &made).unwrap();
    let (_, faults) = crate::screens::compile(&project, &folder, &source, &screens);
    assert!(faults.is_empty(), "{faults:?}");
    assert_eq!(std::fs::read(&made).unwrap(), was, "the made file is made again");
    let _ = std::fs::remove_dir_all(&folder);
}

/// The reader alone.
mod read {
    use super::super::read::module;
    use super::super::tree::*;

    fn line_col(text: &str, at: usize) -> (usize, usize) {
        super::super::place(text, at)
    }

    #[test]
    fn a_menu_reads() {
        let text = r#"
import { useState } from "preact/hooks";
import "./theme.css";
const BUTTON = "w-4";
type P = { a: number };
export default function Menu(props: { title: string }) {
  const [open, setOpen] = useState<boolean>(true);
  return <div className={BUTTON} hidden={!open}>
    <button onClick={() => { setOpen(false); }}>PLAY {props.title}</button>
    {open && <span>{`A ${1 + 2}`}</span>}
  </div>;
}
"#;
        let module = module(text).unwrap();
        assert_eq!(module.imports.len(), 2);
        assert_eq!(module.default, Some("Menu"));
        assert_eq!(module.constants.len(), 1);
        let Stmt::Return(_, Some(Expr { kind: Kind::Element(root), .. })) = &module.functions[0].body[1]
        else {
            panic!("{:?}", module.functions[0].body)
        };
        assert_eq!(root.tag, "div");
        assert_eq!(root.children.len(), 2);
        let Child::Element(button) = &root.children[0] else { panic!() };
        assert!(matches!(&button.children[0], Child::Text(_, t) if t == "PLAY "));
    }

    #[test]
    fn a_syntax_error_says_its_line_and_column() {
        let text = "export default function A() {\n  return <div>{1 +}</div>;\n}\n";
        let fault = module(text).unwrap_err();
        assert_eq!(fault.code, "E0492");
        assert_eq!(line_col(text, fault.at), (2, 19));
        let text = "function A() {\n  return <div><span></div>;\n}";
        let fault = module(text).unwrap_err();
        assert_eq!(line_col(text, fault.at), (2, 21), "{fault:?}");
        assert!(fault.said.contains("`</div>` closes `<span>`"), "{}", fault.said);
    }

    #[test]
    fn generics_and_less_than_are_told_apart() {
        let text = "function A() { const a = useState<number>(1); const b = a < 2; return <div/>; }";
        module(text).unwrap();
    }

    #[test]
    fn a_quoted_key_with_no_value_is_refused() {
        let text = "function A() {\n  const o = { \"a\" };\n  return <div/>;\n}";
        let fault = module(text).unwrap_err();
        assert_eq!(fault.code, "E0492");
        assert_eq!(line_col(text, fault.at), (2, 15), "{fault:?}");
        assert!(fault.said.starts_with("a key in quotes is followed by `:`"), "{}", fault.said);
        module("function A() { const o = { \"a\": 1, b }; return <div/>; }").unwrap();
    }
}
