//! The joints that hold a glTF primitive's corners. A file gives them four at a time
//! (`JOINTS_0` and `WEIGHTS_0`, `JOINTS_1` and `WEIGHTS_1` and on); a corner here has the
//! eight that hold it most, shares of one, the four strongest first. A primitive no corner of
//! which has more than four, each held whole, is kept as its file has it, to the byte.

use serde_json::Value;

use crate::gltf::floats;

/// The most joints a corner has.
const MOST: usize = 8;

/// How far from one the weights of a corner held whole may sum: four, each rounded to a byte.
const ROUNDED: f32 = 0.01;

/// The joints or the weights of a primitive's corners: its name, how many numbers a corner,
/// and those numbers.
type Stream = (String, usize, Vec<f32>);

/// The streams of a primitive's joints and weights, each named as glTF names it, with four
/// numbers for each of its `corners`; none for one no joint holds. And, where a set after the
/// first does not read, that its corners are held by those before it alone.
pub(crate) fn held(
    root: &Value,
    buffers: &[Vec<u8>],
    attributes: &Value,
    corners: usize,
) -> Result<(Vec<Stream>, Option<String>), String> {
    let mut sets: Vec<[Vec<f32>; 2]> = Vec::new();
    let mut lost = None;
    let of = |name: String| {
        let at = attributes[&name].as_u64()? as usize;
        (root["accessors"][at]["type"] == "VEC4").then(|| match floats(root, buffers, at, 4)? {
            values if values.len() == corners * 4 => Ok(values),
            _ => Err("its joints and weights do not all have four values a vertex".to_owned()),
        })
    };
    while let (Some(joints), Some(weights)) =
        (of(format!("JOINTS_{}", sets.len())), of(format!("WEIGHTS_{}", sets.len())))
    {
        match joints.and_then(|joints| Ok([joints, weights?])) {
            Ok(set) => sets.push(set),
            Err(why) if sets.is_empty() => return Err(why),
            Err(why) => {
                let set = sets.len();
                lost = Some(format!(
                    "JOINTS_{set} and WEIGHTS_{set} are not read, {why}: a corner is held by its first {} joints alone",
                    set * 4
                ));
                break;
            }
        }
    }
    let Some([_, first]) = sets.first() else { return Ok((Vec::new(), lost)) };
    let whole = first.as_chunks::<4>().0.iter().all(|four| {
        let sum: f32 = four.iter().sum();
        sum == 0.0 || (sum - 1.0).abs() <= ROUNDED
    });
    let four = sets[1..].iter().all(|[_, weights]| weights.iter().all(|weight| *weight == 0.0));
    let kept = match whole && four {
        true => sets.swap_remove(0).map(|values| vec![values]),
        false => strongest(&sets, corners),
    };
    let [joints, weights] = kept;
    let named = |name: &str, fours: Vec<Vec<f32>>| {
        let named = fours.into_iter().enumerate();
        named.map(|(at, values)| (format!("{name}_{at}"), 4, values)).collect::<Vec<_>>()
    };
    Ok(([named("JOINTS", joints), named("WEIGHTS", weights)].concat(), lost))
}

/// The joints and the weights of `sets`, each corner's [`MOST`] strongest (equal ones in the
/// file's order), its weights summing to one: a stream of fours, and a second where a corner
/// has more than four.
fn strongest(sets: &[[Vec<f32>; 2]], corners: usize) -> [Vec<Vec<f32>>; 2] {
    let mut fours = [(); 2].map(|()| vec![vec![0.0; corners * 4]; MOST / 4]);
    let mut most = 0;
    let mut all: Vec<(f32, f32)> = Vec::new();
    for corner in 0..corners {
        all.clear();
        for [joints, weights] in sets {
            let four = corner * 4..corner * 4 + 4;
            let four = joints[four.clone()].iter().zip(&weights[four]);
            all.extend(four.filter(|(_, weight)| **weight > 0.0).map(|(joint, weight)| (*joint, *weight)));
        }
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        all.truncate(MOST);
        most = most.max(all.len());
        let sum: f32 = all.iter().map(|(_, weight)| weight).sum();
        for (at, (joint, weight)) in all.iter().enumerate() {
            fours[0][at / 4][corner * 4 + at % 4] = *joint;
            fours[1][at / 4][corner * 4 + at % 4] = weight / sum;
        }
    }
    if most <= 4 {
        fours.iter_mut().for_each(|fours| fours.truncate(1));
    }
    fours
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A corner's joints and weights, as a file whose accessors are floats gives them.
    fn read(sets: &[[[f32; 4]; 2]]) -> Vec<Stream> {
        let mut attributes = serde_json::json!({});
        let (mut accessors, mut bytes) = (Vec::new(), Vec::new());
        for (set, values) in sets.iter().enumerate() {
            for (name, four) in ["JOINTS", "WEIGHTS"].iter().zip(values) {
                attributes[format!("{name}_{set}")] = accessors.len().into();
                accessors.push(serde_json::json!({
                    "bufferView": 0, "byteOffset": bytes.len(), "componentType": 5126, "count": 1, "type": "VEC4"
                }));
                bytes.extend(four.iter().flat_map(|n| n.to_le_bytes()));
            }
        }
        let view = serde_json::json!({ "buffer": 0, "byteLength": bytes.len() });
        let root = serde_json::json!({ "accessors": accessors, "bufferViews": [view] });
        held(&root, &[bytes], &attributes, 1).unwrap().0
    }

    #[test]
    fn a_second_set_that_does_not_read_is_left_out_and_said_and_a_first_is_refused() {
        let four = |count: usize| serde_json::json!({"componentType": 5126, "count": count, "type": "VEC4"});
        let root = serde_json::json!({ "accessors": [four(1), four(2)] });
        let said = |which: [u64; 4]| {
            let names = ["JOINTS_0", "WEIGHTS_0", "JOINTS_1", "WEIGHTS_1"];
            let attributes: serde_json::Map<String, Value> =
                names.iter().zip(which).map(|(name, at)| ((*name).to_owned(), at.into())).collect();
            held(&root, &[], &attributes.into(), 1)
        };
        assert_eq!(said([0, 0, 0, 0]).unwrap().1, None);
        let (kept, lost) = said([0, 0, 0, 1]).unwrap();
        assert_eq!(
            kept.iter().map(|(name, ..)| name.as_str()).collect::<Vec<_>>(),
            ["JOINTS_0", "WEIGHTS_0"]
        );
        assert!(lost.is_some_and(|lost| lost.contains("held by its first 4 joints alone")));
        assert!(said([1, 0, 0, 0]).is_err());
    }

    #[test]
    fn a_corner_keeps_its_eight_strongest_joints_as_shares_of_one() {
        // Ten joints, of which the weakest two (the third and the last) are let go.
        let kept = read(&[
            [[0.0, 1.0, 2.0, 3.0], [0.1, 0.2, 0.01, 0.1]],
            [[4.0, 5.0, 6.0, 7.0], [0.1, 0.1, 0.1, 0.1]],
            [[8.0, 9.0, 0.0, 0.0], [0.17, 0.02, 0.0, 0.0]],
        ]);
        let names: Vec<&str> = kept.iter().map(|(name, ..)| name.as_str()).collect();
        assert_eq!(names, ["JOINTS_0", "JOINTS_1", "WEIGHTS_0", "WEIGHTS_1"]);
        assert_eq!([&kept[0].2[..], &kept[1].2].concat(), [1.0, 8.0, 0.0, 3.0, 4.0, 5.0, 6.0, 7.0]);
        let weights = [&kept[2].2[..], &kept[3].2].concat();
        assert!((weights.iter().sum::<f32>() - 1.0).abs() < 1e-6, "{weights:?}");
        assert!((weights[0] - 0.2 / 0.97).abs() < 1e-6, "{weights:?}");
    }

    #[test]
    fn four_are_kept_as_the_file_has_them_and_made_whole_only_where_it_does_not() {
        let own = [[3.0, 1.0, 0.0, 0.0], [0.251, 0.75, 0.0, 0.0]];
        let as_is = |kept: Vec<Stream>| {
            assert_eq!(kept.iter().map(|(.., values)| values.as_slice()).collect::<Vec<_>>(), own);
        };
        as_is(read(&[own]));
        as_is(read(&[own, [[7.0; 4], [0.0; 4]]]));
        let whole = read(&[[own[0], [0.3, 0.6, 0.0, 0.0]]]);
        assert_eq!(whole[0].2, [1.0, 3.0, 0.0, 0.0]);
        assert!((whole[1].2.iter().sum::<f32>() - 1.0).abs() < 1e-6 && whole[1].2[0] > 0.66, "{whole:?}");
        assert!(read(&[]).is_empty());
    }
}
