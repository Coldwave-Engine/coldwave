//! Import losses, read from the source even when the cooked model is cached: every
//! material factor, picture, extension, vertex attribute, primitive and node a glTF file
//! holds that the engine does not carry over, each said with where it is and what the game
//! will look like for it (`frost check` and `frost cook` say each as `W0460`). What the
//! cook reads is never said: the core factors (a 0 is drawn as 0), the base colour's
//! picture transform, `KHR_materials_emissive_strength`, `COLOR_0`, morph targets, one skin of
//! eight joints a corner, and every node's transform.
use crate::gltf::{glb, list, GLB_MAGIC};
use serde_json::Value;

/// What a material extension adds that is not drawn, for each one a Blender export writes.
fn extension_loss(extension: &str) -> &'static str {
    match extension {
        "KHR_materials_unlit" => "it is lit and shaded by the scene's lights, not drawn flat in its colour",
        "KHR_materials_transmission" => "it is drawn opaque: what is behind it (glass, water) does not show through",
        "KHR_materials_volume" => "it has no thickness: no tint deepens through it",
        "KHR_materials_clearcoat" => "it has no clear glossy coat: the surface looks only as glossy as its roughness",
        "KHR_materials_sheen" => "it has no soft sheen at its edges: cloth and velvet look like plain plastic",
        "KHR_materials_specular" => {
            "its reflection's strength and tint are the default (4% white), not its own"
        }
        "KHR_materials_ior" => "it reflects as glass of index 1.5 does, not by its own index",
        "KHR_materials_iridescence" => "it has no rainbow film: it shows its base colour only",
        "KHR_materials_anisotropy" => "its highlights are round, not stretched along a grain (brushed metal, hair)",
        "KHR_materials_dispersion" => "it splits no light into colours",
        "KHR_materials_diffuse_transmission" => "no light passes through it to its back (leaves, paper)",
        "KHR_materials_pbrSpecularGlossiness" => {
            "its colours and gloss come from the metallic-roughness fields alone: without them, white and full metal"
        }
        "KHR_materials_variants" => "only its default material is drawn; its other variants are not offered",
        _ => "what it adds to the surface is not drawn",
    }
}

/// Features a glTF file contains that the renderer does not read, one sentence each: where,
/// what, and what the game will look like for it. `beside` reads the buffers beside it, asked
/// for only where it has shapes or corners more than four joints hold; malformed JSON is left
/// to the importer to diagnose.
pub fn model_omissions(file: &[u8], beside: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Vec<String> {
    let json = if file.starts_with(GLB_MAGIC) {
        let Ok((json, _)) = glb(file) else { return Vec::new() };
        json
    } else {
        file.to_vec()
    };
    let Ok(root) = serde_json::from_slice::<Value>(&json) else { return Vec::new() };
    let mut out = unread(&root, file, beside);
    for (at, material) in list(&root, "materials").iter().enumerate() {
        let name = material["name"].as_str().map_or_else(|| format!("{at}"), str::to_owned);
        let name = format!("material \"{name}\"");
        for (extension, _) in material["extensions"].as_object().into_iter().flatten() {
            if extension != "KHR_materials_emissive_strength" {
                out.push(format!("{name}: {extension} is not read: {}", extension_loss(extension)));
            }
        }
        let pbr = &material["pbrMetallicRoughness"];
        for (slot, texture) in [
            ("baseColorTexture", &pbr["baseColorTexture"]),
            ("metallicRoughnessTexture", &pbr["metallicRoughnessTexture"]),
            ("normalTexture", &material["normalTexture"]),
            ("occlusionTexture", &material["occlusionTexture"]),
            ("emissiveTexture", &material["emissiveTexture"]),
        ] {
            let transform = &texture["extensions"]["KHR_texture_transform"];
            if slot != "baseColorTexture" && !transform.is_null() {
                out.push(format!(
                    "{name}: the {slot}'s own KHR_texture_transform is not read: the picture is laid on as the base colour's is, so it tiles and sits otherwise than the file says"
                ));
            }
            let uv = transform["texCoord"].as_u64().or(texture["texCoord"].as_u64()).unwrap_or(0);
            if uv != 0 {
                out.push(format!(
                    "{name}: the {slot} reads TEXCOORD_{uv}, which is not read: it is laid on by TEXCOORD_0, so it lands in the wrong places"
                ));
            }
        }
    }
    for (at, mesh) in list(&root, "meshes").iter().enumerate() {
        let name = mesh["name"].as_str().map_or_else(|| format!("{at}"), str::to_owned);
        let name = format!("mesh \"{name}\"");
        for (part, primitive) in list(mesh, "primitives").iter().enumerate() {
            let mode = primitive["mode"].as_u64().unwrap_or(4);
            if mode != 4 {
                let kind = [
                    "points",
                    "lines",
                    "a line loop",
                    "a line strip",
                    "",
                    "a triangle strip",
                    "a triangle fan",
                ]
                .get(mode as usize)
                .copied()
                .unwrap_or("an unknown mode");
                out.push(format!(
                    "{name} part {part}: {kind} (mode {mode}) is not read, only triangle lists: the part is not drawn"
                ));
                continue;
            }
            for (attribute, _) in primitive["attributes"].as_object().into_iter().flatten() {
                let loss = match attribute.as_str() {
                    "POSITION" | "NORMAL" | "TANGENT" | "TEXCOORD_0" | "TEXCOORD_1" | "COLOR_0"
                    | "JOINTS_0" | "WEIGHTS_0" | "JOINTS_1" | "WEIGHTS_1" => continue,
                    custom if custom.starts_with('_') => continue,
                    uv if uv.starts_with("TEXCOORD_") => {
                        "only TEXCOORD_0 and TEXCOORD_1 are: a picture laid on by it is laid on by TEXCOORD_0"
                    }
                    colour if colour.starts_with("COLOR_") => {
                        "only COLOR_0 is: the paint in this set is not shown"
                    }
                    bones if bones.starts_with("JOINTS_") || bones.starts_with("WEIGHTS_") => {
                        "only eight joints a corner are: a corner pulled by more bends by its eight strongest"
                    }
                    _ => "the engine has no use for it",
                };
                out.push(format!("{name} part {part}: the attribute {attribute} is not read: {loss}"));
            }
        }
    }
    for (at, node) in list(&root, "nodes").iter().enumerate() {
        if !node["extensions"]["EXT_mesh_gpu_instancing"].is_null() {
            let name = node["name"].as_str().map_or_else(|| format!("{at}"), str::to_owned);
            out.push(format!(
                "node \"{name}\": EXT_mesh_gpu_instancing is not read: its mesh is drawn once at the node, not at each of its instances"
            ));
        }
    }
    let said = &root["extensions"]["VRMC_vrm"]["expressions"];
    for (name, face) in
        ["preset", "custom"].iter().flat_map(|kind| said[kind].as_object().into_iter().flatten())
    {
        let over = ["overrideBlink", "overrideLookAt", "overrideMouth"];
        let over = over.into_iter().find(|key| face[key].as_str().is_some_and(|how| how != "none"));
        if face["isBinary"].as_bool() == Some(true) {
            out.push(format!(
                "expression \"{name}\": isBinary is not read: it goes on by degrees, not at once"
            ));
        }
        if let Some(over) = over {
            out.push(format!("expression \"{name}\": {over} is not read: it is added to the others, which it stops elsewhere"));
        }
    }
    let shown = root["scene"].as_u64().unwrap_or(0) as usize;
    for (at, scene) in list(&root, "scenes").iter().enumerate().filter(|(at, _)| *at != shown) {
        let name = scene["name"].as_str().unwrap_or("unnamed");
        out.push(format!("scene {at} ({name}) is not drawn: only the file's default scene is"));
    }
    for (at, camera) in list(&root, "cameras").iter().enumerate() {
        let name = camera["name"].as_str().unwrap_or("unnamed");
        out.push(format!("camera {at} ({name}) is not read: the game's own camera draws the model"));
    }
    for (at, light) in list(&root["extensions"]["KHR_lights_punctual"], "lights").iter().enumerate() {
        let name = light["name"].as_str().unwrap_or("unnamed");
        out.push(format!(
            "light {at} ({name}) is not read: it lights nothing; give the scene a Light in its place"
        ));
    }
    out
}

/// What of a file's shapes and of its second joints does not read: the model is drawn without.
fn unread(root: &Value, file: &[u8], beside: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Vec<String> {
    let primitives = |mesh| list(mesh, "primitives").iter().enumerate();
    let more = |part: &Value| part["targets"].is_array() || !part["attributes"]["JOINTS_1"].is_null();
    if !list(root, "meshes").iter().any(|mesh| primitives(mesh).any(|(_, part)| more(part))) {
        return Vec::new();
    }
    let Ok((root, buffers)) = crate::gltf::open(file, beside) else { return Vec::new() };
    let names = crate::targets::names(&root);
    let mut out: Vec<String> = names.lost().into_iter().collect();
    for (at, mesh) in list(&root, "meshes").iter().enumerate() {
        let name = mesh["name"].as_str().map_or_else(|| format!("{at}"), str::to_owned);
        for (at, part) in primitives(mesh).filter(|(_, part)| more(part)) {
            let attributes = &part["attributes"];
            let corners = attributes["POSITION"].as_u64().map(|at| &root["accessors"][at as usize]["count"]);
            let corners = corners.and_then(Value::as_u64).unwrap_or(0) as usize;
            let mut lost = crate::targets::read(&root, &buffers, part, corners).1;
            lost.extend(crate::held::held(&root, &buffers, attributes, corners).ok().and_then(|held| held.1));
            out.extend(lost.into_iter().map(|lost| format!("mesh \"{name}\" part {at}: {lost}")));
        }
    }
    out.extend(crate::rig::lost(&root, &buffers, &names));
    out
}

#[cfg(test)]
mod tests {
    fn model_omissions(file: &[u8]) -> Vec<String> {
        super::model_omissions(file, &|_| Err("no files beside".to_owned()))
    }

    #[test]
    fn losses_name_the_material_slot_uv_camera_and_light() {
        let source = br#"{"materials":[{"name":"velvet","extensions":{
            "KHR_materials_transmission":{},"KHR_materials_sheen":{},
            "KHR_materials_clearcoat":{},"KHR_materials_volume":{},
            "KHR_materials_emissive_strength":{}},
            "normalTexture":{"index":0,"texCoord":1,"extensions":{"KHR_texture_transform":{}}}}],
            "meshes":[{"primitives":[{"attributes":{"TEXCOORD_1":0,"TEXCOORD_2":0}}]}],
            "cameras":[{"name":"view"}],"extensions":{"KHR_lights_punctual":{"lights":[{"name":"lamp"}]}}}"#;
        let out = model_omissions(source);
        assert_eq!(out.len(), 9, "{out:?}");
        for name in [
            "transmission",
            "sheen",
            "clearcoat",
            "volume",
            "normalTexture's own KHR_texture_transform",
            "normalTexture reads TEXCOORD_1",
            "part 0: the attribute TEXCOORD_2",
            "camera 0 (view)",
            "light 0 (lamp)",
        ] {
            assert!(out.iter().any(|line| line.contains(name)), "{name}: {out:?}");
        }
        assert!(model_omissions(br#"{"materials":[{"pbrMetallicRoughness":{"baseColorTexture":{"extensions":{"KHR_texture_transform":{"offset":[1,0]}}}}}]}"#).is_empty());
    }

    #[test]
    fn what_the_cook_drops_from_meshes_nodes_and_scenes_is_said_too() {
        let source = br#"{"scene":0,"scenes":[{"nodes":[0]},{"name":"spare"}],
            "nodes":[{"name":"crowd","mesh":0,"extensions":{"EXT_mesh_gpu_instancing":{}}}],
            "meshes":[{"name":"face","primitives":[
                {"attributes":{"POSITION":0,"COLOR_0":1,"COLOR_1":2,"JOINTS_1":3,"JOINTS_2":3,"_SEED":4},"targets":[{"POSITION":5}]},
                {"attributes":{"POSITION":0},"mode":1}]}]}"#;
        let out = model_omissions(source);
        for said in [
            "mesh \"face\" part 0: the attribute COLOR_1",
            "mesh \"face\" part 0: the attribute JOINTS_2",
            "mesh \"face\" part 1: lines (mode 1)",
            "node \"crowd\": EXT_mesh_gpu_instancing",
            "scene 1 (spare) is not drawn",
        ] {
            assert!(out.iter().any(|line| line.starts_with(said)), "{said}: {out:?}");
        }
        assert_eq!(
            out.len(),
            5,
            "COLOR_0, eight joints, morph targets and an application's own attribute are read: {out:?}"
        );
    }
}
