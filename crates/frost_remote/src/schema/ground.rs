//! A ground file's schema (`NAME.ground.toml`, which a `Ground` names): the keys the
//! cook reads (`frost_assets::ground::KEYS`), each with what is written at it.

use frost_assets::ground::{painted::MOST, KEYS, LAYER_KEYS};
use serde_json::{json, Map, Value};

/// What is written at a key of a ground file or of one of its layers. Each description
/// is a piece of the reference's own sentence about the file (`frost reference ground`), which a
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
            "a grey PNG beside it, 16 bits a sample or 8, square, its side from 4 to 4096 samples, row 0 at -z",
        ),
        "size" => said(pair, "metres across x and z"),
        "low" => said(json!({"type": "number", "default": 0.0}), "the heights of black and white"),
        "high" => said(json!({"type": "number", "default": 1.0}), "the heights of black and white"),
        "layers" => said(
            json!({"type": "array", "maxItems": MOST}),
            "draws it in pictures, each repeating every `tile` metres over x and z, in place of its `color`",
        ),
        "image" => json!({"type": "string"}),
        "tile" => said(json!({"type": "number", "default": 1.0}), "each repeating every `tile` metres over x and z"),
        "height" => said(pair, "by the height in the world"),
        "slope" => said(pair, "by the slope in degrees (of the drawn surface, its normal mixed across each triangle)"),
        "mask" => said(json!({"type": "string"}), "a grey PNG of the heights' size: how much it covers there, in place of a slope or height"),
        "normal" => said(json!({"type": "string"}), "tangent space, green up"),
        "surface" => said(json!({"type": "string"}), "occlusion, roughness and height in red, green and blue"),
        "triplanar" => said(json!({"type": "boolean", "default": false}), "read from three sides, for a cliff"),
        "blend" => said(
            json!({"type": "number", "minimum": 0, "maximum": 1}),
            "how deep the pictures' heights blend the layers' edges, 0 to 1",
        ),
        "variation" => said(
            json!({"type": "number", "minimum": 0, "maximum": 1}),
            "how much the colour varies over tens of metres, against tiling",
        ),
        "wide" => said(
            json!({"type": "integer", "minimum": 2, "maximum": 64}),
            "from afar each layer's pictures are read that many times as wide",
        ),
        "tints" => said(
            json!({"type": "array", "minItems": 2, "maxItems": 2}),
            "its colour times the first to the second, red, green and blue each from 0 to 2.55, in patches tens of metres across",
        ),
        "tinted" => said(json!({"type": "boolean", "default": true}), "keeps its own colour"),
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
