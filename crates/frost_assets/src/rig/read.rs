//! Reads a glTF file's nodes, skins, clips and the names of its shapes (`rig.rs`).

use serde_json::Value;

use super::{Channel, Clip, Drawn, How, Local, Node, Rig, Shape, Skin, IDENTITY, WEIGHT};
use crate::gltf::{self, list};
use crate::targets::Names;

/// Reads the rig of a `.glb` file, or a `.gltf` file's text, whose buffers beside it
/// `beside` reads. A file the cook reads with no nodes, skins or animations is a rig
/// with nothing in it.
pub fn read(file: &[u8], beside: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Result<Rig, String> {
    let (root, buffers) = gltf::open(file, beside)?;
    let mut rig = Rig::default();
    let names = crate::targets::names(&root);
    rig.shapes = names.shapes.iter().map(|(name, _)| Shape { name: name.clone(), node: 0 }).collect();
    let nodes = list(&root, "nodes");
    for (at, node) in nodes.iter().enumerate() {
        let name = node["name"].as_str().map_or_else(|| format!("node {at}"), str::to_owned);
        let numbers = |key: &str, default: &[f32]| -> Vec<f32> {
            match node[key].as_array() {
                Some(list) if list.len() == default.len() => {
                    list.iter().map(|value| value.as_f64().unwrap_or(0.0) as f32).collect()
                }
                _ => default.to_vec(),
            }
        };
        let rest = if node.get("matrix").is_some() {
            Local::Matrix(gltf::local(node))
        } else {
            let (t, r, s) = (
                numbers("translation", &[0.0; 3]),
                numbers("rotation", &[0.0, 0.0, 0.0, 1.0]),
                numbers("scale", &[1.0; 3]),
            );
            Local::Parts { t: [t[0], t[1], t[2]], r: [r[0], r[1], r[2], r[3]], s: [s[0], s[1], s[2]] }
        };
        rig.nodes.push(Node { name, parent: None, rest });
    }
    for (at, node) in nodes.iter().enumerate() {
        for child in list(node, "children").iter().filter_map(Value::as_u64) {
            let child = rig
                .nodes
                .get_mut(child as usize)
                .ok_or_else(|| format!("node {at} has child {child}, which the file does not have"))?;
            child.parent = Some(at);
        }
    }
    rig.drawn = drawn(&root, &rig.nodes)?;
    for skin in list(&root, "skins") {
        let joints: Vec<usize> =
            list(skin, "joints").iter().filter_map(Value::as_u64).map(|at| at as usize).collect();
        if let Some(missing) = joints.iter().find(|at| **at >= rig.nodes.len()) {
            return Err(format!("a skin names joint {missing}, which is no node of the file"));
        }
        let inverse = match skin["inverseBindMatrices"].as_u64() {
            Some(at) => {
                let flat = gltf::floats(&root, &buffers, at as usize, 16)?;
                flat.as_chunks::<16>().0.to_vec()
            }
            None => vec![IDENTITY; joints.len()],
        };
        if inverse.len() < joints.len() {
            return Err(format!(
                "a skin has {} joints and {} inverse bind matrices",
                joints.len(),
                inverse.len()
            ));
        }
        rig.skins.push(Skin { joints, inverse });
    }
    if let Some(drawn) = rig.drawn.iter().find(|drawn| drawn.skin.is_some_and(|skin| skin >= rig.skins.len()))
    {
        return Err(format!("a node names skin {}, which the file does not have", drawn.skin.unwrap_or(0)));
    }
    for (at, animation) in list(&root, "animations").iter().enumerate() {
        let name = called(animation, at);
        let samplers = list(animation, "samplers");
        let mut channels: Vec<Channel> = Vec::new();
        for channel in list(animation, "channels") {
            let target = &channel["target"];
            let path = match target["path"].as_str() {
                Some("translation") => 0,
                Some("rotation") => 1,
                Some("scale") => 2,
                Some("weights") => {
                    let known = |shape: usize| channels.iter().any(|c| c.path == WEIGHT && c.node == shape);
                    match weighed((&root, &buffers), &names, (samplers, channel)) {
                        Ok(more) => {
                            let more: Vec<Channel> = more.into_iter().filter(|c| !known(c.node)).collect();
                            channels.extend(more);
                        }
                        Err(why) => rig.left_out.push(unweighed(&name, &why)),
                    }
                    continue;
                }
                other => {
                    let what = format!("{name}: its channels of {}", other.unwrap_or("nothing"));
                    if !rig.left_out.contains(&what) {
                        rig.left_out.push(what);
                    }
                    continue;
                }
            };
            let Some(node) = target["node"].as_u64().map(|at| at as usize) else { continue };
            if node >= rig.nodes.len() {
                return Err(format!("{name}: a channel moves node {node}, which the file does not have"));
            }
            let width = if path == 1 { 4 } else { 3 };
            let (how, times, values) = keys((&root, &buffers), (samplers, channel), (width, width))
                .map_err(|why| format!("{name}: {why}"))?;
            channels.push(Channel { node, path, how, times, values });
        }
        let seconds =
            channels.iter().filter_map(|channel| channel.times.last()).fold(0.0f32, |a, b| a.max(*b));
        let mut clip = Clip { name, seconds, loops: false, channels, travel: None, pace: 1.0 };
        if !clip.channels.is_empty() && clip.telling().all(Channel::ends_where_it_began) {
            clip.go_round();
        }
        rig.clips.push(clip);
    }
    Ok(rig)
}

/// How a sampler goes from key to key, its times and its values.
type Keys = (How, Vec<f32>, Vec<f32>);

/// The keys of `channel`, by the sampler of `samplers` it names: `width` numbers a key, which
/// its accessor holds `across` an element.
fn keys(
    (root, buffers): (&Value, &[Vec<u8>]),
    (samplers, channel): (&[Value], &Value),
    (width, across): (usize, usize),
) -> Result<Keys, String> {
    let sampler = channel["sampler"]
        .as_u64()
        .and_then(|at| samplers.get(at as usize))
        .ok_or("a channel names a sampler it does not have")?;
    let how = match sampler["interpolation"].as_str().unwrap_or("LINEAR") {
        "STEP" => How::Step,
        "CUBICSPLINE" => How::Cubic,
        _ => How::Linear,
    };
    let input = sampler["input"].as_u64().ok_or("a sampler with no input")?;
    let output = sampler["output"].as_u64().ok_or("a sampler with no output")?;
    let times = gltf::floats(root, buffers, input as usize, 1)?;
    let values = gltf::floats(root, buffers, output as usize, across)?;
    let per = if how == How::Cubic { 3 } else { 1 };
    if times.is_empty() || values.len() != times.len() * width * per {
        return Err("a sampler's keys and values do not match".to_owned());
    }
    if !times.iter().all(|t| t.is_finite()) || times.windows(2).any(|pair| pair[1] < pair[0]) {
        return Err("a sampler's times do not go up".to_owned());
    }
    Ok((how, times, values))
}

/// The channels of a `weights` channel, which keys every shape of its node's mesh at once: one
/// for each it moves.
fn weighed(
    file: (&Value, &[Vec<u8>]),
    names: &Names,
    (samplers, channel): (&[Value], &Value),
) -> Result<Vec<Channel>, String> {
    let Some(node) = channel["target"]["node"].as_u64().map(|at| at as usize) else { return Ok(Vec::new()) };
    let mesh = list(file.0, "nodes").get(node).and_then(|node| node["mesh"].as_u64());
    let shapes = mesh.map_or(&[][..], |mesh| names.of(mesh as usize, Some(node)));
    if shapes.is_empty() {
        return Ok(Vec::new());
    }
    // Its accessor holds a number an element, so many of them a key.
    let (how, times, values) = keys(file, (samplers, channel), (shapes.len(), 1))?;
    let each = values.chunks_exact(shapes.len());
    let mut out: Vec<Channel> = Vec::new();
    for (at, shape) in shapes.iter().map(|shape| *shape as usize).enumerate() {
        // One past those a model has is not read.
        let Some((_, rest)) = names.shapes.get(shape) else { continue };
        // Counted from the weight its corners were given at rest; a slope is not.
        let from = |k: usize| if how != How::Cubic || k % 3 == 1 { *rest } else { 0.0 };
        let values: Vec<f32> = each.clone().enumerate().map(|(k, key)| key[at] - from(k)).collect();
        if values.iter().any(|value| *value != 0.0) && !out.iter().any(|known| known.node == shape) {
            out.push(Channel { node: shape, path: WEIGHT, how, times: times.clone(), values });
        }
    }
    Ok(out)
}

/// What is said of a `weights` channel of the clip `name` that does not read.
fn unweighed(name: &str, why: &str) -> String {
    format!("clip \"{name}\": a channel of its shapes' weights is not read, {why}: it moves none of them")
}

/// The `weights` channels of a file that do not read, one sentence each.
pub(crate) fn lost(root: &Value, buffers: &[Vec<u8>], names: &Names) -> Vec<String> {
    let mut out = Vec::new();
    for (at, clip) in list(root, "animations").iter().enumerate() {
        let weights = list(clip, "channels").iter().filter(|one| one["target"]["path"] == "weights");
        for channel in weights {
            if let Err(why) = weighed((root, buffers), names, (list(clip, "samplers"), channel)) {
                out.push(unweighed(&called(clip, at), &why));
            }
        }
    }
    out
}

/// What the clip at `at` of a file is called.
fn called(clip: &Value, at: usize) -> String {
    clip["name"].as_str().map_or_else(|| format!("clip {at}"), str::to_owned)
}

/// Each node of the default scene that draws a mesh, with its skin, in the order the
/// cook places them (`gltf::placed`'s walk); with no nodes, every mesh as it is.
fn drawn(root: &Value, nodes: &[Node]) -> Result<Vec<Drawn>, String> {
    let written = list(root, "nodes");
    if written.is_empty() {
        return Ok(list(root, "meshes").iter().map(|_| Drawn { node: None, skin: None }).collect());
    }
    let scene = root["scene"].as_u64().unwrap_or(0) as usize;
    let tops: Vec<usize> = match list(root, "scenes").get(scene) {
        Some(scene) => list(scene, "nodes").iter().filter_map(Value::as_u64).map(|at| at as usize).collect(),
        None => (0..nodes.len()).filter(|at| nodes[*at].parent.is_none()).collect(),
    };
    let mut out = Vec::new();
    let mut stack: Vec<(usize, usize)> = tops.into_iter().rev().map(|at| (at, 0)).collect();
    while let Some((at, depth)) = stack.pop() {
        if depth > 64 {
            return Err("its nodes are nested more than 64 deep, or in a loop".to_owned());
        }
        let node =
            written.get(at).ok_or_else(|| format!("its scene names node {at}, which it does not have"))?;
        if node["mesh"].as_u64().is_some() {
            out.push(Drawn { node: Some(at), skin: node["skin"].as_u64().map(|at| at as usize) });
        }
        for child in list(node, "children").iter().rev().filter_map(Value::as_u64) {
            stack.push((child as usize, depth + 1));
        }
    }
    Ok(out)
}
