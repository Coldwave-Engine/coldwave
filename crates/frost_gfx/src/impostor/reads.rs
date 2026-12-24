//! What a material's functions read that a far place cannot give them as its model does: it
//! is one square, with pictures of the whole model from 64 sides in the place of its parts'.
//! Told by the words of its text, and in doubt it is said to read it: a model is then drawn as
//! itself however far, which is never wrong.

use crate::graph::MaterialSpec;
use crate::words::{words, Word};

/// The part's own pictures, by the names a material reads them by.
const PICTURES: [&str; 5] =
    ["base_picture", "normal_picture", "surface_picture", "glow_picture", "occlusion_picture"];

/// What `material` reads that a far place has not, and the file that does; None: it is drawn
/// there as it is on its model.
pub fn lost(material: &MaterialSpec) -> Option<(&str, String)> {
    material.stages().into_iter().flatten().find_map(|stage| {
        let words = words(&stage.wgsl);
        (0..words.len())
            .find_map(|at| named(&words, at))
            .or_else(|| handed(&words))
            .map(|what| (&*stage.file, what))
    })
}

/// The text of the word at `at`, or none.
fn word<'a>(words: &[Word<'a>], at: usize) -> &'a str {
    words.get(at).map_or("", |word| word.text)
}

/// The parts read of the vector named at `at`: `rgb` of `corner_color.rgb`, none of it whole.
fn parts<'a>(words: &[Word<'a>], at: usize) -> Option<&'a str> {
    (word(words, at + 1) == ".").then(|| word(words, at + 2))
}

/// Whether `parts` of a colour have its alpha among them (all of it has).
fn alpha(parts: Option<&str>) -> bool {
    parts.is_none_or(|parts| parts.contains(['a', 'w']))
}

/// What the word at `at` reads by a name of the engine's.
fn named(words: &[Word<'_>], at: usize) -> Option<String> {
    let name = word(words, at);
    if at > 0 && word(words, at - 1) == "." {
        return None;
    }
    if PICTURES.contains(&name) {
        return Some(format!("its part's own `{name}`"));
    }
    match name {
        "uv2" if !matches!(parts(words, at), Some("y" | "g")) => Some("`uv2.x`".to_owned()),
        "corner_color" if alpha(parts(words, at)) => Some("the alpha of `corner_color`".to_owned()),
        _ => None,
    }
}

/// What `fragment` reads of what it is handed: its uv, its colour's alpha but to hand it back,
/// and which way the surface faces by how its place runs from pixel to pixel.
fn handed(words: &[Word<'_>]) -> Option<String> {
    let start = (0..words.len()).find(|at| (word(words, *at), word(words, at + 1)) == ("fn", "fragment"))?;
    let open = (start..words.len()).find(|at| word(words, *at) == "{")?;
    let given: Vec<&str> = (start..open)
        .filter(|at| word(words, at + 1) == ":" && matches!(word(words, at - 1), "(" | ","))
        .map(|at| word(words, at))
        .collect();
    let &[world, _, uv, color, ..] = given.as_slice() else { return None };
    let mut deep = 0;
    // Where the statement gone through begins, and how many brackets it is in.
    let (mut from, mut within) = (open + 1, 0);
    for at in open..words.len() {
        match word(words, at) {
            "{" => (deep, from) = (deep + 1, at + 1),
            "}" if deep == 1 => return None,
            "}" => (deep, from) = (deep - 1, at + 1),
            ";" => (from, within) = (at + 1, 0),
            "(" => within += 1,
            ")" => within -= 1,
            _ if word(words, at - 1) == "." => {}
            name if name == uv => return Some(format!("its `{uv}`")),
            name if name == color && parts(words, at).is_some_and(|parts| alpha(Some(parts))) => {
                let back = (word(words, from), word(words, from + 1), within) == ("return", "vec4", 1);
                if !back || (word(words, at + 3), word(words, at + 4)) != (")", ";") {
                    return Some(format!("the alpha of its `{color}`"));
                }
            }
            name if (name.starts_with("dpd") || name.starts_with("fwidth"))
                && (word(words, at + 2), word(words, at + 3)) == (world, ")") =>
            {
                return Some(format!("how its `{world}` runs from pixel to pixel"));
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::Stage;

    /// What a material whose `fragment` is `body`, in a file with `helpers`, reads.
    fn read(helpers: &str, body: &str) -> Option<String> {
        let wgsl = format!("{helpers}\nfn fragment(at: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, tone: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {{ {body} }}\n");
        let stage = Some(Stage { file: "bark.wgsl".to_owned(), wgsl });
        let material = MaterialSpec { fragment: stage, ..MaterialSpec::default() };
        lost(&material).map(|(file, what)| {
            assert_eq!(file, "bark.wgsl");
            what
        })
    }

    #[test]
    fn what_a_far_place_has_not_is_found_by_the_words_of_a_material() {
        for body in [
            "return tone;",
            "return vec4<f32>(tone.rgb * (0.8 + 0.2 * chance(origin).x), tone.a);",
            "return vec4(linear(corner_color.rgb) * thing.x * step(0.001, uv2.y), 1.0);",
            "lit_normal = normalize(mix(normal, at - origin, 0.7)); return tone;",
            "// Its uv is not read, nor base_picture.\nreturn tone * fwidth(at.y);",
            "if at.y > 2.0 { return tone; } return vec4<f32>(tone.rgb, tone.a);",
        ] {
            assert_eq!(read("fn paint(uv: vec2<f32>) -> f32 { return uv.x; }", body), None, "{body}");
        }
        for (body, what) in [
            (
                "return textureSample(base_picture, paint_sampler, at.xz) * tone;",
                "its part's own `base_picture`",
            ),
            ("return tone * fract(uv.x);", "its `uv`"),
            ("if at.y > 2.0 { return tone; } return tone * paint(uv);", "its `uv`"),
            ("return tone * uv2.x;", "`uv2.x`"),
            ("return tone * step(length(uv2), 0.5);", "`uv2.x`"),
            ("return tone * corner_color.a;", "the alpha of `corner_color`"),
            ("let c = corner_color; return tone * c;", "the alpha of `corner_color`"),
            ("return vec4(mix(tone.rgb, vec3(1.0), tone.a), 1.0);", "the alpha of its `tone`"),
            ("let wet = tone.a; return vec4(tone.rgb, wet);", "the alpha of its `tone`"),
            ("lit_normal = cross(dpdx(at), dpdy(at)); return tone;", "how its `at` runs from pixel to pixel"),
        ] {
            assert_eq!(read("", body).as_deref(), Some(what), "{body}");
        }
        assert_eq!(
            read("fn wet() -> f32 { return uv2.x; }", "return tone * wet();").as_deref(),
            Some("`uv2.x`")
        );
        let light = "fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> { return base * radiance * uv2.x; }";
        let light = Some(Stage { file: "leaf.wgsl".to_owned(), wgsl: light.to_owned() });
        let material = MaterialSpec { light, ..MaterialSpec::default() };
        assert_eq!(lost(&material), Some(("leaf.wgsl", "`uv2.x`".to_owned())));
    }
}
