//! `frost_core` is layer 0 of Coldwave: the world and the component schema.
//!
//! Components are declared at run time from a [`Schema`], so the inspector, the scene
//! format, script bindings and the protocol can all be generated from one description.
//! Values are stored in packed columns, one per field.
//!
//! A [`World`] is the whole simulation state: entities and components, what scripts keep
//! between steps ([`Data`]), the meshes they build ([`Built`]) and the random source.
//! Cloning it is a snapshot, assigning the clone back is a rollback, and
//! [`World::checksum`] covers all of it.

mod acts;
mod arena;
mod at_once;
mod blame;
mod blend;
mod bones;
mod built;
pub mod bytes;
mod column;
mod data;
mod decal;
mod display;
#[cfg(feature = "specks")]
mod emitter;
#[cfg(not(feature = "specks"))]
#[path = "emitter/none.rs"]
mod emitter;
mod error;
mod event;
mod eyes;
mod fades;
mod feet;
mod follow;
mod fur;
mod gaze;
mod hands;
mod input;
mod matrix;
mod matrix_place;
pub mod meant;
mod mouse_look;
mod nav;
mod net;
mod page;
mod parent;
mod pose;
mod queries;
pub mod reach;
mod ribbon;
mod rows;
mod saves;
mod schema;
mod screen;
mod shake;
mod sound;
mod space;
mod spin;
mod stream;
mod swing;
mod time;
mod tints;
pub mod wind;
mod world;

pub use acts::{act, acts_schema, Acts, Go, Order, State, Test, When, ACTS};
pub use at_once::{at_once_schema, AtOnce, AT_ONCE};
pub use blame::{Change, Gone, Writer, WriterKind, HISTORY};
pub use blend::Blend;
pub use bones::{bone_schema, Fitted, Skeleton};
pub use built::{mesh_name_refused, Built, MESHES, MESH_CORNERS, MESH_TRIANGLES};
pub use data::{bits, bits32, numbers_text, text_numbers, Data, DataKey, Entries, Word};
pub use decal::{decal_schema, decals, DECAL};
pub use display::{Display, Tiers, FPS_MOST, SCALE_LEAST, TIERS_MOST};
pub use emitter::{age, emit, BURST, EMITTER, MOST_SPECKS};
#[cfg(feature = "specks")]
pub use emitter::{
    burst_schema, burst_sheet, emitter_schema, specks, Face, Speck, Specks, FACES, TRAIL_POINTS,
};
pub use error::WorldError;
pub use event::{Event, EventId};
pub use eyes::{for_schema, Eyes, FOR};
pub use fades::fades_under;
pub use feet::{feet, foot, foot_schema, ground_under, spatial, FOOT};
pub use follow::{follow, follow_schema, follow_schema_2d, FOLLOW};
pub use fur::{fur_schema, FUR};
pub use gaze::{gaze, gaze_schema, gazes, lids, Sight, EYES, GAZE};
pub use hands::{hand, hand_schema, hands, HAND};
pub use input::{input_keys, ActionId, InputFrame, InputKey, InputMap, Marks, PlayerId};
pub use matrix::{linear_of, srgb_byte, Mat4};
pub use mouse_look::{mouse_look_schema, MOUSE_LOOK};
pub use nav::{
    nav_answer, nav_ask, nav_cancel, nav_look, nav_next, nav_take, nav_waiting, NavAsk, NavPath, NavTaken,
    NAV,
};
pub use net::{NetPhase, NetRequest, NetState};
pub use page::{PageSaid, PageWord};
pub use parent::{mirrored, parent_schema, Place, Written, DEEPEST, PARENT};
pub use pose::{
    gait_schema, layer_schema, pose, pose_entities, pose_schema, unbegun, PoseEvents, GAIT, LAYER, POSE,
};
#[cfg(feature = "physics3d")]
pub use queries::JointState3d;
pub use queries::{
    ask_focus, Focused, GroundAt, Grounds, Mass, Mass3d, Probe3d, Queries, RayHit, RayHit3d, TextMeasure,
    Wheel3d, FRAME_BACKGROUND, PHYSICS_PAUSED, UI_FOCUS,
};
pub use ribbon::{ribbon_points, ribbon_schema, ribbons, RibbonPoint, RIBBON, RIBBON_POINTS};
pub use rows::{Rows, RowsMut};
pub use saves::Saves;
pub use schema::{Field, FieldType, Given, Presets, Range, Role, Schema, Value};
pub use screen::{screen_project, screen_ray, seen};
pub use shake::{shake, shake_schema, SHAKE};
pub use sound::{low_pass, Haptic, LoopState, SoundRequest, HEARING};
pub use space::{Space, TRANSFORM_3D};
pub use spin::{spin, spin_schema, SPIN};

/// Quaternions for 3D turns, the same bits on every machine: see `space.rs`.
pub mod quat {
    pub use crate::space::{angle, fields, look, mul, rotate, slerp, turn, unit, Quat};
}
pub use swing::{
    swing_holds, swing_joints, swing_schema, SwingFeel, SwingPart, SwingRod, SwingStep, Swings, Swung, SWING,
};
pub use time::{FixedTime, Rng};
pub use tints::{format_tints, parse_tints, TintError, TintKey};
pub use wind::Wind;
pub use world::{
    distrust_versions, ComponentId, Elsewhere, Entity, Handle, Moment, Owed, Part, Taken, World,
};

pub use stream::{stream_hold, stream_loaded, stream_row, stream_state, Cell, Stream, StreamStep};

/// The maths that gives the same bits on every machine: gameplay, transforms and all else a
/// world is worked out with. `f64::sin`, `hypot` and their kin are the machine's own C
/// library, and no two of those agree in the last digit: no crate a world is worked out in
/// may call one (held by `frost_cli`'s `layering` test).
pub mod math {
    pub use libm::{acos, atan2, cos, exp, log10, pow, sin};

    /// The square root of `x`: the processor's own instruction, which every machine and
    /// WebAssembly round the one correct way, so the bits are the same everywhere. (`libm`'s
    /// uses it on arm64 and x64 too, but works it out by hand in a browser, where it took
    /// 7 % of a large game's frame.)
    #[inline]
    pub fn sqrt(x: f64) -> f64 {
        x.sqrt()
    }
}
