//! The passes a frame rests ([`crate::Batch::resting`]): what they would draw is not chosen,
//! culled or drawn, and what they write first in the frame is cleared to nothing (alpha 0),
//! which is what a pass that reads it then has. A frame that draws no lit mesh at all casts no
//! shadows either. A frame that rests nothing is as it was.

use crate::graph::{Step, Work};

/// Whether step `at` rests: its pass is one of `names` and can ([`Work::rests`]). The layers
/// under a glass go by the pass they were split from (`glass.rs`).
pub(super) fn rests(steps: &[Step], at: usize, names: &[&str]) -> bool {
    let step = &steps[at];
    if names.is_empty() || !step.work.rests() {
        return false;
    }
    let over = |step: &&Step| matches!(step.work, Work::Layers { .. }) && !step.read.is_empty();
    let whole = steps[at..].iter().find(over).filter(|_| step.name == crate::glass::UNDER);
    names.contains(&whole.unwrap_or(step).name.as_str())
}

/// Whether a pass that draws lit meshes runs, so the frame's shadows are seen.
pub(super) fn lit(steps: &[Step], names: &[&str]) -> bool {
    let layers = |step: &Step| matches!(step.work, Work::Layers { .. });
    names.is_empty()
        || (0..steps.len())
            .any(|at| steps[at].work.rests() && !layers(&steps[at]) && !rests(steps, at, names))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::Graph;

    #[test]
    fn a_pass_that_draws_rests_with_the_layers_split_from_it_and_an_effect_never() {
        let steps = Graph::implicit_3d().glassed(5).compile().unwrap().steps;
        let resting = |names: &[&str]| -> Vec<String> {
            let at = (0..steps.len()).filter(|at| rests(&steps, *at, names));
            at.map(|at| steps[at].name.clone()).collect()
        };
        assert_eq!(resting(&["layers"]), ["glass_under", "layers"]);
        assert_eq!(resting(&["meshes", "glass_down_2"]), ["meshes"]);
        assert_eq!(resting(&[]), [""; 0]);
        assert!(lit(&steps, &[]) && lit(&steps, &["layers"]) && !lit(&steps, &["meshes"]));
    }
}
