//! A model's faces: what `smile`, `blink` and `aa` are on it, each a short clip, `face.smile`,
//! from the rest to all of it, so a face is played, mixed, added and faded as any clip is
//! (`Pose`, `Layer`) and a player knows of nothing new. The cook makes them, from the first of
//! these that says a name:
//!
//! 1. the model's rig file, over its shapes and its joints both (`file.rs`):
//!    `[faces.smile]`, `shapes = { mouthSmileLeft = 1 }`, `bones.jaw = { turn = { x = 4 } }`;
//! 2. the file's own VRM 1.0 expressions;
//! 3. [`KNOWN`], for a model whose shapes have the 52 names face capture gives them;
//! 4. each shape, a face by its own name.

use super::{Channel, Clip, How, Local, Rig, WEIGHT};
use crate::gltf::list;
use crate::RIG_REFUSED as REFUSED;

/// How the clip of a face is called: this, then its name.
pub const FACE: &str = "face.";

/// How long a face takes from the rest to all of it, in seconds: how fast one comes that is
/// played as it is.
const SECONDS: f32 = 0.2;

/// One face as it is said: the shapes it weighs and the joints it moves.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Face {
    pub(crate) name: String,
    pub(crate) shapes: Vec<(String, f32)>,
    pub(crate) bones: Vec<Bone>,
}

/// What a face does to one joint, from its rest and along the model's own axes (x to its left,
/// y up, z to its front), so that the same words do the same to every head: a turn in
/// degrees, about y, then x, then z, and a move in the model's metres.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Bone {
    pub(crate) joint: String,
    pub(crate) turn: [f32; 3],
    pub(crate) step: [f32; 3],
}

/// The faces a model has whose shapes are named as face capture names them (`jawOpen`,
/// `mouthSmileLeft`, … 52 of them), by VRM's names where it has one. `*` stands for both
/// sides. A face is there when its first shape is. One that weighs a shape 0 lets it go, as far
/// as it is played over another ([`Rig::toward`]): wide eyes shut whole.
const KNOWN: [(&str, &[(&str, f32)]); 19] = [
    ("smile", &[("mouthSmile*", 0.9), ("cheekSquint*", 0.4)]),
    ("happy", &[("mouthSmile*", 0.8), ("cheekSquint*", 0.6), ("eyeSquint*", 0.4), ("jawOpen", 0.08)]),
    ("angry", &[("browDown*", 0.9), ("noseSneer*", 0.4), ("mouthPress*", 0.4), ("eyeSquint*", 0.3)]),
    ("sad", &[("mouthFrown*", 0.7), ("browInnerUp", 0.8), ("mouthShrugLower", 0.3), ("eyeSquint*", 0.2)]),
    ("relaxed", &[("mouthSmile*", 0.3), ("eyeBlink*", 0.25)]),
    ("surprised", &[("browOuterUp*", 0.8), ("browInnerUp", 0.8), ("eyeWide*", 0.7), ("jawOpen", 0.35)]),
    ("aa", &[("jawOpen", 0.6), ("mouthLowerDown*", 0.2)]),
    ("ih", &[("mouthStretch*", 0.4), ("jawOpen", 0.2), ("mouthUpperUp*", 0.2)]),
    ("ou", &[("mouthPucker", 0.8), ("jawOpen", 0.12)]),
    ("ee", &[("mouthStretch*", 0.6), ("mouthSmile*", 0.25), ("jawOpen", 0.12), ("mouthUpperUp*", 0.2)]),
    ("oh", &[("mouthFunnel", 0.7), ("jawOpen", 0.3)]),
    ("blink", &[("eyeBlink*", 1.0), ("eyeWide*", 0.0)]),
    ("blinkLeft", &[("eyeBlinkLeft", 1.0), ("eyeWideLeft", 0.0)]),
    ("blinkRight", &[("eyeBlinkRight", 1.0), ("eyeWideRight", 0.0)]),
    ("lookUp", &[("eyeLookUp*", 1.0)]),
    ("lookDown", &[("eyeLookDown*", 1.0)]),
    ("lookLeft", &[("eyeLookOutLeft", 1.0), ("eyeLookInRight", 1.0)]),
    ("lookRight", &[("eyeLookOutRight", 1.0), ("eyeLookInLeft", 1.0)]),
    ("neutral", &[]),
];

/// A shape's name as [`KNOWN`] has it: letters alone, small, `_L` and `_R` said whole.
fn plain(name: &str) -> String {
    let sided = name.strip_suffix("_L").map(|name| format!("{name}Left"));
    let sided = sided.or_else(|| name.strip_suffix("_R").map(|name| format!("{name}Right")));
    let name = sided.unwrap_or_else(|| name.to_owned());
    name.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
}

/// The faces [`KNOWN`] gives a model with the shapes `shapes`.
fn known(shapes: &[super::Shape]) -> Vec<Face> {
    let named = |wanted: &str| {
        let wanted = plain(wanted);
        shapes.iter().find(|shape| plain(&shape.name) == wanted).map(|shape| shape.name.clone())
    };
    let sides = |wanted: &str| match wanted.strip_suffix('*') {
        Some(both) => vec![format!("{both}Left"), format!("{both}Right")],
        None => vec![wanted.to_owned()],
    };
    let face = |(name, parts): &(&str, &[(&str, f32)])| {
        let found = |(wanted, weight): &(&str, f32)| {
            sides(wanted).iter().filter_map(|one| Some((named(one)?, *weight))).collect::<Vec<_>>()
        };
        let first = parts.first().is_some_and(|first| !found(first).is_empty());
        first.then(|| Face {
            name: (*name).to_owned(),
            shapes: parts.iter().flat_map(found).collect(),
            bones: Vec::new(),
        })
    };
    KNOWN.iter().filter_map(face).collect()
}

/// The expressions of the VRM 1.0 file `root`, by what they do to its shapes.
pub(crate) fn vrm(root: &serde_json::Value, names: &crate::targets::Names) -> Vec<Face> {
    let said = &root["extensions"]["VRMC_vrm"]["expressions"];
    let every =
        ["preset", "custom"].into_iter().flat_map(|kind| said[kind].as_object().into_iter().flatten());
    let face = |(name, said): (&String, &serde_json::Value)| {
        let bound = list(said, "morphTargetBinds").iter().filter_map(|bind| {
            let at = bind["node"].as_u64()? as usize;
            let mesh = list(root, "nodes").get(at)?["mesh"].as_u64()? as usize;
            let shape = names.of(mesh, Some(at)).get(bind["index"].as_u64()? as usize)?;
            let weight = bind["weight"].as_f64().unwrap_or(1.0) as f32;
            Some((&names.shapes.get(*shape as usize)?.0, weight))
        });
        // Said for the face, the lashes and the teeth, a shape is weighed once.
        let mut shapes: Vec<(String, f32)> = Vec::new();
        for (shape, weight) in bound {
            if !shapes.iter().any(|(known, _)| known == shape) {
                shapes.push((shape.clone(), weight));
            }
        }
        Face { name: name.clone(), shapes, bones: Vec::new() }
    };
    every.map(face).filter(|face| !face.shapes.is_empty()).collect()
}

/// Gives `rig` the clip of every face it has: those its rig file `file` says, then the file's
/// own, `given`, then those its shapes' names tell; what each shape weighs at `rest` (0 for one
/// left out) is in the model's corners already.
pub(super) fn give(
    rig: &mut Rig,
    (given, rest): (&[Face], &[f32]),
    (file, said): (&str, &[Face]),
) -> Result<(), String> {
    for face in said {
        for (shape, _) in &face.shapes {
            if !rig.shapes.iter().any(|known| known.name == *shape) {
                let has: Vec<&str> = rig.shapes.iter().map(|shape| shape.name.as_str()).collect();
                let has = if has.is_empty() { "none".to_owned() } else { has.join(", ") };
                return Err(format!(
                    "{REFUSED}{file} weighs the shape \"{shape}\" in `faces.{}`, and the model has no shape of that name; its shapes: {has}",
                    face.name
                ));
            }
        }
        for bone in &face.bones {
            let node = rig.nodes.iter().find(|node| node.name == bone.joint);
            let wrong = match node.map(|node| node.rest) {
                Some(Local::Parts { .. }) => continue,
                Some(Local::Matrix(_)) => "is placed by a matrix: export its translation, rotation and scale",
                None => "is no joint of the model",
            };
            let has: Vec<&str> = rig.nodes.iter().map(|node| node.name.as_str()).collect();
            return Err(format!(
                "{REFUSED}{file} moves the joint \"{}\" in `faces.{}`, which {wrong}; its joints: {}",
                bone.joint,
                face.name,
                has.join(", ")
            ));
        }
        let clip = rig.face(face, rest);
        rig.clips.retain(|own| own.name != clip.name);
        rig.clips.push(clip);
    }
    let alone = |shape: &super::Shape| Face {
        name: shape.name.clone(),
        shapes: vec![(shape.name.clone(), 1.0)],
        bones: Vec::new(),
    };
    let own: Vec<Face> = rig.shapes.iter().map(alone).collect();
    for face in given.iter().chain(&known(&rig.shapes)).chain(&own) {
        let clip = rig.face(face, rest);
        if !rig.clips.iter().any(|has| has.name == clip.name) {
            rig.clips.push(clip);
        }
    }
    Ok(())
}

impl Rig {
    /// The clip of `face`, every shape and joint of which the rig has: a shape comes to the
    /// weight it says, from the one in `weighed` its corners have at rest.
    fn face(&self, face: &Face, weighed: &[f32]) -> Clip {
        let mut channels = Vec::new();
        let mut channel = |node: usize, path: u8, values: Vec<f32>| {
            channels.push(Channel { node, path, how: How::Linear, times: vec![0.0, SECONDS], values });
        };
        for (at, shape) in self.shapes.iter().enumerate() {
            let Some((_, weight)) = face.shapes.iter().find(|(name, _)| *name == shape.name) else {
                continue;
            };
            channel(at, WEIGHT, vec![0.0, weight - weighed.get(at).copied().unwrap_or(0.0)]);
        }
        let rest = self.locals(None);
        let (turns, placed) = (self.turns(&rest), self.place(&rest));
        for bone in &face.bones {
            let Some(node) = self.nodes.iter().position(|node| node.name == bone.joint) else { continue };
            let Local::Parts { t, r, .. } = rest[node] else { continue };
            let up = self.nodes[node].parent;
            if bone.turn != [0.0; 3] {
                // The turn in the model, as the joint's parent has it at rest.
                let above = up.map_or([0.0, 0.0, 0.0, 1.0], |up| turns[up]);
                let turn = crate::shape::quaternion(bone.turn.map(f64::from));
                let own = super::retarget::times(&super::retarget::undo(&above), &turn);
                let own = super::retarget::times(&super::retarget::times(&own, &above), &r);
                channel(node, 1, r.into_iter().chain(own).collect());
            }
            if bone.step != [0.0; 3] {
                let back = up.and_then(|up| super::inverse(&placed[up])).unwrap_or(super::IDENTITY);
                let to = |row: usize| (0..3).map(|c| back[c * 4 + row] * bone.step[c]).sum::<f32>() + t[row];
                channel(node, 0, t.into_iter().chain((0..3).map(to)).collect());
            }
        }
        let name = format!("{FACE}{}", face.name);
        Clip { name, seconds: SECONDS, loops: false, channels, travel: None, pace: 1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::super::roles::tests::rig;
    use super::super::Shape;
    use super::*;

    /// A head on a neck that leans, with a jaw and a brow, and shapes by the names given.
    fn head(shapes: &[&str]) -> Rig {
        let mut rig = rig(&[
            ("neck", None, [0.0, 1.5, 0.0]),
            ("jaw", Some(0), [0.0, 0.1, 0.0]),
            ("brow", Some(0), [0.0, 0.2, 0.1]),
        ]);
        if let Local::Parts { r, .. } = &mut rig.nodes[0].rest {
            *r = crate::shape::quaternion([0.0, 90.0, 0.0]);
        }
        rig.shapes = shapes.iter().map(|name| Shape { name: (*name).into(), node: 0 }).collect();
        rig
    }

    fn clip<'a>(rig: &'a Rig, name: &str) -> &'a Clip {
        rig.clips.iter().find(|clip| clip.name == name).unwrap_or_else(|| panic!("{name}"))
    }

    #[test]
    fn a_face_of_bones_turns_and_moves_them_from_rest_along_the_models_axes() {
        let mut rig = head(&[]);
        let bones = vec![
            Bone { joint: "jaw".into(), turn: [10.0, 0.0, 0.0], step: [0.0; 3] },
            Bone { joint: "brow".into(), turn: [0.0; 3], step: [0.0, 0.0, 0.01] },
        ];
        let smile = Face { name: "smile".into(), bones, ..Face::default() };
        give(&mut rig, (&[], &[]), ("a.rig.toml", &[smile])).unwrap();
        let rest = rig.pose(None, 0.0);
        let clip = clip(&rig, "face.smile");
        assert_eq!(rig.pose(Some(clip), 0.0), rest, "none of it is the rest, to the bit");
        let full = rig.pose(Some(clip), clip.seconds);
        // The neck is turned a quarter; the jaw still nods about the model's x and the brow
        // still goes to the model's front.
        let ahead = |m: &[f32; 16]| {
            // What the joint makes of the way that is ahead at rest.
            let undo = super::super::inverse(&rest[1]).unwrap();
            let all = super::super::multiply(m, &undo);
            [all[8], all[9], all[10]]
        };
        let nod = ahead(&full[1]);
        let (sine, cosine) = 10.0f32.to_radians().sin_cos();
        assert!(
            nod[0].abs() < 1e-5 && (nod[1] + sine).abs() < 1e-5 && (nod[2] - cosine).abs() < 1e-5,
            "{nod:?}"
        );
        let moved: Vec<f32> = (12..15).map(|c| full[2][c] - rest[2][c]).collect();
        assert!(
            moved[0].abs() < 1e-6 && moved[1].abs() < 1e-6 && (moved[2] - 0.01).abs() < 1e-6,
            "{moved:?}"
        );
    }

    #[test]
    fn a_rig_file_comes_before_the_files_own_before_the_known_names_before_each_shape() {
        let mut rig = head(&["mouthSmile_L", "mouthSmileRight", "jawOpen", "scar"]);
        let one = |name: &str, shape: &str, weight| Face {
            name: name.into(),
            shapes: vec![(shape.into(), weight)],
            bones: Vec::new(),
        };
        give(
            &mut rig,
            (&[one("aa", "jawOpen", 0.5), one("oh", "jawOpen", 0.4)], &[]),
            ("a.rig.toml", &[one("aa", "scar", 0.3)]),
        )
        .unwrap();
        let shown = |name: &str| rig.posed_mixed(Some((clip(&rig, name), 9.0)), None, 1.0).shapes;
        assert_eq!(shown("face.aa"), [0.0, 0.0, 0.0, 0.3], "the rig file's");
        assert_eq!(shown("face.oh"), [0.0, 0.0, 0.4, 0.0], "the file's own");
        assert_eq!(shown("face.smile"), [0.9, 0.9, 0.0, 0.0], "known by its shapes' names, however written");
        assert_eq!(shown("face.scar"), [0.0, 0.0, 0.0, 1.0], "a shape by its own");
        assert!(!rig.clips.iter().any(|clip| clip.name == "face.blink"), "no lids, no blink");
    }

    /// A lid the file has shut by three tenths comes to all of it, not past it.
    #[test]
    fn a_face_counts_from_what_its_shapes_weigh_at_rest() {
        let mut rig = head(&["eyeBlinkLeft", "eyeBlinkRight", "jawOpen"]);
        let open =
            Face { name: "open".into(), shapes: vec![("eyeBlinkLeft".into(), 0.0)], ..Face::default() };
        give(&mut rig, (&[], &[0.3, 0.0, 1.0]), ("a.rig.toml", &[open])).unwrap();
        let more = |name: &str| rig.posed_mixed(Some((clip(&rig, name), 9.0)), None, 1.0).shapes;
        assert_eq!(more("face.blink"), [0.7, 1.0, 0.0]);
        assert_eq!(more("face.eyeBlinkLeft"), [0.7, 0.0, 0.0]);
        assert_eq!(more("face.open"), [-0.3, 0.0, 0.0]);
        assert_eq!(more("face.jawOpen"), [0.0; 3], "it is open already");
    }

    #[test]
    fn a_face_that_names_what_the_model_has_not_is_refused_with_what_it_has() {
        let mut rig = head(&["jawOpen"]);
        let shape = Face { name: "aa".into(), shapes: vec![("jawOpne".into(), 1.0)], ..Face::default() };
        assert_eq!(
            give(&mut rig, (&[], &[]), ("a.rig.toml", &[shape])).unwrap_err(),
            "the rig file a.rig.toml weighs the shape \"jawOpne\" in `faces.aa`, and the model has no shape of that name; its shapes: jawOpen"
        );
        let bone = Face {
            name: "aa".into(),
            bones: vec![Bone { joint: "chin".into(), ..Bone::default() }],
            ..Face::default()
        };
        assert_eq!(
            give(&mut rig, (&[], &[]), ("a.rig.toml", &[bone])).unwrap_err(),
            "the rig file a.rig.toml moves the joint \"chin\" in `faces.aa`, which is no joint of the model; its joints: neck, jaw, brow"
        );
    }

    #[test]
    fn a_blink_shuts_an_eye_a_smile_narrows_and_no_more() {
        let mut rig = head(&["eyeBlinkLeft", "eyeBlinkRight"]);
        give(&mut rig, (&[], &[]), ("", &[])).unwrap();
        let mut base = rig.locals_mixed(&[(clip(&rig, "face.blinkLeft"), 0.1, 1.0)]);
        rig.toward(&mut base, clip(&rig, "face.blink"), 1.0);
        assert_eq!(rig.weights(&base), [1.0, 1.0]);
        let mut half = rig.locals_mixed(&[]);
        rig.toward(&mut half, clip(&rig, "face.blink"), 0.5);
        assert_eq!(rig.weights(&half), [0.5, 0.5]);
    }

    /// Lids that a surprise holds wide would shut only part of the way.
    #[test]
    fn a_blink_shuts_eyes_that_are_wide() {
        let mut rig = head(&["eyeBlinkLeft", "eyeWideLeft", "browInnerUp", "browOuterUpLeft"]);
        give(&mut rig, (&[], &[]), ("", &[])).unwrap();
        let mut base = rig.locals_mixed(&[(clip(&rig, "face.surprised"), 9.0, 1.0)]);
        assert_eq!(rig.weights(&base), [0.0, 0.7, 0.8, 0.8]);
        rig.toward(&mut base, clip(&rig, "face.blink"), 1.0);
        assert_eq!(rig.weights(&base), [1.0, 0.0, 0.8, 0.8]);
    }
}
