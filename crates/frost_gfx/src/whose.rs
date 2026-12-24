//! Whose the first lines of a module are, said on its last line for the browser's side
//! (`browser_module.h`): a browser answers with the line of a module it refuses beside the
//! page, after the program went on, and the maker is told their own file and line. A comment,
//! so the module is the same one; and none for a module that is all the engine's.

use crate::graph::MaterialSpec;
use crate::graph::{EffectSpec, PipelineKind};
use crate::stage::Stage;
#[cfg(not(feature = "wgpu"))]
use crate::{graph::Lit, raster::Mode};

/// The lit meshes' module of material `number` ([`crate::stage::meshes`]), and whose it is.
#[cfg(not(feature = "wgpu"))]
pub(crate) fn meshes(materials: &[MaterialSpec], number: u32, (hdr, lit): (bool, Lit), mode: Mode) -> String {
    crate::stage::meshes(materials, number, (hdr, lit), mode) + &of_material(materials, number)
}

/// [`crate::stage::one_function`]'s module, and whose it is.
#[cfg(not(feature = "wgpu"))]
pub(crate) fn one_function(
    kind: &PipelineKind,
    materials: &[MaterialSpec],
    effects: &[EffectSpec],
) -> Option<Result<String, String>> {
    let module = crate::stage::one_function(kind, materials, effects)?;
    Some(module.map(|wgsl| wgsl + &of_function(function(kind, materials, effects))))
}

/// The functions that stand in for a game's own which a browser refuses, those of a material on
/// meshes, an effect and a material on sprites, each after a line that says so on the page's
/// console: `draw_plain` in `browser_module.h` puts them in the module.
#[cfg(not(feature = "wgpu"))]
pub(crate) fn plain() -> [String; 3] {
    let meshes = crate::stage::NONE.concat();
    [(PLAIN, meshes.as_str()), WITHOUT, UNPAINTED].map(|(then, wgsl)| format!("{then}\n{wgsl}"))
}

/// How a refusal of a material in a page ends: what is drawn all the same.
pub(crate) const PLAIN: &str = ". What it is on is drawn with the plain material";

/// How that of an effect ends, and the effect that stands in: the picture goes through.
const WITHOUT: (&str, &str) = (". The picture is shown without it", crate::stage::BUILT_IN[0].1);

/// The same of a material on sprites: the quad as it is with none.
const UNPAINTED: (&str, &str) = (
    PLAIN,
    "fn fragment(uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> { return color; }\n",
);

/// What stands in for the one function of `kind`'s module `wgsl`, the game's `stage`: how a
/// refusal ends, and the module with the engine's function.
#[cfg(any(test, all(feature = "wgpu", target_family = "wasm")))]
pub(crate) fn plain_function(kind: &PipelineKind, wgsl: &str, stage: &Stage) -> (&'static str, String) {
    let (then, plain) = if matches!(kind, PipelineKind::Sprite(..)) { UNPAINTED } else { WITHOUT };
    // The game's part is as many lines as its file.
    let (lines, _) = own(stage);
    let ours = wgsl.splitn(lines + 1, '\n').nth(lines).unwrap_or_default();
    (then, format!("{}\n{ours}", plain.trim_end()))
}

/// The last line of a material's module, whose three functions come first in it.
pub(crate) fn of_material(materials: &[MaterialSpec], number: u32) -> String {
    let Some(material) = crate::stage::material(materials, number) else { return String::new() };
    said(material.stages().into_iter().zip(crate::stage::NONE).map(|(stage, none)| match stage {
        Some(stage) => own(stage),
        None => (none.lines().count(), ""),
    }))
}

/// The game's text in a module of one function: its effect, or a material's `fragment` on
/// sprites. None where the function is the engine's.
#[cfg(any(test, not(feature = "wgpu"), target_family = "wasm"))]
pub(crate) fn function<'a>(
    kind: &PipelineKind,
    materials: &'a [MaterialSpec],
    effects: &'a [EffectSpec],
) -> Option<&'a Stage> {
    match kind {
        PipelineKind::Effect(name, ..) => {
            effects.iter().find(|effect| effect.name == *name).map(|effect| &effect.stage)
        }
        PipelineKind::Sprite(_, number) => crate::stage::material(materials, *number)?.fragment.as_ref(),
        _ => None,
    }
}

/// The last line of a module whose one function is `stage`.
#[cfg(any(test, not(feature = "wgpu"), target_family = "wasm"))]
pub(crate) fn of_function(stage: Option<&Stage>) -> String {
    said(stage.map(own).into_iter())
}

/// How many lines of a module are `stage`'s, and its file.
fn own(stage: &Stage) -> (usize, &str) {
    (stage.wgsl.trim_end().lines().count(), &stage.file)
}

/// `//whose:LINES FILE|LINES FILE|`, or nothing when no file is named.
fn said<'a>(parts: impl Iterator<Item = (usize, &'a str)>) -> String {
    let (mut line, mut any) = ("\n//whose:".to_owned(), false);
    for (lines, file) in parts {
        any |= !file.is_empty();
        line += &format!("{lines} {file}|");
    }
    if any {
        line
    } else {
        String::new()
    }
}

/// What a device said of a module it refused once the game went on, or of a pipeline of it, at
/// the game's own file and line when it points into one of them, by the module's last line,
/// `whose`: in the words `told` in `browser_module.h` has. Where it names no line, as a
/// browser's driver may not, the files are named.
#[cfg(feature = "wgpu")]
pub(crate) fn refused_late(whose: &str, message: &str, then: &str) -> String {
    let parts: Vec<(usize, &str)> = whose
        .trim_start()
        .trim_start_matches("//whose:")
        .split_terminator('|')
        .filter_map(|part| part.split_once(' '))
        .map(|(lines, file)| (lines.parse().unwrap_or(0), file))
        .collect();
    let mut files: Vec<&str> = parts.iter().map(|(_, file)| *file).filter(|file| !file.is_empty()).collect();
    files.dedup();
    let mut at = files.join(" and ");
    if let Some(mut line) = crate::stage::line_of(message) {
        at = format!("the engine's part of a shader with {at}");
        for (lines, file) in parts {
            if line <= lines {
                if !file.is_empty() {
                    at = format!("{file} line {line}");
                }
                break;
            }
            line -= lines;
        }
    }
    format!("the browser refused {at}: {}{then}", crate::stage::wrong(message))
}

/// Whether one of a module's `stages` asks for what WebGL2 has not, said on the page's console
/// when the graph is made ready, ending on `then`: the engine's functions stand in from the
/// first frame, and no pipeline is tried.
#[cfg(feature = "wgpu")]
pub(crate) fn lacks_said<'a>(mut stages: impl Iterator<Item = &'a Stage>, then: &str) -> bool {
    let Some((file, line, lacked)) = stages.find_map(|stage| stage.not_in_webgl2()) else { return false };
    tell(format!("the browser refused {file} line {line}: WebGL2 has no `{lacked}`{then}"));
    true
}

/// Says `refused` on the page's console, once: a material is many modules (its shadow's, its
/// distance's, a posed thing's), refused in the same words but for a number of the compiler's.
#[cfg(feature = "wgpu")]
pub(crate) fn tell(refused: String) {
    static TOLD: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());
    let (at, words) = refused.split_once(": ").unwrap_or(("", &refused));
    let words = (at.to_owned(), words.replace(|digit: char| digit.is_ascii_digit(), ""));
    let mut told = TOLD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !told.contains(&words) {
        eprintln!("{refused}");
        told.push(words);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_module_ends_on_whose_its_first_lines_are() {
        let stage = |file: &str, wgsl: &str| Stage { file: file.to_owned(), wgsl: wgsl.to_owned() };
        let sea =
            MaterialSpec { fragment: Some(stage("art/sea.wgsl", "one\ntwo\n\n")), ..MaterialSpec::default() };
        let none = |at: usize| crate::stage::NONE[at].lines().count();
        let line = format!("\n//whose:{} |2 art/sea.wgsl|{} |", none(0), none(2));
        assert_eq!(of_material(std::slice::from_ref(&sea), 1), line);
        assert_eq!((of_material(&[sea], 0), of_material(&[MaterialSpec::default()], 1)), Default::default());
        let film =
            EffectSpec { name: "film".to_owned(), stage: stage("film.wgsl", "one"), ..EffectSpec::default() };
        let kind =
            |name: &str| PipelineKind::Effect(name.to_owned(), crate::graph::Format::Rgba16Float, false);
        let of = |name: &str| of_function(function(&kind(name), &[], std::slice::from_ref(&film)));
        assert_eq!((of("film").as_str(), of("sharpen").as_str()), ("\n//whose:1 film.wgsl|", ""));
        let asks = |wgsl: &str| lacks_said([&stage("s.wgsl", wgsl)].into_iter(), PLAIN);
        assert!(asks("fn never(it: texture_cube_array<f32>) {}"));
        assert!(!asks("// no texture_cube_array\nfn never(it: texture_cube<f32>) {}"));
    }

    /// The module is the game's but for its one function, and compiles.
    #[test]
    fn a_plain_function_stands_in_for_the_games_in_its_own_module() {
        let stage = |wgsl: &str| Stage { file: "own.wgsl".to_owned(), wgsl: wgsl.to_owned() };
        let film = "fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {\n    return nothing;\n}\n\n";
        let ink = "fn fragment(uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {\n    return nothing;\n}\n\n";
        let pictures = vec!["a.png".to_owned()];
        let effects = [EffectSpec {
            name: "film".to_owned(),
            stage: stage(film),
            pictures: pictures.clone(),
            ..EffectSpec::default()
        }];
        let materials = [MaterialSpec { fragment: Some(stage(ink)), pictures, ..MaterialSpec::default() }];
        let format = crate::graph::Format::Rgba8;
        for (kind, own) in [
            (PipelineKind::Effect("film".to_owned(), format, true), "return one("),
            (PipelineKind::Sprite(format, 1), "return color;"),
        ] {
            let wgsl = crate::stage::one_function(&kind, &materials, &effects).unwrap().unwrap();
            assert!(crate::checked::naga_says(&wgsl).is_err());
            let stage = function(&kind, &materials, &effects).unwrap();
            let (_, plain) = plain_function(&kind, &wgsl, stage);
            assert_eq!(crate::checked::naga_says(&plain), Ok(()));
            assert!(plain.contains(own) && plain.contains("picture_0") && !plain.contains("nothing"));
        }
    }
}
