//! A ground file's schema (`NAME.ground.toml`, which a `Ground` names): the keys the
//! cook reads (`frost_assets::ground::KEYS`), each with what is written at it.

use frost_assets::ground::{KEYS, LAYERS, LAYER_KEYS};
use serde_json::{json, Map, Value};

/// What is written at a key of a ground file or of one of its layers. Each description
/// is a piece of the reference's own sentence about the file (`frost reference 3d`), which a
/// test holds it to: reworded there, it fails here.
fn kind(key: &str) -> Value {
    let said = |kind: Value, about: &str| {
        let mut kind = kind;
        kind["description"] = about.into();
        kind
    };
    let pair = json!({"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2});
    match key {
        "heights" => said(
            json!({"type": "string"}),
            "a grey PNG beside it, 16 bits a sample or 8, square, its side even and from 4 to 1024 samples, row 0 at -z",
        ),
        "size" => said(pair, "metres across x and z"),
        "low" => said(json!({"type": "number", "default": 0.0}), "the heights of black and white"),
        "high" => said(json!({"type": "number", "default": 1.0}), "the heights of black and white"),
        "layers" => said(
            json!({"type": "array", "maxItems": LAYERS}),
            "draws it in pictures, each repeating every `tile` metres over x and z, in place of its `color`",
        ),
        "image" => json!({"type": "string"}),
        "tile" => said(json!({"type": "number", "default": 1.0}), "each repeating every `tile` metres over x and z"),
        "height" => said(pair, "by the height in the world"),
        "slope" => said(pair, "by the slope in degrees (of the drawn surface, its normal mixed across each triangle)"),
        // A key the cook reads and this does not know says nothing rather than the wrong thing.
        _ => json!({}),
    }
}

/// The schema of a ground file.
pub fn ground() -> Value {
    let keys = |names: &[&str]| {
        names.iter().map(|name| ((*name).to_owned(), kind(name))).collect::<Map<String, Value>>()
    };
    let mut top = keys(&KEYS);
    top["layers"]["items"] = json!({"type": "object", "required": ["image"], "properties": keys(&LAYER_KEYS), "additionalProperties": false});
    json!({
        "$schema": "http://json-schema.org/draft-04/schema#",
        "title": "A Coldwave ground file",
        "x-frost": {"kind": "ground"},
        "type": "object",
        "required": ["heights", "size"],
        "properties": top,
        "additionalProperties": false
    })
}
