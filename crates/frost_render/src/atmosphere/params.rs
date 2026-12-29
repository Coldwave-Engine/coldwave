//! Authored atmosphere parameters, resolved from one preset and explicit overrides.
use frost_core::{ComponentId, World};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Params {
    pub time: f32,
    pub turn: f32,
    pub altitude: f64,
    pub turbidity: f64,
    pub albedo: f64,
    pub tint: [f64; 3],
    pub coverage: [f64; 2],
    pub density: [f64; 2],
    pub height: [f64; 2],
    pub wind: [f64; 2],
    pub seed: u64,
    /// Whether the low clouds are of the soft form (`Sky.clouds = "soft"`).
    pub soft: bool,
    pub phase: f64,
    /// How bright the night is: the moonlight and the night sky's own light, 1 as drawn.
    pub night: f64,
    pub picture: String,
    pub distance: f32,
    pub haze_start: f32,
    /// How many times as much air is between the eye and a thing as its distance holds
    /// (`Sky.air`): a small world's far range in the haze of a large one's.
    pub air: f64,
    /// The land whose far shade the sky keeps (`Sky.land_shadow`); the renderer finds it.
    pub land: Option<super::land::Land>,
}

impl Params {
    pub fn read(world: &World, id: ComponentId, row: usize, eye: [f32; 3]) -> Option<Self> {
        let string = |name| world.column_str(id, name).expect("Sky schema")[row].as_str();
        if string("model") != "physical" && string("look").is_empty() && string("picture").is_empty() {
            return None;
        }
        let number = |name, default: f64| {
            let n = f64::from(world.column_f32(id, name).expect("Sky schema").at(row));
            if n.is_finite() && n >= 0.0 {
                n
            } else {
                default
            }
        };
        // Presets are data; explicit nonnegative numbers override them.
        let preset = match string("look") {
            "desert" => include_str!("looks/desert.txt"),
            "alpine" => include_str!("looks/alpine.txt"),
            "overcast" => include_str!("looks/overcast.txt"),
            "storm" => include_str!("looks/storm.txt"),
            _ => include_str!("looks/clear.txt"),
        };
        let mut v = [0.0; 5];
        for (slot, word) in v.iter_mut().zip(preset.split_whitespace()) {
            *slot = word.parse().expect("preset number");
        }
        let tint = world.column_i32(id, "tint").expect("Sky schema").at(row) as u32;
        let signed = |name, fallback| {
            let n = world.column_f32(id, name).expect("Sky schema").at(row);
            if n.is_finite() {
                n
            } else {
                fallback
            }
        };
        Some(Self {
            time: signed("time", 12.0),
            turn: signed("turn", 0.0),
            altitude: (number("altitude", 0.0) + f64::from(eye[1])).clamp(1.0, 50_000.0),
            turbidity: number("turbidity", v[0]).clamp(1.0, 10.0),
            albedo: number("albedo", v[1]).clamp(0.0, 0.95),
            tint: [16, 8, 0].map(|s| f64::from(frost_core::linear_of(((tint >> s) & 255) as u8))),
            coverage: [
                // Over 1 the low sheet closes over the whole sky (`deck.rs`).
                number("cloud_coverage", v[2]).clamp(0.0, 2.0),
                number("cirrus_coverage", v[3]).clamp(0.0, 1.0),
            ],
            density: [number("cloud_density", v[4]), number("cirrus_density", 0.3)]
                .map(|n| n.clamp(0.0, 4.0)),
            height: [number("cloud_height", 1800.0), number("cirrus_height", 8000.0)]
                .map(|n| n.clamp(100.0, 20_000.0)),
            wind: [f64::from(signed("wind_x", 8.0)), f64::from(signed("wind_z", 2.0))],
            soft: string("clouds") == "soft",
            seed: world.column_i32(id, "seed").expect("Sky schema").at(row) as u64,
            phase: number("moon_phase", 0.5).clamp(0.0, 1.0),
            night: number("night_light", 1.0).clamp(0.0, 4.0),
            picture: string("picture").to_owned(),
            haze_start: number("haze", 0.0) as f32,
            air: number("air", 1.0).clamp(0.0, 64.0),
            land: None,
            distance: if number("haze_far", 0.0) > 0.0 {
                number("haze_far", 0.0).max(1.0) as f32
            } else {
                100_000.0
            },
        })
    }
}
