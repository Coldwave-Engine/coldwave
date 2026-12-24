//! The table (`strict/cases.tsv`), and the engine's own shaders, held to the rules.

/// Each case of the table: whether WGSL refuses it, and its module.
fn cases() -> impl Iterator<Item = (bool, String)> {
    include_str!("cases.tsv").lines().filter(|line| !line.starts_with('#')).map(|line| {
        let (says, expression) = line.split_once('\t').unwrap();
        let expression = expression.replace("\\n", "\n");
        let module = format!(
            "fn f(a: u32, b: u32, c: u32, x: f32, y: f32, p: bool, q: bool) {{\nlet it = {expression};\n}}\n"
        );
        (says == "refused", module)
    })
}

#[test]
fn operators_wgsl_gives_no_order_are_refused_and_naga_takes_them() {
    let mut counted = [0; 2];
    for (refused, module) in cases() {
        // naga alone would let each through: the day it does not, this check has had its time.
        let parsed = naga::front::wgsl::parse_str(&module)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&module)));
        let flags = naga::valid::ValidationFlags::all();
        naga::valid::Validator::new(flags, naga::valid::Capabilities::default()).validate(&parsed).unwrap();
        assert_eq!(super::refused(&module).is_some(), refused, "{module}");
        counted[usize::from(refused)] += 1;
    }
    assert_eq!(counted, [18, 22]);
}

#[test]
fn what_is_refused_says_how_it_was_read_and_where() {
    let said = |expression: &str| {
        let module = format!("fn f() {{\n    let it = {expression};\n}}");
        let (said, at) = super::refused(&module).unwrap();
        (
            said.split_once("read here as ").unwrap().1.to_owned(),
            module[at..].split(' ').next().unwrap().to_owned(),
        )
    };
    assert_eq!(said("a * b ^ c"), ("`(a * b) ^ c`)".to_owned(), "*".to_owned()));
    assert_eq!(said("a ^ b * c"), ("`a ^ (b * c)`)".to_owned(), "^".to_owned()));
    assert_eq!(said("p && q < r || s"), ("`(a && b) || c`)".to_owned(), "&&".to_owned()));
}

#[test]
fn the_engine_s_own_shaders_keep_the_rules() {
    let mut read = 0;
    let mut folders = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|kind| kind == "wgsl") {
                let refused = super::refused(&std::fs::read_to_string(&path).unwrap());
                assert_eq!(refused, None, "{path:?}");
                read += 1;
            }
        }
    }
    assert!(read > 40, "{read} shaders read");
}
