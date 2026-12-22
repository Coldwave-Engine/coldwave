//! `assets.cooked`: what the cook makes of one file of the game, for the editor's Assets
//! panel and the Inspector: a picture's size and levels, an atlas's frames, a model's
//! parts. It cooks the way the game loads the file, through the program's cache when it
//! named one (a second ask is a hit), else now and kept nowhere. A file the cook refuses
//! is an answer with its `problem`, never a failed command.

use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

pub(crate) fn assets_cooked(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let path = args.text("path").trim_start_matches("./").to_owned();
    session.take_in_named(&session.folder().join(&path));
    // One of the engine's own shapes that a Mesh of the game names: no file, no cache.
    #[cfg(feature = "render")]
    if let Some(model) = crate::parts::shapes::shape(&path).filter(|_| session.names_model(&path)) {
        let mut answer = json!({
            "path": path, "importer": "model", "key": null, "picture": null, "frames": null, "pages": null, "parts": null,
            "problem": null,
        });
        answer["parts"] = json!(parts_of(&model, &path));
        return Ok(answer);
    }
    let sources = session.sources_hashing(&|_| false);
    if !sources.iter().any(|sourced| sourced.path == path) {
        let files: Vec<&str> = sources.iter().map(|sourced| sourced.path.as_str()).collect();
        return Err(RemoteError::BadParams {
            command: "assets.cooked".to_owned(),
            problem: format!(
                "the game loads no file \"{path}\". It loads (as assets.sources lists them): {}.",
                files.join(", ")
            ),
        });
    }
    let mut answer = json!({
        "path": path, "importer": null, "key": null, "picture": null, "frames": null, "pages": null, "parts": null,
        "clips": null, "bones": null, "problem": null,
    });
    let Some(importer) = frost_assets::Importer::of(&path) else { return Ok(answer) };
    answer["importer"] = json!(importer.name);
    let file = session.folder().join(&path);
    let source = session.source();
    let near = file.parent().unwrap_or(session.folder()).to_owned();
    let refused = |reason: String| {
        format!("{}: {path} cannot be cooked: {reason}.", frost_assets::refusal_code(&reason))
    };
    let bytes = match source.raw(&file) {
        Ok(bytes) => bytes,
        Err(error) => {
            answer["problem"] = json!(error.to_string());
            return Ok(answer);
        }
    };
    let beside = |name: &str| {
        source.raw(&near.join(name)).map(|bytes| bytes.into_owned()).map_err(|error| error.to_string())
    };
    let listed = source.list(&near);
    // As the game loads it: a model the project shows with plain pictures, with those.
    let read = |file: &std::path::Path| {
        source.raw(file).ok().map(|text| String::from_utf8_lossy(&text).into_owned())
    };
    let plain = crate::project::pictures_in(session.files(), read).plain_for(&path);
    let cooked = match cache() {
        Some((cache, profile)) => {
            let profile = frost_assets::profile_with(profile, plain);
            frost_assets::cook_listed(cache, &path, &bytes, &profile, &beside, &listed)
                .map(|cooked| cooked.map(|cooked| (Some(cooked.key.to_string()), cooked.blob)))
        }
        None => {
            let profile = frost_assets::profile_with("desktop", plain);
            frost_assets::cook_uncached_listed(&path, &bytes, &profile, &beside, &listed)
                .map(|blob| blob.map(|blob| (None, blob)))
        }
    };
    let (key, blob) = match cooked {
        Some(Ok(cooked)) => cooked,
        Some(Err(reason)) => {
            answer["problem"] = json!(refused(reason));
            return Ok(answer);
        }
        None => return Ok(answer),
    };
    answer["key"] = json!(key);
    let picture = |texture: &frost_assets::Texture| {
        let levels = 1 + texture.mips.len();
        json!({"width": texture.width, "height": texture.height, "levels": levels, "srgb": texture.colour})
    };
    match importer.name.as_str() {
        "image" => {
            if let Ok(texture) = frost_assets::Texture::from_bytes(&blob) {
                answer["picture"] = picture(&texture);
            }
        }
        "atlas" => {
            if let Ok(atlas) = frost_assets::Atlas::from_bytes(&blob) {
                atlas_answer(&mut answer, &atlas, &[]);
            }
        }
        // An Aseprite file: its atlas, its slices' borders and its tags as the game's clips.
        "aseprite" => {
            if let Ok(made) = frost_assets::aseprite::Cooked::from_bytes(&blob) {
                atlas_answer(&mut answer, &made.atlas, &made.borders);
                let clips: Vec<Value> = made
                    .clips
                    .iter()
                    .map(|clip| {
                        let seconds = (clip.frames.len() as u32 * clip.unit) as f32 / 60.0;
                        let name = crate::parts::tag_clip_name(&path, &clip.name);
                        json!({"name": name, "seconds": seconds, "loops": clip.looped})
                    })
                    .collect();
                answer["clips"] = json!(clips);
            }
        }
        "model" | "shape" => {
            if let Ok(model) = frost_assets::Model::from_bytes(&blob) {
                answer["parts"] = json!(parts_of(&model, &path));
                // The rig the cook keeps in a model with a skin or a clip: its clips, and
                // its skins' joints with the joint each is under.
                let rig = model.rig.unwrap_or_default();
                let clips: Vec<Value> = rig
                    .clips
                    .iter()
                    .map(|clip| json!({"name": clip.name, "seconds": clip.seconds, "loops": clip.loops}))
                    .collect();
                let bones = rig.bones();
                let named: Vec<Value> = bones
                    .iter()
                    .map(|bone| {
                        let above = rig.bone_above(*bone, &bones).map(|up| rig.nodes[up].name.clone());
                        json!({"name": rig.nodes[*bone].name, "parent": above})
                    })
                    .collect();
                answer["clips"] = json!(clips);
                answer["bones"] = json!(named);
            }
        }
        _ => {}
    }
    Ok(answer)
}

/// A model's parts as `assets.cooked` answers them: each with its material's name and, as
/// `paint`, what the material is (a picture beside the model named from `path`'s folder).
fn parts_of(model: &frost_assets::Model, path: &str) -> Vec<Value> {
    let folder = std::path::Path::new(path).parent().map(|folder| folder.to_string_lossy().into_owned());
    let mut parts = Vec::new();
    for mesh in &model.meshes {
        for (at, primitive) in mesh.primitives.iter().enumerate() {
            let material = primitive.material.and_then(|material| model.materials.get(material as usize));
            parts.push(json!({
                "mesh": mesh.name, "part": at, "vertices": primitive.vertex_count(),
                "triangles": primitive.levels.first().map_or(0, |level| level.count / 3),
                "left_out": primitive.left_out, "material": material.map(|material| &material.name),
                "paint": material.map(|material| paint(model, material, folder.as_deref())),
            }));
        }
    }
    parts
}

/// What a part's material is, as the cook kept it: its factors (colours in linear light),
/// its normal picture's scale and occlusion picture's strength, how it uses alpha, whether
/// both faces are lit, its texture transform, and each picture by its path in the game when
/// it is beside the model, else as `#N`, the model's Nth picture inside it; null for none.
fn paint(
    model: &frost_assets::Model,
    material: &frost_assets::mesh::Material,
    folder: Option<&str>,
) -> Value {
    let picture = |slot: usize| {
        let at = material.pictures[slot]?;
        let image = model.images.get(at as usize)?;
        Some(match (image.file.is_empty(), folder) {
            (true, _) => format!("#{at}"),
            (false, Some(folder)) if !folder.is_empty() => format!("{folder}/{}", image.file),
            (false, _) => image.file.clone(),
        })
    };
    let mode = match material.alpha_mode {
        frost_assets::mesh::AlphaMode::Opaque => "opaque",
        frost_assets::mesh::AlphaMode::Mask | frost_assets::mesh::AlphaMode::Coverage => "mask",
        frost_assets::mesh::AlphaMode::Blend => "blend",
    };
    let [ox, oy, rotation, sx, sy] = material.uv;
    json!({
        "base_color": material.base_colour,
        "base_color_texture": picture(0),
        "metallic": material.metallic,
        "roughness": material.roughness,
        "metallic_roughness_texture": picture(1),
        "normal_texture": picture(2),
        "normal_scale": material.normal_scale,
        "occlusion_texture": picture(3),
        "occlusion_strength": material.occlusion_strength,
        "emissive_texture": picture(4),
        "emissive": material.emissive.map(|c| c * material.emissive_strength),
        "alpha_mode": mode,
        "alpha_cutoff": material.alpha_cutoff,
        "double_sided": material.double_sided,
        "uv": {"offset": [ox, oy], "rotation": rotation, "scale": [sx, sy]},
    })
}

/// The program's cache and profile, when it cooks through one.
fn cache() -> Option<(&'static frost_assets::Cache, &'static str)> {
    #[cfg(feature = "render")]
    return crate::cooking::cache();
    #[cfg(not(feature = "render"))]
    None
}

/// An atlas's `picture` (its first page), `pages` and `frames` in `answer`, each frame with
/// its nine-slice `borders` where `borders` names it.
fn atlas_answer(answer: &mut Value, atlas: &frost_assets::Atlas, borders: &[(String, [u32; 4])]) {
    let picture = |texture: &frost_assets::Texture| json!({"width": texture.width, "height": texture.height, "levels": 1 + texture.mips.len(), "srgb": texture.colour});
    answer["picture"] = picture(&atlas.pages[0].texture);
    answer["pages"] = json!(atlas.pages.iter().map(|page| picture(&page.texture)).collect::<Vec<_>>());
    let frames: Vec<Value> = atlas
        .frames
        .iter()
        .map(|frame| {
            let [x, y, w, h] = frame.source;
            let border = borders
                .iter()
                .find(|(name, _)| *name == frame.name)
                .map(|(_, [l, r, t, b])| json!({"left": l, "right": r, "top": t, "bottom": b}));
            json!({
                "name": frame.name, "x": frame.x, "y": frame.y, "w": frame.w, "h": frame.h,
                "page": frame.page, "rotated": frame.turned,
                "trim": {"x": x, "y": y, "w": w, "h": h},
                "pivot": frame.pivot.map(|[x, y]| json!({"x": x, "y": y})),
                "borders": border,
            })
        })
        .collect();
    answer["frames"] = json!(frames);
}
