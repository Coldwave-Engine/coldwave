use super::*;
use serde_json::json;

/// A file with one packed view of these settings over `bytes`.
fn file(bytes: &[u8], mode: &str, stride: usize, count: usize) -> (Value, Vec<Vec<u8>>) {
    let root = json!({
        "bufferViews": [{"buffer": 1, "byteLength": stride * count, "extensions": {NAME: {
            "buffer": 0, "byteLength": bytes.len(), "byteStride": stride, "count": count, "mode": mode,
        }}}],
    });
    (root, vec![bytes.to_vec(), Vec::new()])
}

#[test]
fn a_packed_view_is_pointed_at_its_unpacked_bytes() {
    // Indices 0, 1, 2, 1: each its difference from the first baseline, twice over, and a
    // tail of four bytes.
    let packed = [0xd1, 0, 4, 4, 2, 0, 0, 0, 0];
    let (mut root, mut buffers) = file(&packed, "INDICES", 2, 4);
    unpack(&mut root, &mut buffers).unwrap();
    assert_eq!(buffers[2], [0, 0, 1, 0, 2, 0, 1, 0]);
    assert_eq!(
        (&root["bufferViews"][0]["buffer"], &root["bufferViews"][0]["byteOffset"]),
        (&json!(2), &json!(0))
    );
}

#[test]
fn a_damaged_view_says_which_and_why_with_its_code() {
    let whole = [0xd1u8, 0, 4, 4, 2, 0, 0, 0, 0];
    let mut header = whole;
    header[0] = 0xa7;
    let cases: [(&[u8], &str, usize, usize, &str); 6] = [
        (&whole[..8], "INDICES", 2, 4, "damaged"),
        (&header, "INDICES", 2, 4, "damaged"),
        (&whole, "TRIANGLES", 2, 4, "cannot be of the mode"),
        (&whole, "ATTRIBUTES", 6, 4, "cannot be of the mode"),
        (&whole, "SOMETHING", 2, 4, "is none the extension has"),
        (&whole, "ATTRIBUTES", 256, 1 << 40, "more than 1 GB"),
    ];
    for (bytes, mode, stride, count, why) in cases {
        let (mut root, mut buffers) = file(bytes, mode, stride, count);
        let said = unpack(&mut root, &mut buffers).unwrap_err();
        assert!(said.contains("bufferView 0") && said.contains(why), "{said}");
        assert_eq!(crate::refusal_code(&said), "E0537");
    }
}

// The packed bytes below are written by hand from what `vertexcodec.cpp` and
// `indexcodec.cpp` (meshoptimizer 0.25) read, not by its packer, and are no published
// vectors: the copy they were written against has none. A file meshoptimizer itself packed
// is what proves the port; these say what each branch does.

/// The table at the end of packed triangles, as the packer writes it.
const TABLE: [u8; 16] =
    [0x00, 0x76, 0x87, 0x56, 0x67, 0x78, 0xa9, 0x86, 0x65, 0x89, 0x68, 0x98, 0x01, 0x69, 0, 0];

#[test]
fn triangles_come_back_from_the_table_an_edge_a_byte_and_whole_corners() {
    // Three new corners by the table; an edge met and a new corner; two new and one written
    // whole (6, as +6 from 0); three written whole (each +1).
    let mut packed = vec![0xe1, 0xf0, 0x10, 0xfe, 0xff, 0xf0, 0x0c, 0xff, 2, 2, 2];
    packed.extend(TABLE);
    assert_eq!(triangles(&packed, 12).unwrap(), [0, 1, 2, 2, 1, 3, 4, 6, 5, 7, 8, 9]);
    // Version 0 reads the same codes here.
    packed[0] = 0xe0;
    assert_eq!(triangles(&packed, 12).unwrap(), [0, 1, 2, 2, 1, 3, 4, 6, 5, 7, 8, 9]);
    for cut in 0..packed.len() {
        assert_eq!(triangles(&packed[..cut], 12), None, "cut at {cut}");
    }
    packed[0] = 0xe2;
    assert_eq!(triangles(&packed, 12), None, "a version it does not know");
}

#[test]
fn a_triangle_names_a_corner_met_the_one_by_the_last_and_starts_again() {
    // After 0, 1, 2 the last edge is (0, 2). With it: corner 1, one before the last met;
    // then (edge (0, 1)) the corner one after the last written whole, which is 0: 1.
    let mut packed = vec![0xe1, 0xf0, 0x01, 0x0e];
    packed.extend(TABLE);
    assert_eq!(triangles(&packed, 9).unwrap(), [0, 1, 2, 0, 2, 1, 0, 1, 1]);
    // A byte of 0 that is not the table's starts the corners again from 0.
    let mut packed = vec![0xe1, 0xf0, 0xfe, 0x00];
    packed.extend(TABLE);
    assert_eq!(triangles(&packed, 6).unwrap(), [0, 1, 2, 0, 1, 2]);
}

/// Version 0 vertices of four bytes: the packed streams, then the tail of 32 bytes whose
/// last four are the vertex before the first.
fn version0(streams: &[u8], first: [u8; 4]) -> Vec<u8> {
    let mut packed = vec![0xa0];
    packed.extend(streams);
    packed.extend([0; 28]);
    packed.extend(first);
    packed
}

#[test]
fn vertices_of_version_0_come_back_from_groups_of_every_width() {
    let mut streams = vec![0]; // no bits: no difference
    streams.extend([1, 0b0110_0011, 0, 0, 0, 9]); // two bits: -1, +1, 0, and 3 says 9 follows
    streams.extend([2, 0x12, 0xf0, 0, 0, 0, 0, 0, 0, 0x20]); // four: -1, +1, and 15 says 32 follows
    streams.push(3); // eight
    streams.extend([2; 16]);
    let packed = version0(&streams, [10, 20, 30, 40]);
    let out = vertices(&packed, 16, 4).unwrap();
    let column = |at: usize| -> Vec<u8> { out.iter().skip(at).step_by(4).copied().collect() };
    assert_eq!(column(0), [10; 16]);
    assert_eq!(column(1)[..5], [19, 20, 20, 15, 15]);
    assert_eq!(column(1)[5..], [15; 11]);
    assert_eq!(column(2)[..4], [29, 30, 46, 46]);
    assert_eq!(column(3), (41..57).collect::<Vec<u8>>());
    for cut in 0..packed.len() {
        assert_eq!(vertices(&packed[..cut], 16, 4), None, "cut at {cut}");
    }
}

#[test]
fn a_second_block_goes_on_from_the_last_vertex_of_the_first() {
    // 257 vertices: a block of 256, sixteen groups a stream, and one of 1.
    let mut streams = vec![3, 0, 0, 0, 2];
    streams.extend([0; 15]);
    streams.extend([0; 12]);
    streams.extend([0; 4]);
    let out = vertices(&version0(&streams, [7, 8, 9, 10]), 257, 4).unwrap();
    assert_eq!(out, [8, 8, 9, 10].repeat(257));
}

/// Version 1 vertices of four bytes: the control byte and streams, then the tail of 24 bytes,
/// whose last five are the vertex before the first and how its four bytes were taken apart.
fn version1(streams: &[u8], first: [u8; 4], channel: u8) -> Vec<u8> {
    let mut packed = vec![0xa1];
    packed.extend(streams);
    packed.extend([0; 19]);
    packed.extend(first);
    packed.push(channel);
    packed
}

#[test]
fn vertices_of_version_1_come_back_from_every_control_and_channel() {
    // The four controls, the first byte's lowest: as it is, nothing, the widths 0 to 4, the widths 1 to 8.
    let mut streams = vec![0b01_00_10_11];
    streams.extend([2; 16]);
    streams.extend([1, 0b101, 0, 2, 4]); // one bit: a 1 says a byte follows, +1 and +2
    streams.push(3); // eight bits of the second table
    streams.extend([1; 16]);
    let out = vertices(&version1(&streams, [0, 50, 60, 100], 0), 16, 4).unwrap();
    assert_eq!(out[..12], [1, 50, 61, 99, 2, 50, 61, 98, 3, 50, 63, 97]);
    assert_eq!(out[60..], [16, 50, 63, 84]);

    // Two numbers of sixteen bits: the carry goes from the low byte to the high.
    let pairs = [0xff, 2, 4, 0, 1, 1, 0, 0, 0];
    let out = vertices(&version1(&pairs, [0xff, 0, 5, 0], 1), 2, 4).unwrap();
    assert_eq!(out, [0, 1, 4, 0, 0x82, 1, 4, 0]);

    // One of thirty-two, as what differs, turned by four bits.
    let whole = [0xff, 0x10, 0, 0, 0, 0, 0, 0, 0];
    let out = vertices(&version1(&whole, [0x0f, 0, 0, 0], 0x42), 2, 4).unwrap();
    assert_eq!(out, [0x0e, 0, 0, 0, 0x0e, 0, 0, 0]);

    assert_eq!(vertices(&version1(&whole, [0; 4], 3), 2, 4), None, "a channel it does not know");
}

#[test]
fn the_filters_make_unit_vectors_turns_and_floats_again() {
    let mut eight = [0, 0, 127, 9, 127, 0, 127, 9, 100, 100, 127, 9];
    octahedral8(&mut eight);
    // The last lies past the fold: (27, 27, -73) made 127 long.
    assert_eq!(eight, [0, 0, 127, 9, 127, 0, 0, 9, 42, 42, (-113i8) as u8, 9]);

    let bytes = |parts: &[i16]| -> Vec<u8> { parts.iter().flat_map(|part| part.to_le_bytes()).collect() };
    let mut sixteen = bytes(&[0, 0, 32767, 5, -32767, 0, 32767, 5]);
    octahedral16(&mut sixteen);
    assert_eq!(sixteen, bytes(&[0, 0, 32767, 5, -32767, 0, 0, 5]));

    // No turn with the last part left out, then a quarter turn with the first left out.
    let mut turns = bytes(&[0, 0, 0, 32767, 32767, 0, 0, 32764]);
    quaternion(&mut turns);
    assert_eq!(turns, bytes(&[0, 0, 0, 32767, 23170, 23170, 0, 0]));

    let mut floats: Vec<u8> = [0xff00_0003u32, 0x02ff_fffb, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
    exponential(&mut floats);
    assert_eq!(floats, [1.5f32, -20.0, 0.0].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
}

#[test]
fn a_quantized_model_with_packed_triangles_and_no_fallback_bytes_is_read() {
    let mut bin = vec![0xe1, 0xf0];
    bin.extend(TABLE);
    bin.resize(20, 0);
    // Three corners of sixteen bits a number, with two bytes between, as quantizers write them.
    for corner in [[0i16, 0, 0, 0], [200, 0, 0, 0], [0, -400, 0, 0]] {
        bin.extend(corner.iter().flat_map(|part| part.to_le_bytes()));
    }
    let file = json!({
        "asset": {"version": "2.0"},
        "extensionsUsed": ["EXT_meshopt_compression", "KHR_mesh_quantization"],
        "extensionsRequired": ["EXT_meshopt_compression", "KHR_mesh_quantization"],
        "buffers": [
            {"byteLength": bin.len(), "uri": "tri.bin"},
            {"byteLength": 6, "extensions": {NAME: {"fallback": true}}},
        ],
        "bufferViews": [
            {"buffer": 1, "byteLength": 6, "extensions": {NAME: {
                "buffer": 0, "byteLength": 18, "byteStride": 2, "count": 3, "mode": "TRIANGLES",
            }}},
            {"buffer": 0, "byteOffset": 20, "byteLength": 24, "byteStride": 8},
        ],
        "accessors": [
            {"bufferView": 0, "componentType": 5123, "count": 3, "type": "SCALAR"},
            {"bufferView": 1, "componentType": 5122, "count": 3, "type": "VEC3"},
        ],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 1}, "indices": 0}]}],
        "nodes": [{"mesh": 0, "scale": [0.01, 0.01, 0.01]}],
    });
    let beside = |name: &str| if name == "tri.bin" { Ok(bin.clone()) } else { Err(format!("no {name}")) };
    let gltf = crate::gltf::read(file.to_string().as_bytes(), &beside).unwrap();
    let primitive = &gltf.meshes[0].primitives[0];
    assert_eq!(primitive.indices, [0, 1, 2]);
    assert_eq!(primitive.positions, [[0.0; 3], [200.0, 0.0, 0.0], [0.0, -400.0, 0.0]]);
    assert_eq!(gltf.placed[0].matrix[0], 0.01, "the node's scale is what makes them metres");
    assert_eq!(crate::gltf::buffer_files(file.to_string().as_bytes()), ["tri.bin"]);
}

/// `fixtures/crowd/art/figure.glb` as an asset packer of ours (its commit 95133ab8) packed it: 51 views, the triangles, the
/// vertices, the three filters. Each unpacks to the bytes meshoptimizer's own C++ gives, whose
/// hashes were taken from it and kept (`figure_packed.sha256` says how it was built), so the
/// proof needs no C++ here.
#[test]
fn every_view_a_packer_packed_unpacks_to_meshoptimizer_s_own_bytes() {
    let file = include_bytes!("../tests/data/figure_packed.glb");
    let kept: Vec<&str> = include_str!("../tests/data/figure_packed.sha256")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .collect();
    let (json, bin) = crate::gltf::glb(file).unwrap();
    let mut root: Value = serde_json::from_slice(&json).unwrap();
    // The file's own bytes, and its fallback buffer, which has none.
    let mut buffers = vec![bin.unwrap(), Vec::new()];
    unpack(&mut root, &mut buffers).unwrap();
    let got: Vec<String> = buffers[2..].iter().map(|bytes| crate::sha256::sha256(bytes)).collect();
    assert_eq!((got.len(), kept.len()), (51, 51));
    for (at, (got, kept)) in got.iter().zip(&kept).enumerate() {
        assert_eq!(got.trim_start_matches("sha256:"), *kept, "packed view {at}");
    }
}

#[test]
fn a_model_packed_with_draco_is_refused_saying_how_to_pack_it() {
    let file = json!({
        "asset": {"version": "2.0"},
        "extensionsRequired": ["KHR_mesh_quantization", "KHR_draco_mesh_compression"],
    });
    let said = crate::gltf::read(file.to_string().as_bytes(), &|name| Err(name.to_owned())).unwrap_err();
    assert!(said.contains("Draco") && said.contains("gltfpack -i MODEL.glb -o PACKED.glb -cc"), "{said}");
}
