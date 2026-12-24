//! Frosted glass: what is drawn under a layer, blurred once a frame, for every box of glass
//! on that layer and above to show under its fill ([`crate::Shape::glass`]).
//!
//! [`Graph::glassed`] splits the pass that draws the layer: the layers below it are drawn,
//! then halved six times with a tent (`glass_down`), then brought up again level by level
//! (`glass_up`) into [`BACKDROP`], half the frame, which the rest of the layers' pass reads
//! as a picture; a glass box brings it up to its own pixels and lays its fill over it. All of
//! it counts in whole levels, so the backdrop is the same bytes on every device. How far
//! down the blur reaches is each `glass_up` pass's strength, which the renderer sets every
//! frame from the strongest blur asked for (`Batch::tuned`): the passes always run, and a
//! change of blur compiles nothing.
//!
//! What the frame is drawn into becomes [`GLASS_SCENE`] (a pass cannot read what it is
//! drawing), copied into the frame last. A game with no glass keeps its graph as it was.

use crate::graph::{Format, Graph, PassSpec, Size, Step, TargetSpec, Work, FRAME};

/// What the world is drawn into in a graph with glass, copied into the frame last.
pub const GLASS_SCENE: &str = "glass_scene";
/// The blurred backdrop, half the frame each way, which boxes of glass read.
pub const BACKDROP: &str = "backdrop";
/// The pass of the layers below the glass, split from the one that draws them all.
pub(crate) const UNDER: &str = "glass_under";
/// The passes that bring the blur up, from the deepest: the renderer gives each its
/// strength, how much of the deeper level it takes (1: all, a wider blur).
pub const GLASS_UP: [&str; 5] = ["glass_up_32", "glass_up_16", "glass_up_8", "glass_up_4", "glass_up_2"];

impl Graph {
    /// This graph with a backdrop for boxes of glass on `layer` and above: see the top of
    /// this file. A graph that draws no such layer is returned as it was.
    pub fn glassed(mut self, layer: i32) -> Self {
        let splits =
            |pass: &PassSpec| matches!(pass.work, Work::Layers { from, to } if from <= layer && layer <= to);
        let Some(at) = self.passes.iter().position(splits) else { return self };
        for pass in &mut self.passes {
            if pass.into == FRAME {
                pass.into = GLASS_SCENE.to_owned();
            }
        }
        let target = |name: &str, size| TargetSpec { name: name.to_owned(), format: Format::Rgba8, size };
        self.targets.push(target(GLASS_SCENE, Size::Frame));
        let levels = [
            ("glass_2", 2),
            ("glass_4", 4),
            ("glass_8", 8),
            ("glass_16", 16),
            ("glass_32", 32),
            ("glass_64", 64),
        ];
        for (name, divided) in levels {
            self.targets.push(target(name, Size::Divided(divided)));
        }
        let ups = [("glass_32u", 32), ("glass_16u", 16), ("glass_8u", 8), ("glass_4u", 4), (BACKDROP, 2)];
        for (name, divided) in ups.iter().filter(|(name, _)| *name != BACKDROP) {
            self.targets.push(target(name, Size::Divided(*divided)));
        }
        self.targets.push(target(BACKDROP, Size::Divided(2)));

        let split = self.passes.remove(at);
        let Work::Layers { from, to } = split.work else { unreachable!("found as a pass of layers") };
        let drawn = split.into.clone();
        let effect = |name: &str, effect: &str, read: &[&str], into: &str| PassSpec {
            name: name.to_owned(),
            work: Work::Effect { name: effect.to_owned(), threshold: 0.0, strength: 1.0 },
            into: into.to_owned(),
            read: read.iter().map(|target| (*target).to_owned()).collect(),
            depth: None,
        };
        // The layers below `layer`: none when the pass began there, and the pass still
        // clears what it draws into, as the one it was split from did.
        let mut passes = vec![PassSpec {
            name: UNDER.to_owned(),
            work: Work::Layers { from, to: layer.saturating_sub(1) },
            ..split.clone()
        }];
        let mut read = drawn.as_str();
        for (name, _) in levels {
            passes.push(effect(&format!("glass_down_{}", &name[6..]), "glass_down", &[read], name));
            read = name;
        }
        let mut deeper = "glass_64";
        let under = ["glass_32", "glass_16", "glass_8", "glass_4", "glass_2"];
        for (((name, _), level), pass) in ups.iter().zip(under).zip(GLASS_UP) {
            passes.push(effect(pass, "glass_up", &[level, deeper], name));
            deeper = name;
        }
        passes.push(PassSpec {
            work: Work::Layers { from: layer, to },
            read: vec![BACKDROP.to_owned()],
            ..split
        });
        self.passes.splice(at..at, passes);
        self.passes.push(effect("glass_present", "copy", &[GLASS_SCENE], FRAME));
        self
    }
}

/// Which steps of a glassed graph a frame leaves out, by step: those whose target nothing it
/// shows reads. With no box of glass drawn (`drawn` false), the whole blur: only glass reads
/// the backdrop. Otherwise those under the shallowest `glass_up` pass that takes none of
/// the level below it (`glass_up.wgsl`: at a strength that rounds to 0 sixteenths of 256
/// it gives the level it read, exactly): every `glass_down` and `glass_up` pass deeper than
/// that. The picture is the same bytes; the work below the reach of the blur is not done.
pub(crate) fn unread(steps: &[Step], tuned: &[(&str, [f32; 10])], drawn: bool, out: &mut Vec<bool>) {
    out.clear();
    let level = |name: &str, kind: &str| name.strip_prefix(kind)?.parse::<u32>().ok();
    let blur = |step: &Step| match &step.work {
        Work::Effect { name, strength, .. } if name == "glass_up" => {
            let at = level(&step.name, "glass_up_")?;
            let tuned = tuned.iter().find(|(pass, _)| *pass == step.name).map(|(_, numbers)| numbers[1]);
            Some((at, tuned.unwrap_or(*strength)))
        }
        _ => None,
    };
    // The shallowest level whose pass up takes nothing deeper; none: the blur reaches down.
    let cut = steps
        .iter()
        .filter_map(blur)
        .filter(|(_, strength)| (strength.clamp(0.0, 1.0) * 256.0 + 0.5) as i32 == 0)
        .map(|(at, _)| at)
        .min();
    out.extend(steps.iter().map(|step| {
        let deeper = |at: u32| !drawn || cut.is_some_and(|cut| at > cut);
        match &step.work {
            Work::Effect { name, .. } if name == "glass_down" => {
                level(&step.name, "glass_down_").is_some_and(deeper)
            }
            Work::Effect { name, .. } if name == "glass_up" => {
                level(&step.name, "glass_up_").is_some_and(deeper)
            }
            _ => false,
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glassed_graph_draws_below_the_layer_blurs_it_and_draws_the_rest_over_it() {
        let graph = Graph::implicit().glassed(5);
        let names: Vec<&str> = graph.passes.iter().map(|pass| pass.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "glass_under",
                "glass_down_2",
                "glass_down_4",
                "glass_down_8",
                "glass_down_16",
                "glass_down_32",
                "glass_down_64",
                "glass_up_32",
                "glass_up_16",
                "glass_up_8",
                "glass_up_4",
                "glass_up_2",
                "layers",
                "glass_present"
            ]
        );
        assert_eq!(graph.passes[0].work, Work::Layers { from: i32::MIN, to: 4 });
        assert_eq!(graph.passes[12].work, Work::Layers { from: 5, to: i32::MAX });
        assert_eq!(graph.passes[12].read, [BACKDROP]);
        assert!(graph.compile().is_ok(), "{:?}", graph.compile().err());
        assert_eq!(Graph::implicit_3d().glassed(0).compile().err(), None);
        let none = Graph { passes: vec![], ..Graph::implicit() };
        assert_eq!(none.clone().glassed(0), none, "a graph that draws no layers is as it was");
    }

    #[test]
    fn a_frame_leaves_out_the_blur_below_its_reach_and_all_of_it_with_no_glass_drawn() {
        let graph = Graph::implicit().glassed(5).compile().expect("compiles");
        let left = |tuned: &[(&str, [f32; 10])], drawn: bool| {
            let mut out = Vec::new();
            unread(&graph.steps, tuned, drawn, &mut out);
            let names = graph.steps.iter().zip(out).filter(|(_, left)| *left);
            names.map(|(step, _)| step.name.clone()).collect::<Vec<_>>()
        };
        // 12 pixels of blur: the passes up from 32, 16 and 8 take nothing deeper.
        let strengths = crate::GLASS_UP.map(|pass| (pass, [0.0; 10]));
        let mut twelve = strengths;
        (twelve[3].1[1], twelve[4].1[1]) = (1.0, 1.0);
        assert_eq!(
            left(&twelve, true),
            ["glass_down_16", "glass_down_32", "glass_down_64", "glass_up_32", "glass_up_16"]
        );
        assert_eq!(left(&strengths, true).len(), 9, "only the pass down to 2 and the one up from it");
        let full = crate::GLASS_UP.map(|pass| (pass, crate::batch::own(0.0, 1.0)));
        assert_eq!(left(&full, true), Vec::<String>::new(), "a blur that reaches down runs every pass");
        assert_eq!(left(&full, false).len(), 11, "no glass drawn, no blur");
        assert_eq!(left(&[], true), Vec::<String>::new(), "the passes' own strengths: 1");
    }
}
