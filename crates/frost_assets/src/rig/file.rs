//! A model's rig file: `NAME.rig.toml` beside `NAME.glb` or `NAME.gltf`, which says whose
//! clips the model plays and, where the guess is wrong, which of its joints is what.
//!
//! ```toml
//! clips = "library.glb"        # every clip of that model, fitted to this one's skeleton
//! rig = "people.rig.toml"      # a description several models share, read first
//! family = "humanoid"          # or "quadruped": which limbs stand on the ground
//! hands = true                 # also put the hands where the clip's are
//! hips = "pelvis"              # a role: the joint's name, or "" for none
//! spine = ["spine_01", "spine_02"]
//!
//! [faces.smile]                # what a smile is on this model: the clip `face.smile`
//! shapes = { mouthSmileLeft = 1, mouthSmileRight = 1 }   # how much of each shape
//! bones.jaw = { turn = { x = 4 } }       # from rest, in degrees about the model's axes
//! bones.brow_l = { move = { y = 0.004 } }  # from rest, in metres along them
//! ```
//!
//! Every path is from the folder of the file that says it. A role left out is guessed
//! ([`super::roles`]). The model keeps a clip of its own over one of the library's of the
//! same name. The library may have a rig file of its own, for its roles; its `clips` is
//! not followed. The cook reads all of it ([`files`] is what its key holds), so the cooked
//! model has the clips as its own and a player knows of none of this.

use toml::de::{DeTable, DeValue};

use super::faces::{self, Bone, Face};
use super::roles::{Family, Roles, FINGERS};
use super::Rig;

use crate::RIG_REFUSED as REFUSED;

use super::RIG_FILE as END;

/// The keys of a rig file that are not roles.
pub const KEYS: [&str; 5] = ["clips", "rig", "family", "hands", "faces"];

/// The roles a rig file can say, by their keys.
pub fn roles() -> Vec<String> {
    let mut out: Vec<String> = ["root", "hips", "head", "spine", "neck", "tail"].map(str::to_owned).into();
    for side in ["left", "right"] {
        let parts = ["shoulder", "upper_arm", "lower_arm", "hand", "upper_leg", "lower_leg", "foot", "toes"];
        out.extend(parts.iter().chain(&FINGERS).map(|part| format!("{side}_{part}")));
    }
    out
}

/// The rig file of the model `model`, by its name from the model's folder.
pub fn beside_name(model: &str) -> Option<String> {
    let name = model.rsplit(['/', '\\']).next()?;
    // A shape's is `NAME.rig.toml` beside `NAME.shape.toml`.
    let name = if crate::is_shape(name) { &name[..name.len() - ".toml".len()] } else { name };
    let (stem, _) = name.rsplit_once('.')?;
    Some(format!("{stem}{END}"))
}

/// The folder of `path`, with its `/`, or nothing.
fn folder(path: &str) -> &str {
    path.rfind('/').map_or("", |at| &path[..=at])
}

/// What one rig file says.
#[derive(Clone, Debug, Default, PartialEq)]
struct Said {
    clips: Option<String>,
    rig: Option<String>,
    family: Option<Family>,
    hands: Option<bool>,
    /// Each role said, with its joints' names (none: the role has no joint).
    roles: Vec<(String, Vec<String>)>,
    /// What each face it says is.
    faces: Vec<Face>,
}

/// What is wrong with a `faces` that is not one.
const FACES: &str = "has a `faces` that is not a table of faces: write `[faces.smile]`, and under it `shapes = { NAME = 1 }` or `bones.JOINT = { turn = { x = 4 } }`";

/// The entries of a table, or None for what is none.
fn entries<'a, 'i>(
    value: &'a toml::Spanned<DeValue<'i>>,
) -> Option<impl Iterator<Item = (&'a str, &'a toml::Spanned<DeValue<'i>>)>> {
    let table = value.get_ref().as_table()?;
    Some(table.iter().map(|(key, value)| (key.get_ref().as_ref(), value)))
}

fn number(value: &DeValue<'_>) -> Option<f32> {
    let text = match value {
        DeValue::Integer(x) => x.as_str(),
        DeValue::Float(x) => x.as_str(),
        _ => return None,
    };
    text.replace('_', "").parse().ok().filter(|x: &f32| x.is_finite())
}

/// What `[faces.NAME]` says of the face `name`.
fn face_said(name: &str, value: &toml::Spanned<DeValue<'_>>) -> Result<Face, String> {
    let mut face = Face { name: name.to_owned(), ..Face::default() };
    for (key, value) in entries(value).ok_or(FACES)? {
        let table = entries(value)
            .ok_or_else(|| format!("has a `faces.{name}.{key}` that is not a table: {{ NAME = ... }}"))?;
        match key {
            "shapes" => {
                for (shape, weight) in table {
                    let weight = number(weight.get_ref()).ok_or_else(|| {
                        format!(
                            "has a `faces.{name}.shapes.{shape}` that is not a number: 1 is all of the shape"
                        )
                    })?;
                    face.shapes.push((shape.to_owned(), weight));
                }
            }
            "bones" => {
                for (joint, value) in table {
                    face.bones.push(bone_said(&format!("faces.{name}.bones.{joint}"), joint, value)?);
                }
            }
            other => {
                return Err(format!("has `faces.{name}.{other}`, which a face does not: shapes or bones"))
            }
        }
    }
    Ok(face)
}

/// What a face does to `joint`, said at `path`.
fn bone_said(path: &str, joint: &str, value: &toml::Spanned<DeValue<'_>>) -> Result<Bone, String> {
    let how = || {
        format!("has a `{path}` that is not `{{ turn = {{ x = 4 }} }}` (degrees) or `{{ move = {{ y = 0.004 }} }}` (metres), of x, y and z")
    };
    let mut bone = Bone { joint: joint.to_owned(), ..Bone::default() };
    for (key, value) in entries(value).ok_or_else(how)? {
        let numbers = match key {
            "turn" => &mut bone.turn,
            "move" => &mut bone.step,
            _ => return Err(how()),
        };
        for (axis, value) in entries(value).ok_or_else(how)? {
            let axis = ["x", "y", "z"].iter().position(|known| *known == axis).ok_or_else(how)?;
            numbers[axis] = number(value.get_ref()).ok_or_else(how)?;
        }
    }
    Ok(bone)
}

impl Said {
    /// What the file `name` says, its paths from the model's folder.
    fn read(name: &str, source: &[u8]) -> Result<Said, String> {
        let wrong = |what: String| format!("{REFUSED}{name} {what}");
        let text = std::str::from_utf8(source).map_err(|_| wrong("is not UTF-8 text".to_owned()))?;
        let table =
            DeTable::parse(text).map_err(|error| wrong(format!("is not TOML: {}", error.message())))?;
        let known = roles();
        let mut said = Said::default();
        for (key, value) in table.get_ref().iter() {
            let key = key.get_ref().as_ref();
            let text = |what: &str| match value.get_ref() {
                DeValue::String(text) => Ok(text.to_string()),
                _ => Err(wrong(format!("has a `{key}` that is not {what} in quotes"))),
            };
            match key {
                "clips" => said.clips = Some(format!("{}{}", folder(name), text("a model's file")?)),
                "rig" => said.rig = Some(format!("{}{}", folder(name), text("a rig file's name")?)),
                "family" => {
                    let family = text("\"humanoid\" or \"quadruped\"")?;
                    said.family = Some(match family.as_str() {
                        "humanoid" => Family::Humanoid,
                        "quadruped" => Family::Quadruped,
                        other => {
                            return Err(wrong(format!(
                                "has the family \"{other}\": a family is \"humanoid\" or \"quadruped\""
                            )))
                        }
                    });
                }
                "hands" => match value.get_ref() {
                    DeValue::Boolean(hands) => said.hands = Some(*hands),
                    _ => return Err(wrong("has a `hands` that is not true or false".to_owned())),
                },
                "faces" => {
                    for (name, face) in entries(value).ok_or_else(|| wrong(FACES.to_owned()))? {
                        said.faces.push(face_said(name, face).map_err(wrong)?);
                    }
                }
                role if known.iter().any(|known| known == role) => {
                    let one = !["spine", "neck", "tail"].contains(&role)
                        && !FINGERS.iter().any(|finger| role.ends_with(finger));
                    let joints = match value.get_ref() {
                        DeValue::String(joint) if joint.is_empty() => Some(Vec::new()),
                        DeValue::String(joint) => Some(vec![joint.to_string()]),
                        DeValue::Array(list) if !one => list
                            .iter()
                            .map(|item| match item.get_ref() {
                                DeValue::String(joint) => Some(joint.to_string()),
                                _ => None,
                            })
                            .collect(),
                        _ => None,
                    };
                    let what = if one { "a joint's name" } else { "a joint's name or a list of them" };
                    let joints = joints.ok_or_else(|| wrong(format!("has a `{key}` that is not {what}")))?;
                    said.roles.push((role.to_owned(), joints));
                }
                other => {
                    return Err(wrong(format!(
                        "has `{other}`, which a rig file does not: {}, or a role ({})",
                        KEYS.join(", "),
                        known.join(", ")
                    )))
                }
            }
        }
        Ok(said)
    }

    /// This over what a shared file says: each key of its own wins.
    fn over(mut self, shared: Said) -> Said {
        self.clips = self.clips.or(shared.clips);
        self.family = self.family.or(shared.family);
        self.hands = self.hands.or(shared.hands);
        for (role, joints) in shared.roles {
            if !self.roles.iter().any(|(own, _)| *own == role) {
                self.roles.push((role, joints));
            }
        }
        for face in shared.faces {
            if !self.faces.iter().any(|own| own.name == face.name) {
                self.faces.push(face);
            }
        }
        self
    }

    /// The roles of `rig`: the guess, with what this says over it. `name` is the file that
    /// said it, for the refusal of a joint the model has not.
    fn roles_of(&self, name: &str, rig: &Rig) -> Result<Roles, String> {
        let mut set: Vec<(&str, Vec<usize>)> = Vec::new();
        for (role, joints) in &self.roles {
            let mut nodes = Vec::new();
            for joint in joints {
                let at = rig.nodes.iter().position(|node| node.name == *joint).ok_or_else(|| {
                    let near = rig.roles().said(rig);
                    format!(
                        "{REFUSED}{name} says `{role}` is \"{joint}\", and the model has no joint of that name. Its joints by role, as guessed:\n{near}"
                    )
                })?;
                nodes.push(at);
            }
            set.push((role, nodes));
        }
        Ok(rig.roles_with(&|roles: &mut Roles| {
            for (role, nodes) in &set {
                roles.set(role, nodes);
            }
            if let Some(family) = self.family {
                roles.family = family;
            }
        }))
    }
}

/// What a model's rig file comes to, with every file read for it.
struct Plan {
    /// The files read, by their names from the model's folder.
    files: Vec<String>,
    /// The model's rig file's name, and what it says with the file it shares.
    name: String,
    own: Said,
    /// The library's rig file's name and what it says, when it has one.
    theirs: Option<(String, Said)>,
}

/// One rig file with the one it shares, read by `beside`. None when there is no such file.
fn told(
    name: &str,
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    files: &mut Vec<String>,
) -> Result<Option<Said>, String> {
    let Ok(source) = beside(name) else { return Ok(None) };
    files.push(name.to_owned());
    let said = Said::read(name, &source)?;
    let Some(shared) = said.rig.clone() else { return Ok(Some(said)) };
    let source = beside(&shared)
        .map_err(|reason| format!("{REFUSED}{name} shares \"{shared}\", which cannot be read ({reason})"))?;
    files.push(shared.clone());
    Ok(Some(said.over(Said::read(&shared, &source)?)))
}

fn plan(model: &str, beside: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Result<Option<Plan>, String> {
    let Some(name) = beside_name(model) else { return Ok(None) };
    let mut files = Vec::new();
    let Some(own) = told(&name, beside, &mut files)? else { return Ok(None) };
    let mut theirs = None;
    if let Some(library) = &own.clips {
        files.push(library.clone());
        if library.to_ascii_lowercase().ends_with(".gltf") {
            let source = beside(library).map_err(|reason| unread(&name, library, &reason))?;
            let near = folder(library);
            files.extend(crate::gltf::buffer_files(&source).into_iter().map(|uri| format!("{near}{uri}")));
        }
        let stem = library.rsplit_once('.').map_or(library.as_str(), |(stem, _)| stem);
        let their_name = format!("{stem}{END}");
        theirs = told(&their_name, beside, &mut files)?.map(|said| (their_name, said));
    }
    Ok(Some(Plan { files, name, own, theirs }))
}

fn unread(name: &str, library: &str, reason: &str) -> String {
    format!("{REFUSED}{name} takes its clips from \"{library}\", which cannot be read ({reason})")
}

/// Every file the cook of the model `model` reads for its rig, by its name from the model's
/// folder: its rig file, the one that shares, the library with its buffers and its rig
/// file. None of them when the model has no rig file.
pub fn files(model: &str, beside: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Result<Vec<String>, String> {
    Ok(plan(model, beside)?.map_or_else(Vec::new, |plan| plan.files))
}

/// What a model's rig file comes to: for `frost check` and `frost cook` to say.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    /// The rig file, by its name from the model's folder.
    pub file: String,
    /// The library the clips are from, by its name from the model's folder.
    pub library: String,
    /// The library's clips the model takes, by name: each but those it has one of its own of.
    pub clips: Vec<String>,
    /// The model's roles, as a rig file would say them ([`Roles::said`]).
    pub roles: String,
    /// The library's, the same way.
    pub library_roles: String,
    /// The roles the library has a joint for and the model none: what its clips move and
    /// the model does not follow.
    pub lacks: Vec<String>,
}

/// The two rigs' roles, the library's rig and whether the hands are put too.
type Both = (Roles, Rig, Roles, bool);

/// What the rig file of the model `model`, whose rig is `rig`, asks for. None when it has
/// no rig file, or one that asks for no clips.
fn asked(
    model: &str,
    rig: &Rig,
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Option<(Fitted, Both)>, String> {
    let Some(plan) = plan(model, beside)? else { return Ok(None) };
    let name = &plan.name;
    let roles = plan.own.roles_of(name, rig)?;
    let Some(library) = &plan.own.clips else { return Ok(None) };
    let source = beside(library).map_err(|reason| unread(name, library, &reason))?;
    let near = folder(library).to_owned();
    let theirs = super::read(&source, &|uri: &str| beside(&format!("{near}{uri}")))
        .map_err(|reason| unread(name, library, &reason))?;
    if theirs.clips.is_empty() {
        return Err(format!("{REFUSED}{name} takes its clips from \"{library}\", which has none"));
    }
    let their_roles = match &plan.theirs {
        Some((their_name, said)) => said.roles_of(their_name, &theirs)?,
        None => theirs.roles(),
    };
    for (which, has, of) in [("this model", &roles, rig), ("that model", &their_roles, &theirs)] {
        if has.hips.is_none() {
            return Err(format!(
                "{REFUSED}{name} takes its clips from \"{library}\", and {which}'s hips are not known: say `hips = \"JOINT\"` in its rig file. Its joints by role, as guessed:\n{}",
                has.said(of)
            ));
        }
    }
    let own = |clip: &&super::Clip| !rig.clips.iter().any(|own| own.name == clip.name);
    let fitted = Fitted {
        file: name.clone(),
        library: library.clone(),
        clips: theirs.clips.iter().filter(own).map(|clip| clip.name.clone()).collect(),
        roles: roles.said(rig),
        library_roles: their_roles.said(&theirs),
        lacks: roles.lacks(&their_roles),
    };
    let hands = plan.own.hands.unwrap_or(false);
    Ok(Some((fitted, (roles, theirs, their_roles, hands))))
}

/// What the rig file beside the model `model` (the glTF file `source`) comes to, without
/// fitting a clip: whose clips, the model's roles and what it lacks. None when it has no rig
/// file, or one that asks for no clips.
pub fn fitted(
    model: &str,
    source: &[u8],
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Option<Fitted>, String> {
    if beside_name(model).is_none_or(|name| beside(&name).is_err()) {
        return Ok(None);
    }
    let rig = match crate::is_shape(model) {
        true => crate::shape::rig(model, source)?,
        false => super::read(source, beside)?,
    };
    Ok(asked(model, &rig, beside)?.map(|(fitted, _)| fitted))
}

/// Gives the model `model`, whose rig is `rig`, its faces (its rig file's, then those the
/// model says itself, `given`, each from what the shapes weigh at `rest`: `faces.rs`), its head
/// and the clips its rig file asks for, each fitted to its skeleton ([`Rig::fit`]).
pub(crate) fn fit(
    model: &str,
    rig: &mut Rig,
    (given, rest): (&[Face], &[f32]),
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<(), String> {
    let plan = plan(model, beside)?;
    let said = plan.as_ref().map_or(("", &[][..]), |plan| (plan.name.as_str(), &plan.own.faces[..]));
    faces::give(rig, (given, rest), said)?;
    // Kept for what turns a head (`Gaze`); every other role is the cook's alone.
    let head = plan.as_ref().and_then(|plan| plan.own.roles.iter().find(|(role, _)| role == "head"));
    let head = head.and_then(|(_, joints)| joints.first());
    rig.head = head.and_then(|joint| rig.nodes.iter().position(|node| node.name == *joint));
    let Some((asked, (roles, theirs, their_roles, hands))) = asked(model, rig, beside)? else {
        return Ok(());
    };
    for clip in theirs.clips.iter().filter(|clip| asked.clips.contains(&clip.name)) {
        if let Some(fitted) = rig.fit((&roles, hands), (&theirs, &their_roles), clip) {
            rig.clips.push(fitted);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::roles::tests::rig;

    fn person() -> Rig {
        rig(&[
            ("Hips", None, [0.0, 1.0, 0.0]),
            ("Spine", Some(0), [0.0, 0.2, 0.0]),
            ("Head", Some(1), [0.0, 0.4, 0.0]),
            ("LeftUpLeg", Some(0), [0.1, 0.0, 0.0]),
            ("LeftLeg", Some(3), [0.0, -0.5, 0.0]),
            ("LeftFoot", Some(4), [0.0, -0.5, 0.0]),
            ("RightUpLeg", Some(0), [-0.1, 0.0, 0.0]),
            ("RightLeg", Some(6), [0.0, -0.5, 0.0]),
            ("RightFoot", Some(7), [0.0, -0.5, 0.0]),
            ("Bag", Some(1), [0.0, 0.0, -0.2]),
        ])
    }

    #[test]
    fn a_rig_file_says_roles_over_the_guess_and_one_it_shares_is_read_first() {
        let own = Said::read(
            "art/a.rig.toml",
            b"clips = \"lib/walk.glb\"\nrig = \"people.rig.toml\"\nhead = \"\"\n",
        )
        .unwrap();
        assert_eq!(own.clips.as_deref(), Some("art/lib/walk.glb"));
        assert_eq!(own.rig.as_deref(), Some("art/people.rig.toml"));
        let shared = Said::read(
            "art/people.rig.toml",
            b"family = \"quadruped\"\nhead = \"Bag\"\nspine = [\"Spine\"]\n",
        )
        .unwrap();
        let both = own.over(shared);
        let model = person();
        let roles = both.roles_of("art/a.rig.toml", &model).unwrap();
        assert_eq!((roles.head, roles.family, roles.spine.clone()), (None, Family::Quadruped, vec![1]));
        assert_eq!(roles.hips, Some(0));
    }

    #[test]
    fn a_rig_file_that_is_wrong_is_refused_by_name_with_what_it_may_say() {
        let refused = |text: &str| Said::read("a.rig.toml", text.as_bytes()).unwrap_err();
        assert!(refused("clip = \"x.glb\"").starts_with(
            "the rig file a.rig.toml has `clip`, which a rig file does not: clips, rig, family, hands, faces, or a role (root, hips, head, spine, "
        ));
        assert_eq!(
            refused("family = \"bird\""),
            "the rig file a.rig.toml has the family \"bird\": a family is \"humanoid\" or \"quadruped\""
        );
        assert_eq!(
            refused("hips = [\"a\"]"),
            "the rig file a.rig.toml has a `hips` that is not a joint's name"
        );
        assert_eq!(refused("hands = 1"), "the rig file a.rig.toml has a `hands` that is not true or false");
        let said = Said::read("a.rig.toml", b"hips = \"Pelvis\"").unwrap();
        let reason = said.roles_of("a.rig.toml", &person()).unwrap_err();
        assert!(
            reason.starts_with(
                "the rig file a.rig.toml says `hips` is \"Pelvis\", and the model has no joint of that name. Its joints by role, as guessed:\nfamily = \"humanoid\"\nhips = \"Hips\"\n"
            ),
            "{reason}"
        );
    }

    #[test]
    fn the_files_of_a_rig_are_its_file_the_shared_one_the_library_and_the_librarys_own() {
        let there = |name: &str| match name {
            "a.rig.toml" => Ok(b"clips = \"lib/walk.glb\"\nrig = \"people.rig.toml\"".to_vec()),
            "people.rig.toml" => Ok(Vec::new()),
            "lib/walk.rig.toml" => Ok(b"hips = \"pelvis\"".to_vec()),
            other => Err(format!("no {other}")),
        };
        assert_eq!(
            files("art/a.glb", &there).unwrap(),
            ["a.rig.toml", "people.rig.toml", "lib/walk.glb", "lib/walk.rig.toml"]
        );
        assert_eq!(files("art/b.gltf", &there).unwrap(), Vec::<String>::new());
        assert_eq!(beside_name("art/b.x.gltf").as_deref(), Some("b.x.rig.toml"));
    }

    /// A model of `fixtures/rigs/art`, cooked as `frost cook` cooks it.
    fn cooked(name: &str) -> (Vec<u8>, crate::Model) {
        let art = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rigs/art");
        let beside = |other: &str| std::fs::read(art.join(other)).map_err(|error| error.to_string());
        let source = beside(name).unwrap();
        let cook = || crate::model::cook_as((name, &source), (0, false, false), None, &beside).unwrap();
        let bytes = cook();
        assert_eq!(bytes, cook(), "the same bytes every time");
        let model = crate::Model::from_bytes(&bytes).unwrap();
        (bytes, model)
    }

    #[test]
    fn a_cooked_model_holds_its_library_s_clips_fitted_and_what_each_makes_of_a_round() {
        let (_, library) = cooked("mover.gltf");
        let (_, tall) = cooked("tall.gltf");
        let (library, tall) = (library.rig.unwrap(), tall.rig.unwrap());
        let names = |rig: &Rig| rig.clips.iter().map(|clip| clip.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&tall), names(&library));
        // Its legs are 1.15 metres to the library's 0.75: a round covers that much more.
        for (fitted, made) in tall.clips.iter().zip(&library.clips) {
            assert_eq!((fitted.seconds, fitted.loops, made.pace), (made.seconds, made.loops, 1.0));
            assert!((fitted.pace - 1.533_333).abs() < 1e-5, "{}: {}", fitted.name, fitted.pace);
        }
        // And every channel is one of its own joints'.
        let joint = |at: usize| tall.nodes[at].name.as_str();
        assert!(tall.clips[1].channels.iter().any(|channel| joint(channel.node) == "mixamorig:LeftUpLeg"));
    }

    #[test]
    fn the_head_a_rig_file_says_is_kept_in_the_cooked_model() {
        let art = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rigs/art");
        let source = std::fs::read(art.join("mover.gltf")).unwrap();
        let cook = |said: Option<String>| {
            let beside = |other: &str| match (other, &said) {
                ("mover.rig.toml", Some(said)) => Ok(said.clone().into_bytes()),
                _ => Err("no such file".to_owned()),
            };
            crate::model::cook_as(("mover.gltf", &source), (0, false, false), None, &beside)
        };
        let rig = |bytes: Vec<u8>| crate::Model::from_bytes(&bytes).unwrap().rig.unwrap();
        let plain = cook(None).unwrap();
        let bare = rig(plain.clone());
        assert_eq!(bare.head, None);
        let last = bare.nodes.len() - 1;
        let said = cook(Some(format!("head = \"{}\"", bare.nodes[last].name))).unwrap();
        assert_eq!(said.len(), plain.len() + 4, "one word more, and only where it is said");
        assert_eq!(rig(said), Rig { head: Some(last), ..bare });
        assert!(cook(Some("head = \"Haed\"".to_owned())).unwrap_err().contains("no joint of that name"));
    }

    #[test]
    fn a_model_with_no_rig_file_cooks_to_the_bytes_it_always_did() {
        // No pace is written for clips that are the model's own: the word before the rig
        // says a rig alone, as it did before any clip could be fitted.
        let (bytes, model) = cooked("mover.gltf");
        let (fitted, _) = cooked("tall.gltf");
        let paces = |bytes: &[u8], clips: usize| {
            let tail = &bytes[bytes.len() - 4 * clips..];
            tail.chunks(4).map(|four| f32::from_le_bytes(four.try_into().unwrap())).collect::<Vec<_>>()
        };
        let clips = model.rig.as_ref().unwrap().clips.len();
        assert!(!model.rig.unwrap().paced());
        assert!(paces(&fitted, clips).iter().all(|pace| (pace - 1.533_333).abs() < 1e-5));
        assert_ne!(paces(&bytes, clips), vec![1.0; clips]);
    }
}
