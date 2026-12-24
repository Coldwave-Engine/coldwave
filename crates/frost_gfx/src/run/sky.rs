//! The sky in the pass of meshes that follows it ([`crate::graph::Step::within`]): drawn after
//! the meshes that hide what is behind them and before the first that shows it (see-through,
//! faded, outlined), where no depth is written yet. So a pixel something hides costs no sky,
//! which is the dearest thing in a frame of a physical one, and the picture is, bit for bit,
//! the one of a sky drawn first: every pixel left is drawn by the same triangle.
//!
//! In a graph with `taa` the pass may test the depth of an earlier one, which already holds
//! what fades (its pixels show some of the sky, and would be taken for hidden): a frame with
//! such a thing has its sky first, over every pixel, as a pass of its own drew it.
use super::draws::{draw_meshes, Drawn};
use super::{Command, Device};
use crate::MeshDraw;

/// The sky a pass of meshes draws.
#[derive(Clone, Copy)]
pub(super) struct Behind {
    pub(super) pipeline: u32,
    /// The view it is seen by: the frame's plain one.
    pub(super) view: u32,
    /// Whether the pass's depth holds what an earlier pass drew.
    pub(super) filled: bool,
}

/// Whether `draw` of `mesh` leaves nothing of what is behind it in the pixels it is drawn in.
fn hides<D: Device + ?Sized>(draw: &MeshDraw, meshes: &[D::Mesh]) -> bool {
    // A ground and its grass are whole, whatever their numbers: they are not a look.
    let ground = [crate::stage::GROUND, crate::stage::GROUND_PLAIN, crate::stage::PAINTED];
    if ground.contains(&draw.material) || draw.material == crate::stage::GRASS {
        return true;
    }
    let whole = draw.look[2] <= 0.5 && draw.look[3] >= 1.0 && !draw.outlined();
    whole && !meshes.get(draw.mesh as usize).is_some_and(D::blends)
}

/// [`draw_meshes`], with the sky `behind` them, if the pass draws one. `held` is what is drawn
/// after them through a view of its own.
pub(super) fn draw_before<D: Device + ?Sized>(
    commands: &mut Vec<Command>,
    behind: Option<Behind>,
    (draws, opaque, held): (&[MeshDraw], Option<&[bool]>, &[MeshDraw]),
    runs: &[(usize, usize)],
    with: &Drawn<'_>,
    group: u32,
    meshes: &[D::Mesh],
) -> u64 {
    let draw = |commands: &mut Vec<Command>, runs| {
        draw_meshes::<D>(commands, (draws, opaque), runs, with, group, meshes)
    };
    let Some(Behind { pipeline, view, filled }) = behind else { return draw(commands, runs) };
    let hidden = |&(first, count): &(usize, usize)| {
        draws[first..first + count].iter().all(|draw| hides::<D>(draw, meshes))
    };
    let after = runs.iter().position(|run| !hidden(run)).unwrap_or(runs.len());
    let faded = |draw: &MeshDraw| !draw.over() && !draw.outlined() && !hides::<D>(draw, meshes);
    let everywhere = filled
        && (held.iter().any(faded)
            || runs[after..].iter().any(|&(first, count)| draws[first..first + count].iter().any(faded)));
    let (before, after) = runs.split_at(if everywhere { 0 } else { after });
    let calls = draw(commands, before);
    commands.push(Command::View(view));
    commands.push(Command::Sky { pipeline, everywhere });
    calls + 1 + draw(commands, after)
}
