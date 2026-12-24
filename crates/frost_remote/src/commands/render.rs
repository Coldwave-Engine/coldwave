//! `render.passes`: the frame graph as it runs, read from the project's graph compiled the
//! way the device compiles it, so it needs no graphics device. And what `blame.pixel`
//! adds from it: the passes a pixel of the frame came through.

use frost_gfx::graph::{Compiled, Format, PipelineKind, Size, Step, Work};
use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

fn format(format: Format) -> &'static str {
    match format {
        Format::Rgba8 => "rgba8",
        Format::Rgba16Float => "rgba16f",
        Format::Depth => "depth",
        Format::Stencil => "stencil",
    }
}

fn size(size: Size) -> Value {
    match size {
        Size::Frame => json!("frame"),
        Size::Divided(by) => json!(format!("frame/{by}")),
        Size::Pixels(pixels) => json!(pixels),
    }
}

/// A layer bound, or null for no bound.
fn bound(layer: i32) -> Value {
    match layer {
        i32::MIN | i32::MAX => Value::Null,
        layer => json!(layer),
    }
}

fn step(step: &Step, steps: &[Step]) -> Value {
    let (into, read) = &step.names;
    let mut pass = json!({
        "name": step.name,
        "into": into,
        "read": read,
        "clears": step.clear,
        "bars": step.bars,
        "pipeline": step.pipeline,
        "depth": step.depth.map(|(slot, _)| slot),
    });
    match &step.work {
        Work::Layers { from, to } => {
            pass["draws"] = json!("layers");
            pass["from"] = bound(*from);
            pass["to"] = bound(*to);
        }
        Work::Outline { from, to, ring, threshold, strength } => {
            pass["draws"] = json!("outline");
            pass["from"] = bound(*from);
            pass["to"] = bound(*to);
            pass["ink"] = json!(ring.ink);
            pass["rim"] = json!(ring.rim);
            pass["widths"] = json!(ring.widths);
            pass["threshold"] = json!(threshold);
            pass["strength"] = json!(strength);
        }
        Work::Effect { name, threshold, strength } => {
            pass["effect"] = json!(name);
            pass["threshold"] = json!(threshold);
            pass["strength"] = json!(strength);
        }
        Work::Meshes => pass["draws"] = json!("meshes"),
        Work::Sky => {
            pass["draws"] = json!("sky");
            if let Some(at) = step.within {
                pass["within"] = json!(steps[at].name);
            }
        }
        Work::Distance => pass["draws"] = json!("distance"),
        Work::Mirror { y, materials } => {
            pass["draws"] = json!("mirror");
            pass["y"] = json!(y);
            pass["materials"] = json!(materials);
        }
    }
    pass
}

/// `render.reflections`: every reflection probe traced again whole in the next frame drawn,
/// where the game keeps its light live.
pub(crate) fn render_reflections(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    #[cfg(feature = "baked")]
    let probes = session.game.painter.recapture_reflections();
    #[cfg(not(feature = "baked"))]
    let probes: Option<usize> = None;
    Ok(json!({"step": session.steps(), "live": probes.is_some(), "probes": probes.unwrap_or(0)}))
}

pub(crate) fn render_passes(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    let compiled = session.game.painter.compiled();
    let targets: Vec<Value> = session
        .game
        .painter
        .graph()
        .targets
        .iter()
        .map(|target| {
            let slot = compiled.targets.iter().find(|(name, _)| *name == target.name).map(|(_, slot)| *slot);
            let shares: Vec<&str> = compiled
                .targets
                .iter()
                .filter(|(name, other)| Some(*other) == slot && *name != target.name)
                .map(|(name, _)| name.as_str())
                .collect();
            json!({
                "name": target.name,
                "format": format(target.format),
                "size": size(target.size),
                "texture": slot,
                "shares": shares,
            })
        })
        .collect();
    let pipelines: Vec<Value> = compiled
        .pipelines
        .iter()
        .map(|kind| match kind {
            PipelineKind::Quads(into) => json!({"draws": "quads", "format": format(*into)}),
            PipelineKind::Effect(name, into, _) => json!({"effect": name, "format": format(*into)}),
            PipelineKind::Shapes(into) => json!({"draws": "shapes", "format": format(*into)}),
            PipelineKind::Mixed(into) => json!({"draws": "mixed", "format": format(*into)}),
            PipelineKind::Pixel(into) => json!({"draws": "pixels", "format": format(*into)}),
            PipelineKind::Masked(into, _) => json!({"draws": "masked", "format": format(*into)}),
            PipelineKind::Lit(into, pixel) => {
                json!({"draws": "lit", "format": format(*into), "pixel": pixel})
            }
            PipelineKind::Meshes(into, depth, material, _)
            | PipelineKind::Distance(into, depth, material) => {
                let named = material.checked_sub(1).and_then(|at| compiled.materials.get(at as usize));
                let material = named.map(|material| material.name.as_str());
                let draws = if matches!(kind, PipelineKind::Meshes(..)) { "meshes" } else { "distance" };
                json!({"draws": draws, "format": format(*into), "depth": depth, "material": material})
            }
            PipelineKind::Sprite(into, material) => {
                let named = material.checked_sub(1).and_then(|at| compiled.materials.get(at as usize));
                let material = named.map(|material| material.name.as_str());
                json!({"draws": "sprites", "format": format(*into), "material": material})
            }
            PipelineKind::Sky(into, _) => json!({"draws": "sky", "format": format(*into)}),
            PipelineKind::Ring(into) => json!({"draws": "outline", "format": format(*into)}),
            PipelineKind::Specks(into, depth) => {
                json!({"draws": "specks", "format": format(*into), "depth": depth})
            }
        })
        .collect();
    // What each pass cost the last picture drawn, when one was drawn with this graph.
    let drawn = session.pass_draws();
    let drawn = (drawn.len() == compiled.steps.len()).then_some(drawn);
    let took = session.pass_times();
    let took = (took.len() == compiled.steps.len()).then_some(took);
    // And on the graphics card, in the latest frame whose times are back.
    let gpu = crate::profiling::latest_passes();
    let passes: Vec<Value> = compiled
        .steps
        .iter()
        .enumerate()
        .map(|(at, each)| {
            let mut pass = step(each, &compiled.steps);
            pass["draw_calls"] = json!(drawn.map(|drawn| drawn[at]));
            pass["cpu_ms"] = json!(took.map(|took| took[at]));
            let gpu = gpu
                .iter()
                .find(|(name, _)| *name == each.name)
                .map(|(_, ns)| crate::commands::milliseconds(*ns));
            pass["gpu_ms"] = json!(gpu);
            pass
        })
        .collect();
    Ok(json!({
        "step": session.steps(),
        "declared": session.game.painter.declared(),
        "passes": passes,
        "culled": compiled.culled,
        "targets": targets,
        "textures": compiled.slots.len(),
        "pipelines": pipelines,
    }))
}

/// The passes a pixel of the frame came through, the last first: each pass with the
/// pixel of its own target that is the same place (fewer for a smaller target).
pub(crate) fn through(compiled: &Compiled, frame: (u32, u32), (x, y): (u32, u32)) -> Vec<Value> {
    let place = |size: Option<Size>| match size {
        None | Some(Size::Frame) => (x, y),
        Some(Size::Divided(by)) => (x / by, y / by),
        Some(Size::Pixels(pixels)) => (
            (u64::from(x) * u64::from(pixels) / u64::from(frame.0.max(1))) as u32,
            (u64::from(y) * u64::from(pixels) / u64::from(frame.1.max(1))) as u32,
        ),
    };
    compiled
        .steps
        .iter()
        .rev()
        .map(|step| {
            let (x, y) = place(step.into.map(|slot| compiled.slots[slot].1));
            let mut pass =
                json!({"name": step.name, "into": step.names.0, "read": step.names.1, "x": x, "y": y});
            match &step.work {
                Work::Layers { .. } => pass["draws"] = json!("layers"),
                Work::Outline { .. } => pass["draws"] = json!("outline"),
                Work::Meshes => pass["draws"] = json!("meshes"),
                Work::Sky => pass["draws"] = json!("sky"),
                Work::Distance => pass["draws"] = json!("distance"),
                Work::Mirror { .. } => pass["draws"] = json!("mirror"),
                Work::Effect { name, .. } => pass["effect"] = json!(name),
            }
            pass
        })
        .collect()
}
