//! The engine's emitter presets (`Emitter.preset`): each one layer of an effect, drawn
//! from the engine's effect sheet (`image = "effects"`) with the material's numbers and a
//! facing, so a game names one and changes what it wants beside it. An effect is a few of
//! them: a forge fire is `fire`, `embers` and `sparks`; a heavy blow is `impact`, `scorch`
//! and `sparks`, with a `Shake`. The numbers are for 3D, in metres; a 2D game scales `size`,
//! `speed` and `gravity` to its units.

use crate::schema::{Given, Presets};
use Given::{Number as N, Text as T};

/// The presets' names, in their order: the words of `Emitter.preset`.
pub(super) const NAMES: [&str; 6] = ["fire", "embers", "sparks", "impact", "scorch", "dissolve"];

/// What each gives.
pub(super) const PRESETS: Presets = &[
    // Licking flames over a bed: hot cores, a dark halo that holds them on pale stone,
    // eaten from the tip as they rise.
    (
        "fire",
        &[
            ("rate", N(22.0)),
            ("life", N(0.8)),
            ("speed", N(0.7)),
            ("spread", N(12.0)),
            ("gravity", N(0.8)),
            ("drag", N(0.5)),
            ("shape", T("box")),
            ("w", N(0.3)),
            ("h", N(0.05)),
            ("size", N(0.55)),
            ("size_end", N(0.2)),
            ("image", T("effects")),
            ("frame", T("flame")),
            ("colors", T("0xffb050 0xff5a12 0x8a1400")),
            ("alphas", T("0 1 1 0")),
            ("glow", N(1.6)),
            ("core", N(0.4)),
            ("shade", N(0.8)),
            ("erode_end", N(0.9)),
        ],
    ),
    // Motes that drift up on the heat, streaked along their flight, cooling from
    // yellow to a dull red as they go.
    (
        "embers",
        &[
            ("rate", N(10.0)),
            ("life", N(2.2)),
            ("speed", N(1.2)),
            ("spread", N(25.0)),
            ("gravity", N(0.9)),
            ("drag", N(0.6)),
            ("size", N(0.035)),
            ("size_end", N(0.015)),
            ("image", T("effects")),
            ("frame", T("spark")),
            ("face", T("velocity")),
            ("stretch", N(0.08)),
            ("colors", T("0xfff0b0 0xffa040 0xd23c08 0x3a0800")),
            ("alphas", T("1 1 0")),
            ("glow", N(3.0)),
            ("core", N(1.0)),
        ],
    ),
    // Fast, hot streaks that fall and die: a burst from `emit(thing, n)`, or a `rate`.
    (
        "sparks",
        &[
            ("life", N(0.6)),
            ("speed", N(6.0)),
            ("spread", N(40.0)),
            ("gravity", N(-9.8)),
            ("drag", N(1.5)),
            ("size", N(0.03)),
            ("size_end", N(0.01)),
            ("image", T("effects")),
            ("frame", T("streak")),
            ("face", T("velocity")),
            ("stretch", N(0.04)),
            ("colors", T("0xfff6d8 0xffb050 0xff5010")),
            ("alphas", T("1 1 0")),
            ("glow", N(4.0)),
            ("core", N(1.0)),
        ],
    ),
    // A strike's flash: a white-hot glow that opens and is eaten from its rim in a fifth
    // of a second. One speck: `emit(thing, 1)`.
    (
        "impact",
        &[
            ("life", N(0.22)),
            ("speed", N(0.0)),
            ("size", N(1.0)),
            ("size_end", N(2.2)),
            ("turn", N(360.0)),
            ("image", T("effects")),
            ("frame", T("disc")),
            ("colors", T("0xffffff 0xffc070 0xff6010")),
            ("alphas", T("1 0.6 0")),
            ("glow", N(5.0)),
            ("core", N(1.0)),
            ("erode_end", N(1.0)),
        ],
    ),
    // A crack burnt into the ground it lies on, step or slope, dissolving away over its
    // life. One speck: `emit(thing, 1)`.
    (
        "scorch",
        &[
            ("life", N(6.0)),
            ("speed", N(0.0)),
            ("size", N(1.6)),
            ("size_end", N(1.6)),
            ("turn", N(360.0)),
            ("image", T("effects")),
            ("frame", T("crack")),
            ("face", T("ground")),
            ("color", Given::Whole(0x050302)),
            ("color_end", Given::Whole(0x050302)),
            ("add", N(0.0)),
            ("shade", N(0.8)),
            ("erode_end", N(1.0)),
        ],
    ),
    // A grey puff that swells and breaks up along its dissolve map: dust, a thing
    // vanishing, smoke.
    (
        "dissolve",
        &[
            ("rate", N(4.0)),
            ("life", N(1.6)),
            ("speed", N(0.5)),
            ("spread", N(40.0)),
            ("gravity", N(0.3)),
            ("drag", N(1.0)),
            ("size", N(0.6)),
            ("size_end", N(1.1)),
            ("turn", N(360.0)),
            ("spin", N(20.0)),
            ("image", T("effects")),
            ("frame", T("puff")),
            ("color", Given::Whole(0x8c8680)),
            ("color_end", Given::Whole(0x5a5650)),
            ("add", N(0.0)),
            ("shade", N(0.3)),
            ("erode_end", N(1.0)),
        ],
    ),
];
