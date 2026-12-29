//! Whether a game's shaders compile, asked as the game loads and with no device: what the frame
//! that draws one would refuse is refused by a check, a run and an export first, at the maker's
//! own file and line in naga's words. A material is drawn by many modules, which differ by the
//! texts of the engine's that stand in them; a check looks at the plain one and at one with every
//! such text at once ([`forms`]), so no name of ours is new to a material when a frame first asks
//! for the lamps past the strongest, a far place or an outline.

use crate::graph::Lit;
use crate::raster::Mode;
use crate::stage::{self, EffectSpec, MaterialSpec, Stage};
use crate::words::words;

/// Why effect `name`'s module does not compile, said of the game's own file and line, with
/// no device: a check, and a game made for the browser, which says nothing of a line, are
/// refused here first. Ok for the engine's effects and a name there is not.
pub fn check_effect(effects: &[EffectSpec], name: &str) -> Result<(), String> {
    let Some(effect) = effects.iter().find(|effect| effect.name == name) else { return Ok(()) };
    unmet(&[&effect.stage]).map_err(|said| format!("effect `{name}`: {said}"))?;
    // Into and from 8-bit targets, and with a float one among those read or written.
    for (float, whole) in [(false, true), (false, false), (true, false)] {
        let wgsl = stage::effect_module(effects, name, float, whole).unwrap_or_default();
        naga_says(&wgsl).map_err(|message| stage::effect_refused(effects, name, &message))?;
    }
    Ok(())
}

/// Why material `name`'s modules do not compile, said of its own file and line with
/// naga's own words, with no device: what loading a game refuses, so a material that
/// does not compile is never found first by the frame that draws it. Ok for a name that
/// is none of `materials`.
///
/// With `sprites` the material is drawn on sprites ([`crate::graph::Graph::sprites`]),
/// which run its `fragment` alone: one with none, or with a `vertex` or a `light`, is refused.
pub fn check_material(materials: &[MaterialSpec], name: &str, sprites: bool) -> Result<(), String> {
    let Some(at) = materials.iter().position(|material| material.name == name) else { return Ok(()) };
    let (material, number) = (&materials[at], at as u32 + 1);
    let stages: Vec<&Stage> = material.stages().into_iter().flatten().collect();
    unmet(&stages).map_err(|said| format!("material `{name}`: {said}"))?;
    if !sprites {
        for (lit, mode) in forms(material) {
            naga_says(&stage::meshes(materials, number, (mode.hdr, lit), mode))
                .map_err(|message| stage::refused(materials, number, &message))?;
        }
        return Ok(());
    }
    if material.fragment.is_none() || material.vertex.is_some() || material.light.is_some() {
        return Err(format!("material `{name}` is drawn on sprites, in a game whose frame graph draws no meshes, and a sprite runs a material's `fragment` alone: name its file as `fragment`, and no `vertex` or `light`"));
    }
    let wgsl = stage::sprite_module(materials, number).unwrap_or_default();
    naga_says(&wgsl).map_err(|message| stage::sprite_refused(materials, number, &message))
}

/// The first thing `stages`, a game's in one module, read that naga takes and no pipeline of ours
/// has, so a device refuses each: what the text binds itself, and an `override` with no value.
fn unmet(stages: &[&Stage]) -> Result<(), String> {
    let texts: Vec<_> = stages.iter().map(|stage| (stage, words(&stage.wgsl))).collect();
    let is_read =
        |name| texts.iter().flat_map(|(_, words)| words).filter(|word| word.text == name).count() > 1;
    for (stage, words) in &texts {
        let of = |at: usize| words.get(at).map_or("", |word| word.text);
        let ends = |name: usize| (name..words.len()).map(of).find(|text| ["=", ";"].contains(text));
        for (kind, name) in crate::own::declared(words) {
            let why = match of(kind) {
                // Every other one is a picture, a sampler or a buffer.
                "var" if !matches!(of(kind + 2), "private" | "workgroup") => {
                    "is a binding of the shader's own, and the engine fills none but its own: name a picture in `pictures` and read `picture_0` or `picture_1`; numbers come in `p`, an effect's from `numbers()`"
                }
                "override" if ends(name) == Some(";") => {
                    "has no value, and nothing gives it one: write its value after an `=`"
                }
                _ => continue,
            };
            if is_read(of(name)) {
                let line = stage.wgsl[..words[name].at].matches('\n').count() + 1;
                return Err(format!("{} line {line}: `{}` {why}", stage.file, of(name)));
            }
        }
    }
    Ok(())
}

/// The forms of `material`'s module on meshes that a check looks at: plain, and with every text at
/// once that a pass, a thing or a game adds, so with every name of ours any form has.
pub(crate) fn forms(material: &MaterialSpec) -> [(Lit, Mode); 2] {
    #[cfg(not(feature = "mirror"))]
    let lit = true;
    // One with pictures of its own reads no reflections (`Lit::of`).
    #[cfg(feature = "mirror")]
    let lit = Lit {
        occlusion: true,
        mirror: material.pictures.is_empty(),
        ssr: material.pictures.is_empty(),
        mirrored: false,
    };
    #[cfg(not(feature = "mirror"))]
    let _ = material;
    let every = Mode {
        coverage: true,
        mask: true,
        hdr: true,
        skin: true,
        dither: true,
        impostors: true,
        physical: true,
        #[cfg(feature = "3d")]
        many: true,
        #[cfg(feature = "3d")]
        fog_lights: true,
        outline: true,
        after: true,
        motion: true,
        fills: true,
        clocked: true,
        #[cfg(feature = "baked")]
        baked: true,
        ..Mode::default()
    };
    [(Lit::default(), Mode::default()), (lit, every)]
}

/// What naga says of a module that does not parse or validate, or what a browser would refuse
/// in one that does ([`crate::strict`]): the message and where (`wgsl:LINE:COLUMN`), which
/// [`stage::line_of`] reads.
pub(crate) fn naga_says(wgsl: &str) -> Result<(), String> {
    let (message, at) = match naga::front::wgsl::parse_str(wgsl) {
        Err(error) => (error.message().to_owned(), error.location(wgsl)),
        Ok(module) => {
            let flags = naga::valid::ValidationFlags::all();
            match naga::valid::Validator::new(flags, naga::valid::Capabilities::default()).validate(&module) {
                Ok(_) => {
                    let Some((message, at)) = crate::strict::refused(wgsl) else { return Ok(()) };
                    (message, Some(naga::Span::new(at as u32, at as u32).location(wgsl)))
                }
                Err(error) => (error.as_inner().to_string(), error.location(wgsl)),
            }
        }
    };
    let at = at.map_or_else(String::new, |at| format!("\nwgsl:{}:{}", at.line_number, at.line_position));
    Err(format!("{message}{at}"))
}
