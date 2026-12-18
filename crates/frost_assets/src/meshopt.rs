//! glTF's `EXT_meshopt_compression`: buffer views packed by meshoptimizer (what gltfpack,
//! glTF Transform and other packers write), unpacked as a model is read. For the cook alone: a
//! player is handed a cooked model and has none of this.
//!
//! The three codecs (vertices, versions 0 and 1; triangles and index sequences, versions 0
//! and 1) and the three filters are meshoptimizer's own plain ones, ported from its
//! `vertexcodec.cpp`, `indexcodec.cpp` and `vertexfilter.cpp`: Copyright (c) 2016-2025
//! Arseny Kapoulkine, MIT (`meshopt/LICENSE.md` in this crate). Every read
//! is checked, so a damaged view is an error and never a wrong read.

use serde_json::Value;

use crate::gltf::list;

const NAME: &str = "EXT_meshopt_compression";

/// The most bytes a file's packed views may unpack to. They pack a run of equal vertices
/// to almost nothing, so a small file can ask for any amount.
const MOST: usize = 1 << 30;

/// Whether `buffer` is only there for views whose bytes are packed elsewhere: it has a
/// length and, as a rule, no bytes.
pub(crate) fn is_fallback(buffer: &Value) -> bool {
    buffer["extensions"][NAME]["fallback"].as_bool().unwrap_or(false)
}

/// What to do about a packed model that does not unpack.
const AGAIN: &str = "Copy the file again, or pack the model again from the one it was made from (`gltfpack -i MODEL.glb -o PACKED.glb -cc`)";

/// Unpacks every packed view of `root` into a buffer of its own, added to `buffers`, and
/// points the view at it: what reads the file after needs to know nothing of packing.
pub(crate) fn unpack(root: &mut Value, buffers: &mut Vec<Vec<u8>>) -> Result<(), String> {
    let mut total = 0usize;
    for at in 0..list(root, "bufferViews").len() {
        let packed = &root["bufferViews"][at]["extensions"][NAME];
        if packed.is_null() {
            continue;
        }
        let bytes = view(packed, buffers, &mut total)
            .map_err(|reason| format!("its bufferView {at}, {}{reason}. {AGAIN}", crate::MESHOPT_REFUSED))?;
        let view = &mut root["bufferViews"][at];
        if view["byteLength"].as_u64() != Some(bytes.len() as u64) {
            return Err(format!(
                "its bufferView {at}, {}its byteLength is not its count times its byteStride. {AGAIN}",
                crate::MESHOPT_REFUSED
            ));
        }
        view["buffer"] = buffers.len().into();
        view["byteOffset"] = 0.into();
        buffers.push(bytes);
    }
    Ok(())
}

/// One packed view's bytes, unpacked; `total` is what the file's views came to so far.
fn view(packed: &Value, buffers: &[Vec<u8>], total: &mut usize) -> Result<Vec<u8>, String> {
    let number = |key: &str| -> Result<usize, String> {
        packed[key]
            .as_u64()
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| format!("its {key} is missing or no whole number"))
    };
    let offset = if packed["byteOffset"].is_null() { 0 } else { number("byteOffset")? };
    let (length, stride, count) = (number("byteLength")?, number("byteStride")?, number("count")?);
    let source = buffers
        .get(number("buffer")?)
        .and_then(|buffer| buffer.get(offset..offset.checked_add(length)?))
        .ok_or("its packed bytes reach past the end of their buffer")?;
    let mode = packed["mode"].as_str().unwrap_or_default();
    let fits = match mode {
        "ATTRIBUTES" => (4..=256).contains(&stride) && stride % 4 == 0,
        "TRIANGLES" => matches!(stride, 2 | 4) && count % 3 == 0,
        "INDICES" => matches!(stride, 2 | 4),
        _ => return Err(format!("its mode \"{mode}\" is none the extension has")),
    };
    if !fits {
        return Err(format!("{count} elements of {stride} bytes cannot be of the mode {mode}"));
    }
    if count == 0 {
        return Ok(Vec::new());
    }
    let size = count.checked_mul(stride).filter(|size| size.saturating_add(*total) <= MOST);
    let size = size.ok_or("it unpacks to more than 1 GB with those before it")?;
    *total += size;
    let mut out = match mode {
        "ATTRIBUTES" => vertices(source, count, stride),
        "TRIANGLES" => triangles(source, count).map(|indices| narrowed(&indices, stride)),
        _ => sequence(source, count).map(|indices| narrowed(&indices, stride)),
    }
    .ok_or("its packed bytes are damaged")?;
    match (packed["filter"].as_str().unwrap_or("NONE"), mode, stride) {
        ("NONE", ..) => {}
        ("OCTAHEDRAL", "ATTRIBUTES", 4) => octahedral8(&mut out),
        ("OCTAHEDRAL", "ATTRIBUTES", 8) => octahedral16(&mut out),
        ("QUATERNION", "ATTRIBUTES", 8) => quaternion(&mut out),
        ("EXPONENTIAL", "ATTRIBUTES", _) => exponential(&mut out),
        (filter, ..) => {
            return Err(format!("its filter \"{filter}\" is not for {mode} of {stride} bytes"));
        }
    }
    Ok(out)
}

/// Indices as bytes, `size` (2 or 4) each.
fn narrowed(indices: &[u32], size: usize) -> Vec<u8> {
    indices.iter().flat_map(|index| index.to_le_bytes().into_iter().take(size)).collect()
}

// Vertices: blocks of up to 256, each byte of the vertex a stream of its own, as
// differences from the vertex before, in groups of 16 of 0, 1, 2, 4 or 8 bits.

const GROUP: usize = 16;
/// How many bytes must be left wherever a group is read: more than the largest takes.
const GROUP_LIMIT: usize = 24;

fn vertices(source: &[u8], count: usize, stride: usize) -> Option<Vec<u8>> {
    let version = source.first().filter(|first| *first & 0xf0 == 0xa0)? & 0x0f;
    if version > 1 {
        return None;
    }
    let tail = stride + if version == 0 { 0 } else { stride / 4 };
    let padded = tail.max(if version == 0 { 32 } else { 24 });
    if source.len() - 1 < padded {
        return None;
    }
    let (mut last, channels) = {
        let (last, channels) = source[source.len() - tail..].split_at(stride);
        (last.to_vec(), channels)
    };
    let mut data = &source[1..];
    let block = ((8192 / stride) & !(GROUP - 1)).min(256);
    let mut out = vec![0; count * stride];
    for vertices in out.chunks_mut(block * stride) {
        data = vertex_block(data, vertices, &mut last, channels, version)?;
    }
    // Everything was read but the tail.
    (data.len() == padded).then_some(out)
}

/// Unpacks one block into `out`, and returns what follows it; `last` is the vertex before.
fn vertex_block<'a>(
    data: &'a [u8],
    out: &mut [u8],
    last: &mut [u8],
    channels: &[u8],
    version: u8,
) -> Option<&'a [u8]> {
    let stride = last.len();
    let count = out.len() / stride;
    let aligned = count.next_multiple_of(GROUP);
    let (control, mut data) = data.split_at_checked(if version == 0 { 0 } else { stride / 4 })?;
    // Four streams of `count` bytes; the last may be written up to a whole group.
    let mut streams = [0u8; 256 * 4 + GROUP];
    for k in (0..stride).step_by(4) {
        let controls = control.get(k / 4).copied().unwrap_or(0);
        for j in 0..4 {
            let stream = &mut streams[j * count..];
            match (controls >> (j * 2)) & 3 {
                3 => {
                    let (plain, rest) = data.split_at_checked(count)?;
                    stream[..count].copy_from_slice(plain);
                    data = rest;
                }
                2 => stream[..count].fill(0),
                wide => {
                    let bits: &[u32] = match (version, wide) {
                        (0, _) => &[0, 2, 4, 8],
                        (_, 0) => &[0, 1, 2, 4],
                        _ => &[1, 2, 4, 8],
                    };
                    data = byte_groups(data, &mut stream[..aligned], bits)?;
                }
            }
        }
        let channel = channels.get(k / 4).copied().unwrap_or(0);
        let byte = |j: usize, i: usize| streams[j * count + i];
        match channel & 3 {
            0 => {
                for j in 0..4 {
                    let mut before = last[k + j];
                    for i in 0..count {
                        let v = byte(j, i);
                        before = ((v & 1).wrapping_neg() ^ (v >> 1)).wrapping_add(before);
                        out[i * stride + k + j] = before;
                    }
                }
            }
            1 => {
                for j in [0, 2] {
                    let mut before = u16::from_le_bytes([last[k + j], last[k + j + 1]]);
                    for i in 0..count {
                        let v = u16::from_le_bytes([byte(j, i), byte(j + 1, i)]);
                        before = ((v & 1).wrapping_neg() ^ (v >> 1)).wrapping_add(before);
                        out[i * stride + k + j..][..2].copy_from_slice(&before.to_le_bytes());
                    }
                }
            }
            2 => {
                let turn = (32 - u32::from(channel >> 4)) & 31;
                let mut before = u32::from_le_bytes([last[k], last[k + 1], last[k + 2], last[k + 3]]);
                for i in 0..count {
                    let v = u32::from_le_bytes([byte(0, i), byte(1, i), byte(2, i), byte(3, i)]);
                    before ^= v.rotate_left(turn);
                    out[i * stride + k..][..4].copy_from_slice(&before.to_le_bytes());
                }
            }
            _ => return None,
        }
    }
    last.copy_from_slice(&out[(count - 1) * stride..]);
    Some(data)
}

/// Unpacks groups of 16 bytes into `out`, each of the width two bits of the header choose
/// of `bits`, and returns what follows them.
fn byte_groups<'a>(data: &'a [u8], out: &mut [u8], bits: &[u32]) -> Option<&'a [u8]> {
    let (header, mut data) = data.split_at_checked((out.len() / GROUP).div_ceil(4))?;
    for (at, group) in out.as_chunks_mut::<GROUP>().0.iter_mut().enumerate() {
        if data.len() < GROUP_LIMIT {
            return None;
        }
        let bits = bits[usize::from(header[at / 4] >> (at % 4 * 2) & 3)];
        data = match bits {
            0 => {
                group.fill(0);
                data
            }
            8 => {
                group.copy_from_slice(&data[..GROUP]);
                &data[GROUP..]
            }
            _ => {
                // A value of all ones says the byte follows whole, after the group's own.
                let each = 8 / bits as usize;
                let ones = (1u8 << bits) - 1;
                let mut whole = GROUP / each;
                for (i, value) in group.iter_mut().enumerate() {
                    let place = (i % each) as u32 * bits;
                    // One bit each goes up from the lowest; two and four come down.
                    let shift = if bits == 1 { place } else { 8 - bits - place };
                    *value = data[i / each] >> shift & ones;
                    if *value == ones {
                        *value = data[whole];
                        whole += 1;
                    }
                }
                &data[whole..]
            }
        };
    }
    Some(data)
}

// Triangles: a code a triangle, that names an edge and a corner met lately where it can.

/// A number in groups of seven bits, the lowest first, five of them at most.
fn varint(data: &[u8], at: &mut usize) -> Option<u32> {
    let mut value = 0;
    for group in 0..5 {
        let byte = *data.get(*at)?;
        *at += 1;
        value |= u32::from(byte & 127) << (group * 7);
        if byte < 128 {
            break;
        }
    }
    Some(value)
}

/// A difference as a number: 0, -1, 1, -2, ….
fn difference(value: u32) -> u32 {
    (value >> 1) ^ (value & 1).wrapping_neg()
}

/// The last sixteen corners and edges met.
struct Met {
    corners: [u32; 16],
    corner: usize,
    edges: [[u32; 2]; 16],
    edge: usize,
}

impl Met {
    /// The corner met `back` before the next place: 1 is the last one met.
    fn corner(&self, back: usize) -> u32 {
        self.corners[self.corner.wrapping_sub(back) & 15]
    }

    /// Keeps `corner`. One that is not `new` is written at the next place and the place
    /// not moved on, as the packer does.
    fn keep(&mut self, corner: u32, new: bool) {
        self.corners[self.corner] = corner;
        self.corner = (self.corner + usize::from(new)) & 15;
    }

    fn keep_edge(&mut self, a: u32, b: u32) {
        self.edges[self.edge] = [a, b];
        self.edge = (self.edge + 1) & 15;
    }
}

fn triangles(source: &[u8], count: usize) -> Option<Vec<u32>> {
    // A header, a code a triangle and a table of sixteen bytes at the end.
    if source.len() < 1 + count / 3 + 16 || source[0] & 0xf0 != 0xe0 || source[0] & 0x0f > 1 {
        return None;
    }
    let most = if source[0] & 0x0f == 1 { 13 } else { 15 };
    let end = source.len() - 16;
    let table = &source[end..];
    let mut at = 1 + count / 3;
    let mut met = Met { corners: [u32::MAX; 16], corner: 0, edges: [[u32::MAX; 2]; 16], edge: 0 };
    let (mut next, mut last) = (0u32, 0u32);
    let mut out = Vec::with_capacity(count);
    for code in &source[1..1 + count / 3] {
        if at > end {
            return None;
        }
        let low = code & 15;
        if *code < 0xf0 {
            let [a, b] = met.edges[met.edge.wrapping_sub(1 + usize::from(code >> 4)) & 15];
            let c = if low < most {
                let new = low == 0;
                let c = if new { next } else { met.corner(1 + usize::from(low)) };
                next = next.wrapping_add(u32::from(new));
                met.keep(c, new);
                c
            } else {
                last = match low {
                    13 => last.wrapping_sub(1),
                    14 => last.wrapping_add(1),
                    _ => last.wrapping_add(difference(varint(source, &mut at)?)),
                };
                met.keep(last, true);
                last
            };
            met.keep_edge(c, b);
            met.keep_edge(a, c);
            out.extend([a, b, c]);
            continue;
        }
        // Three corners of its own: two are named by a byte, of the table or following.
        let (whole, pair) = if *code < 0xfe {
            (false, table[usize::from(low)])
        } else {
            at += 1;
            (true, source[at - 1])
        };
        if whole && pair == 0 {
            next = 0;
        }
        let first = if *code == 0xff { 15 } else { 0 };
        let codes = [first, pair >> 4, pair & 15];
        let mut corners = [0u32; 3];
        // Every new corner is counted first, and those written whole read after.
        for (corner, code) in corners.iter_mut().zip(codes) {
            *corner = match code {
                0 => {
                    next = next.wrapping_add(1);
                    next.wrapping_sub(1)
                }
                back => met.corner(usize::from(back)),
            };
        }
        if whole {
            for (corner, _) in corners.iter_mut().zip(codes).filter(|(_, code)| *code == 15) {
                last = last.wrapping_add(difference(varint(source, &mut at)?));
                *corner = last;
            }
        }
        for (corner, code) in corners.into_iter().zip(codes) {
            met.keep(corner, code == 0 || (whole && code == 15));
        }
        let [a, b, c] = corners;
        met.keep_edge(b, a);
        met.keep_edge(c, b);
        met.keep_edge(a, c);
        out.extend(corners);
    }
    (at == end).then_some(out)
}

/// Indices in any order: each a difference from one of the two last baselines.
fn sequence(source: &[u8], count: usize) -> Option<Vec<u32>> {
    if source.len() < 1 + count + 4 || source[0] & 0xf0 != 0xd0 || source[0] & 0x0f > 1 {
        return None;
    }
    let end = source.len() - 4;
    let mut at = 1;
    let mut last = [0u32; 2];
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if at >= end {
            return None;
        }
        let value = varint(source, &mut at)?;
        let baseline = &mut last[(value & 1) as usize];
        *baseline = baseline.wrapping_add(difference(value >> 1));
        out.push(*baseline);
    }
    (at == end).then_some(out)
}

// The filters: numbers made small by a rule before they were packed, made again here.

/// A number as the nearest whole one, halves away from zero.
fn rounded(value: f32) -> i32 {
    (value + if value >= 0.0 { 0.5 } else { -0.5 }) as i32
}

/// A unit vector from two octahedral numbers and what 1 was written as, its length `most`.
fn unfolded([x, y, one]: [f32; 3], most: f32) -> [i32; 3] {
    let z = one - x.abs() - y.abs();
    let fold = if z >= 0.0 { 0.0 } else { z };
    let x = x + if x >= 0.0 { fold } else { -fold };
    let y = y + if y >= 0.0 { fold } else { -fold };
    let scale = most / (x * x + y * y + z * z).sqrt();
    [x, y, z].map(|part| rounded(part * scale))
}

fn octahedral8(bytes: &mut [u8]) {
    for four in bytes.as_chunks_mut::<4>().0 {
        let given = [four[0], four[1], four[2]].map(|part| f32::from(part as i8));
        for (part, value) in four.iter_mut().zip(unfolded(given, 127.0)) {
            *part = value as u8;
        }
    }
}

/// Four whole numbers of sixteen bits.
fn shorts(eight: &[u8; 8]) -> [i16; 4] {
    std::array::from_fn(|at| i16::from_le_bytes([eight[at * 2], eight[at * 2 + 1]]))
}

fn octahedral16(bytes: &mut [u8]) {
    for eight in bytes.as_chunks_mut::<8>().0 {
        let [x, y, one, _] = shorts(eight).map(f32::from);
        for (at, value) in unfolded([x, y, one], 32767.0).into_iter().enumerate() {
            eight[at * 2..at * 2 + 2].copy_from_slice(&(value as i16).to_le_bytes());
        }
    }
}

/// A turn from its three smaller parts; the low two bits of the fourth number say which
/// part was left out, the rest of it what 1 was written as.
fn quaternion(bytes: &mut [u8]) {
    let half = 1.0 / 2.0f32.sqrt();
    for eight in bytes.as_chunks_mut::<8>().0 {
        let given = shorts(eight);
        let scale = half / f32::from(given[3] | 3);
        let [x, y, z] = [given[0], given[1], given[2]].map(|part| f32::from(part) * scale);
        let square = 1.0 - x * x - y * y - z * z;
        let w = if square >= 0.0 { square } else { 0.0 }.sqrt();
        let left_out = (given[3] & 3) as usize;
        for (after, part) in [w, x, y, z].into_iter().enumerate() {
            let at = (left_out + after) & 3;
            let value = rounded(part * 32767.0) as i16;
            eight[at * 2..at * 2 + 2].copy_from_slice(&value.to_le_bytes());
        }
    }
}

/// Floats written as a whole number of 24 bits and a power of two of 8.
fn exponential(bytes: &mut [u8]) {
    for four in bytes.as_chunks_mut::<4>().0 {
        let given = i32::from_le_bytes(*four);
        let (mantissa, exponent) = ((given << 8) >> 8, given >> 24);
        let power = f32::from_bits(((exponent + 127) as u32) << 23);
        *four = (power * mantissa as f32).to_le_bytes();
    }
}

#[cfg(test)]
#[path = "meshopt_tests.rs"]
mod tests;
