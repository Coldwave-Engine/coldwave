//! Tests of a game's own names (`own.rs`): what has the mark and what has not.
use super::*;

/// Each text is a game's, with a `'` after every name that has the mark beside [`OURS`].
#[test]
fn a_name_that_a_game_declares_and_ours_has_is_marked_wherever_the_text_means_it() {
    const OURS: &str = "struct Lamps { at: f32 }\n@builtin(position) flat off mix private f x\nvar<private> thing: f32;\nfn light() { fragment(); }";
    for stands in [
        "struct Lamps' { small: f32 }\nfn fragment(l: Lamps') -> f32 { let one = Lamps'(l.small); return one.small; }",
        // A field of its struct is not the constant of that name, nor is one read.
        "const at' = 2.0;\nstruct Own { at: f32, @size(at') more: array<f32, at'>, }\nfn own(o: Own) -> f32 { return o.at * at' + o . at; }",
        // The language's own lists.
        "diagnostic(off, derivative_uniformity);\nenable f;\nconst off' = 1; const f' = 1.5;\nvar<private> private': f32;\nfn own(@builtin(position) position: vec4<f32>, @interpolate(flat) @location(off') flat: f32) -> f32 { return 1.0f * f' + private'; }",
        "const position' = 1;\nconst flat' = 2;\nfn own(@builtin(position) at: vec4<f32>, @interpolate(flat, center) b: f32) -> f32 { return at[position'] + vec4<f32>(b)[flat']; }",
        // The language's functions are ours to call, and a game's by its own of the name.
        "fn mix'(a: f32) -> f32 { return a; }\nfn own() -> f32 { return mix' (mix'(1.0)); }",
        "alias mix' = vec3<f32>;\noverride off': f32 = 1.0;\nfn own(a: array<mix', 2>, b: i32) -> mix' { switch b { case 1: { return a[0]; } default: { return mix'(off'); } } }",
        // One local of the name is as much its own as before.
        "const mix' = 1.0;\nfn own(flat: f32) -> f32 { let off = mix'; var mix' = off; mix' += flat; return mix'; }",
        "/* Lamps /* Lamps */ */ // Lamps\nstruct\n// Lamps\nLamps' { a: f32 }\n\n\n// Lamps",
        // The function of its own that ours calls, and a helper by the name of one that stands
        // for what the game leaves out.
        "fn light'() -> f32 { return 1.0; }\nfn fragment() -> f32 { return light'(); }",
        // Read by name, not declared; declared, and no name of ours; no more than like one.
        "fn own() -> f32 { let mix = thing; const Lamps = 1.0; { var off = 2.0; } return mix; }",
        "const LAMPS = 1.0;\nfn lamps() {}\nfn Lamps_() {}\nstruct NoLamps { mix: f32 }\nvar<private> größe: f32;",
        "",
    ] {
        let written = stands.replace('\'', "");
        let met = met(&[&written], &["fragment"], OURS);
        assert_eq!(marked(&written, &met), stands.replace('\'', MARK));
        assert_eq!(met.is_empty(), !stands.contains('\''));
    }
}

/// A material's files read what one of them declares: each has it by the same name.
#[test]
fn the_files_of_one_module_share_the_names_they_declare() {
    let files = [
        "var<private> through: f32;\nfn fragment() { through = 1.0; }",
        "fn light() -> f32 { return through; }",
    ];
    let met = met(&files, &["fragment", "light"], "through light fragment");
    assert_eq!(met, ["through"]);
    assert_eq!(marked(files[1], &met), "fn light() -> f32 { return through_ofgame; }");
}

/// The page's side takes the same mark out of what a browser says.
#[test]
fn a_browser_s_message_loses_the_mark_too() {
    let page = include_str!("browser_module.h");
    let taken =
        format!("strstr(now, \"{MARK}\"));) memmove(mark, mark + {0}, strlen(mark + {0}) + 1);", MARK.len());
    assert!(page.contains(&taken), "{taken}");
}

#[cfg(all(feature = "wgpu", feature = "3d", feature = "mirror", feature = "baked"))]
#[path = "own_tests/every.rs"]
pub(crate) mod every;
