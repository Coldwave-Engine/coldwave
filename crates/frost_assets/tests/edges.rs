//! Image refusal and material sampler regression tests.
#![cfg(feature = "cook")]
use frost_assets::{cook_uncached, Model};
fn cook(bytes: &[u8]) -> Result<Vec<u8>, String> {
    cook_uncached("model.gltf", bytes, "desktop", &|name| Err(name.to_owned())).unwrap()
}
#[test]
fn a_damaged_jpeg_inside_a_data_uri_is_a_named_error_not_a_white_texture() {
    // Two markers and no picture: a JPEG is read now, and this one cannot be.
    let error = cook(br#"{"asset":{"version":"2.0"},"images":[{"name":"Chessboard","uri":"data:image/jpeg;base64,/9j/2Q=="}]}"#).unwrap_err();
    assert!(error.contains("its picture 0 inside it is a JPEG file that ends inside its header"), "{error}");
    assert_eq!(frost_assets::refusal_code(&error), "E0534");
}
#[test]
fn an_embedded_damaged_jpeg_and_a_broken_png_are_refused() {
    for bytes in [&[0xff, 0xd8, 0xff, 0xd9][..], b"broken PNG".as_slice()] {
        let mut json = format!(r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{}}}],"bufferViews":[{{"buffer":0,"byteLength":{}}}],"images":[{{"name":"board","bufferView":0,"mimeType":"image/jpeg"}}]}}"#, bytes.len(), bytes.len()).into_bytes();
        while json.len() % 4 != 0 {
            json.push(b' ');
        }
        let mut bin = bytes.to_vec();
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let mut glb = b"glTF".to_vec();
        for word in [2, (28 + json.len() + bin.len()) as u32, json.len() as u32, 0x4e4f534a] {
            glb.extend(word.to_le_bytes());
        }
        glb.extend(json);
        glb.extend((bin.len() as u32).to_le_bytes());
        glb.extend(0x004e4942u32.to_le_bytes());
        glb.extend(bin);
        let error = cook(&glb).unwrap_err();
        assert!(error.contains("its picture 0 ") && error.contains("JPEG"), "{error}");
    }
}
#[test]
fn separate_texture_samplers_survive_cooking_and_roundtrip() {
    let bytes = cook(br#"{"asset":{"version":"2.0"},"images":[{"uri":"tile.png"}],
        "samplers":[{"wrapS":33071,"wrapT":33648,"magFilter":9728,"minFilter":9984},{"minFilter":9729}],
        "textures":[{"source":0,"sampler":0},{"source":0,"sampler":1}],
        "materials":[{"doubleSided":true,"pbrMetallicRoughness":{"baseColorTexture":{"index":0}},"normalTexture":{"index":1}}]}"#).unwrap();
    let model = Model::from_bytes(&bytes).unwrap();
    assert_eq!(model.materials[0].samplers[0], [33071, 33648, 9728, 9984]);
    assert_eq!(model.materials[0].samplers[2], [10497, 10497, 9729, 9729]);
    assert!(model.materials[0].double_sided);
    assert_eq!(Model::from_bytes(&model.to_bytes()).unwrap(), model);
}
#[test]
fn a_sampler_typo_does_not_silently_become_repeat_linear() {
    let error = cook(br#"{"asset":{"version":"2.0"},"images":[{"uri":"tile.png"}],"textures":[{"source":0,"sampler":0}],"samplers":[{"wrapS":123}]}"#).unwrap_err();
    assert!(error.contains("sampler wrapS 123"), "{error}");
}
