//! A rig as a cooked model holds it (`mesh.rs`, after the pictures), written and read.

use super::{Channel, Clip, Drawn, How, Local, Node, Rig, Skin};

/// A rig in a cooked model's bytes (the layout is at the top of `mesh.rs`).
impl Rig {
    pub(crate) fn write(&self, out: &mut crate::mesh::Writer) {
        let index = |at: Option<usize>| at.map_or(u32::MAX, |at| at as u32);
        out.words(&[self.nodes.len() as u32]);
        for node in &self.nodes {
            out.text(&node.name);
            out.words(&[index(node.parent)]);
            match node.rest {
                Local::Matrix(m) => {
                    out.words(&[0]);
                    out.floats(&m);
                }
                Local::Parts { t, r, s } => {
                    out.words(&[1]);
                    out.floats(&t);
                    out.floats(&r);
                    out.floats(&s);
                }
            }
        }
        for drawn in &self.drawn {
            out.words(&[index(drawn.node), index(drawn.skin)]);
        }
        out.words(&[self.skins.len() as u32]);
        for skin in &self.skins {
            out.words(&[skin.joints.len() as u32]);
            out.words(&skin.joints.iter().map(|at| *at as u32).collect::<Vec<_>>());
            for inverse in &skin.inverse[..skin.joints.len()] {
                out.floats(inverse);
            }
        }
        out.words(&[self.clips.len() as u32]);
        for clip in &self.clips {
            out.text(&clip.name);
            out.floats(&[clip.seconds]);
            out.words(&[u32::from(clip.loops), clip.channels.len() as u32]);
            for channel in &clip.channels {
                let how = match channel.how {
                    How::Step => 0,
                    How::Linear => 1,
                    How::Cubic => 2,
                };
                out.words(&[channel.node as u32, u32::from(channel.path), how, channel.times.len() as u32]);
                out.floats(&channel.times);
                out.words(&[channel.values.len() as u32]);
                out.floats(&channel.values);
            }
        }
        if self.paced() {
            out.floats(&self.clips.iter().map(|clip| clip.pace).collect::<Vec<_>>());
        }
    }

    /// Reads a rig written by [`Rig::write`] for a model of `meshes` meshes, refusing one
    /// that names what it has not; `paced`, with each clip's pace after the clips.
    pub(crate) fn read_cooked(
        read: &mut crate::mesh::Reader<'_>,
        meshes: usize,
        paced: bool,
    ) -> Result<Rig, String> {
        let bad = |what: &str| format!("its rig {what}");
        let mut rig = Rig::default();
        let count = read.word()? as usize;
        let index = |word: u32, below: usize| match word {
            u32::MAX => Ok(None),
            at if (at as usize) < below => Ok(Some(at as usize)),
            _ => Err(bad("names a node, a skin or a joint it has not")),
        };
        for _ in 0..count {
            let name = read.text()?;
            let parent = index(read.word()?, count)?;
            let rest = match read.word()? {
                0 => Local::Matrix(read.floats::<16>()?),
                1 => Local::Parts { t: read.floats::<3>()?, r: read.floats::<4>()?, s: read.floats::<3>()? },
                _ => return Err(bad("has a node placed in a way it does not know")),
            };
            rig.nodes.push(Node { name, parent, rest });
        }
        let mut skins_named = Vec::new();
        for _ in 0..meshes {
            let node = index(read.word()?, count)?;
            skins_named.push((node, read.word()?));
        }
        let skins = read.word()? as usize;
        for (node, skin) in skins_named {
            rig.drawn.push(Drawn { node, skin: index(skin, skins)? });
        }
        for _ in 0..skins {
            let joints = (0..read.word()?).map(|_| read.word()).collect::<Result<Vec<u32>, String>>()?;
            let joints = joints
                .into_iter()
                .map(|at| index(at, count)?.ok_or_else(|| bad("names no joint")))
                .collect::<Result<Vec<usize>, String>>()?;
            let inverse = (0..joints.len()).map(|_| read.floats::<16>()).collect::<Result<_, _>>()?;
            rig.skins.push(Skin { joints, inverse });
        }
        for _ in 0..read.word()? {
            let name = read.text()?;
            let seconds = read.float()?;
            let (loops, channels) = (read.word()? != 0, read.word()?);
            let mut clip = Clip { name, seconds, loops, channels: Vec::new(), travel: None, pace: 1.0 };
            for _ in 0..channels {
                let (node, path, how, keys) =
                    (read.word()? as usize, read.word()?, read.word()?, read.word()? as usize);
                let how = match how {
                    0 => How::Step,
                    1 => How::Linear,
                    2 => How::Cubic,
                    _ => {
                        return Err(bad("has a channel that goes from key to key in a way it does not know"))
                    }
                };
                let times = (0..keys).map(|_| read.float()).collect::<Result<Vec<f32>, String>>()?;
                let values = (0..read.word()?).map(|_| read.float()).collect::<Result<Vec<f32>, String>>()?;
                let weighs = path == u32::from(super::WEIGHT);
                let width = if weighs { 1 } else { 3 + usize::from(path == 1) };
                let per = if how == How::Cubic { 3 } else { 1 };
                if (node >= count && !weighs) || path > 3 || keys == 0 || values.len() != keys * width * per {
                    return Err(bad("has a channel whose keys and values do not match"));
                }
                clip.channels.push(Channel { node, path: path as u8, how, times, values });
            }
            rig.clips.push(clip);
        }
        if paced {
            for clip in &mut rig.clips {
                clip.pace = read.float()?;
            }
        }
        Ok(rig)
    }

    /// Whether a clip of it covers other ground than it was made to ([`Clip::pace`]): a rig
    /// that says each clip's pace after its clips.
    pub fn paced(&self) -> bool {
        self.clips.iter().any(|clip| clip.pace != 1.0)
    }
}
