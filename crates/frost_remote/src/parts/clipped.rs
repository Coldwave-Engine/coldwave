//! What `frost check` says of the clips a scene plays: a `Pose` that plays a name neither its
//! model nor the project's `[poses]` blends know shows the rest, or what it lies over, without a
//! word; and of more shapes than are drawn at once, those that weigh least are left out.

use frost_core::World;

use super::Painter;

impl Painter {
    /// `W0473` for each name a `Pose` of the world plays that its model has no clip and no face
    /// of, with the nearest it has.
    pub(crate) fn unknown_clips(&self, world: &World) -> Vec<String> {
        let (Some(pose), Some(mesh)) = (world.component(frost_core::POSE), world.component("Mesh")) else {
            return Vec::new();
        };
        let (Some(clips), Some(files)) = (world.column_str(pose, "clip"), world.column_str(mesh, "file"))
        else {
            return Vec::new();
        };
        let mut out: Vec<String> = Vec::new();
        for entity in world.entities(pose) {
            let Some(clip) = world.row(entity, pose).map(|row| clips[row].as_str()) else { continue };
            // A layer's clip is of the thing it is laid over.
            let drawn = crate::bones::over(world, entity).unwrap_or(entity);
            let Some(file) = world.row(drawn, mesh).map(|row| files[row].as_str()) else { continue };
            let rig = self.rigged.iter().find(|rigged| rigged.name == file).and_then(|r| r.rig.as_deref());
            let Some(rig) = rig.filter(|_| !clip.is_empty()) else { continue };
            let has = rig.clips.iter().map(|clip| clip.name.as_str());
            let names: Vec<&str> = has.chain(self.blends.iter().map(|blend| blend.name.as_str())).collect();
            if names.contains(&clip) {
                continue;
            }
            // Faces and clips of a body are asked for apart: a list of the one is short.
            let faces = clip.starts_with("face.");
            let kind = if faces { "face" } else { "clip" };
            let like: Vec<&str> =
                names.iter().copied().filter(|name| name.starts_with("face.") == faces).collect();
            let list = if like.is_empty() { "none".to_owned() } else { like.join(", ") };
            let said = format!(
                "W0473 {file}: a Pose plays {clip}, and the model has no {kind} of that name, so nothing is played.{} Its {kind}s: {list}.",
                frost_core::meant::did_you_mean(clip, names)
            );
            if !out.contains(&said) {
                out.push(said);
            }
        }
        out
    }

    /// `W0475` for each thing whose `Pose` and the `Layer`s over it, as the scene has them,
    /// weigh more shapes of its model together than are drawn at once
    /// (`frost_gfx::shapes_shown`).
    pub(crate) fn crowded_faces(&self, world: &World) -> Vec<String> {
        let Some((pose, clips)) =
            world.component(frost_core::POSE).and_then(|pose| Some((pose, world.column_str(pose, "clip")?)))
        else {
            return Vec::new();
        };
        let layer = world.component(frost_core::LAYER);
        // Each thing with what it plays: its own clip and its layers', but those let go.
        let mut played: std::collections::BTreeMap<u32, (frost_core::Entity, Vec<&str>)> = Default::default();
        for entity in world.entities(pose) {
            let off = layer
                .is_some_and(|layer| world.get(entity, layer, "weight") == Ok(frost_core::Value::F32(0.0)));
            let Some(row) = world.row(entity, pose).filter(|_| !off) else { continue };
            let drawn = crate::bones::over(world, entity).unwrap_or(entity);
            let plays = &mut played.entry(drawn.index()).or_insert((drawn, Vec::new())).1;
            // Its own first.
            plays.insert(if drawn == entity { 0 } else { plays.len() }, &clips[row]);
        }
        let mut out: Vec<String> = Vec::new();
        for (drawn, clips) in played.into_values() {
            let Some(rig) = super::posing::rig_of(&self.rigged, world, drawn) else { continue };
            if rig.shapes.len() <= frost_gfx::SHAPES_AT_ONCE {
                continue;
            }
            let mut shapes = std::collections::BTreeSet::new();
            for clip in &clips {
                // A blend plays its clips together.
                let blend = self.blends.iter().find(|blend| blend.name == *clip);
                let of = |name: &str| rig.clips.iter().find(|clip| clip.name == name);
                match blend {
                    Some(blend) => shapes.extend(
                        blend.clips.iter().filter_map(|(name, _)| of(name)).flat_map(|clip| clip.fullest()),
                    ),
                    None => shapes.extend(of(clip).into_iter().flat_map(|clip| clip.fullest())),
                }
            }
            if shapes.len() > frost_gfx::SHAPES_AT_ONCE {
                let said = format!(
                    "W0475 {}: {} weigh {} shapes of its model at once, and the {} that weigh most are drawn. Play fewer of them together, or make one shape of some that always go together.",
                    world.name_of(drawn).unwrap_or("a thing"),
                    clips.join(", "),
                    shapes.len(),
                    frost_gfx::SHAPES_AT_ONCE
                );
                if !out.contains(&said) {
                    out.push(said);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    /// What a game whose scene is Mia and `more` is warned of with `code`.
    fn warned(code: &str, more: &str) -> Vec<String> {
        let mia = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/smiles/art/mia.glb");
        let scene = format!("[mia]\nTransform = {{}}\nMesh = {{ file = 'mia.glb' }}\n{more}");
        let files = vec![
            ("game.toml".to_owned(), b"space = '3d'\nscene = 'scene.toml'\n".to_vec()),
            ("scene.toml".to_owned(), scene.into_bytes()),
            ("mia.glb".to_owned(), std::fs::read(mia).unwrap()),
        ];
        let session = crate::Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
        let found = session.problems();
        assert!(!found.iter().any(|problem| problem.error), "{found:?}");
        let found = found.into_iter().filter(|problem| problem.code == code);
        found.map(|problem| problem.message).collect()
    }

    /// A face laid over the body is asked of the body's model, and said once however many play it.
    #[test]
    fn a_face_or_a_clip_the_model_has_not_is_warned_of_with_the_nearest_it_has() {
        let none = [] as [String; 0];
        let layer = |name: &str, clip: &str| {
            format!("[{name}]\nLayer = {{ of = 'mia', additive = true }}\nPose = {{ clip = '{clip}' }}\n")
        };
        assert_eq!(warned("W0473", &layer("mood", "face.smile")), none);
        assert_eq!(warned("W0473", "Pose = {}\n"), none, "nothing is asked for");
        let found = warned("W0473", &(layer("mood", "face.smlie") + &layer("again", "face.smlie")));
        assert_eq!(found.len(), 1, "{found:?}");
        for part in [
            "mia.glb: a Pose plays face.smlie",
            "no face of that name",
            "Did you mean \"face.smile\"?",
            "Its faces: ",
        ] {
            assert!(found[0].contains(part), "{part}: {found:?}");
        }
        let found = warned("W0473", "Pose = { clip = 'wlak' }\n");
        assert!(
            found.len() == 1 && found[0].contains("no clip of that name") && !found[0].contains("face."),
            "{found:?}"
        );
    }

    /// Three faces laid over each other are more than a body is drawn with; two are not, nor is
    /// a third that is let go.
    #[test]
    fn faces_that_weigh_more_shapes_than_are_drawn_are_warned_of() {
        let said = |third: &str| {
            let two = "Pose = { clip = 'face.happy' }\n\
                 [awe]\nLayer = { of = 'mia', additive = true }\nPose = { clip = 'face.surprised' }\n";
            warned("W0475", &format!("{two}{third}"))
        };
        assert_eq!(said(""), [] as [String; 0]);
        let says = |weight: &str| {
            said(&format!(
                "[says]\nLayer = {{ of = 'mia', additive = true{weight} }}\nPose = {{ clip = 'face.aa' }}\n"
            ))
        };
        assert_eq!(says(", weight = 0"), [] as [String; 0]);
        let found = says("");
        assert!(
            found.len() == 1 && found[0].contains("mia: face.happy, face.surprised, face.aa weigh 14 shapes"),
            "{found:?}"
        );
    }
}
