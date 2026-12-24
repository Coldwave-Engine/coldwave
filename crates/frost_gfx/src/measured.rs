//! How far ahead each surface is, for a game's own effect to read: a pass that names the
//! target `distance` last in its `read`, which the game does not declare. The engine draws it
//! for its own (`Work::Distance`: ambient occlusion, `taa`, an outline), so the effect reads
//! that one; in a graph that has none, a `distance` pass of its own is put before the meshes.
//! Its WGSL reads it by `ahead_at` ([`AHEAD_AT`]), the same bytes on every backend. A game
//! whose effects do not name it has the graph and the modules it had.

use crate::graph::{Format, Graph, GraphError, PassSpec, Size, TargetSpec, Work};
use crate::shipped::shipped;

/// The target's name, as a pass reads it.
pub(crate) const DISTANCE: &str = "distance";

/// What an effect that calls `ahead_at` is given after its own text: the metres in a
/// `distance` pass's four bytes (`ahead_bytes`, `shaders/occlusion.wgsl`), of the last target
/// the pass reads.
pub(crate) const AHEAD_AT: &str = shipped!(
    "
fn ahead_at(px: vec2<i32>) -> f32 {
    let b = vec4<u32>(two(px) * 255.0 + 0.5);
    return bitcast<f32>(b.x | (b.y << 8u) | (b.z << 16u) | (b.w << 24u));
}
"
);

/// Whether the effect `wgsl` calls the engine's `ahead_at` and has none of its own.
pub(crate) fn asks(wgsl: &str) -> bool {
    wgsl.contains("ahead_at(") && !wgsl.contains("fn ahead_at(")
}

impl Graph {
    /// The target that says how far ahead each surface of the meshes is that pass `first`
    /// draws: that of a `distance` pass before it, which all its readers share; else a new
    /// one's, `WHO_seen`, put right before it, which draws into `WHO_distance` and tests a depth
    /// of its own, `WHO_depth`, all the frame's size. The meshes are drawn as without it.
    pub(crate) fn ahead(&mut self, first: usize, who: &str) -> String {
        if let Some(pass) = self.passes[..first].iter().find(|pass| pass.work == Work::Distance) {
            return pass.into.clone();
        }
        let [into, depth] = ["distance", "depth"].map(|what| format!("{who}_{what}"));
        for (name, format) in [(&into, Format::Rgba8), (&depth, Format::Depth)] {
            self.targets.push(TargetSpec { name: name.clone(), format, size: Size::Frame });
        }
        let name = format!("{who}_seen");
        let seen =
            PassSpec { name, work: Work::Distance, into: into.clone(), read: Vec::new(), depth: Some(depth) };
        self.passes.insert(first, seen);
        into
    }

    /// This graph with `distance` in the passes that read it; None when none does, or the game
    /// has a target of that name. [`Graph::compile`] asks, when all else has added its passes.
    ///
    /// # Errors
    /// [`GraphError::Effect`] naming the pass that reads it where none before it draws
    /// meshes, or not as the last it reads.
    pub(crate) fn measured(&self) -> Result<Option<Self>, GraphError> {
        let named = |target: &String| target == DISTANCE;
        let reader = self.passes.iter().position(|pass| pass.read.iter().any(named));
        let declared = self.targets.iter().any(|target| target.name == DISTANCE);
        let Some(reader) = reader.filter(|_| !declared) else { return Ok(None) };
        let refuse = |pass: &PassSpec, what: &str| {
            Err(GraphError::Effect { pass: pass.name.clone(), problem: what.to_owned() })
        };
        let first = self.passes[..reader].iter().position(|pass| pass.work == Work::Meshes);
        let Some(first) = first else {
            return refuse(
                &self.passes[reader],
                "reads `distance`, how far ahead each mesh is, and no pass before it has `draw = \"meshes\"`",
            );
        };
        let last =
            |pass: &PassSpec| pass.read.iter().position(named).is_none_or(|at| at + 1 == pass.read.len());
        if let Some(pass) = self.passes.iter().find(|pass| !last(pass)) {
            return refuse(
                pass,
                "reads `distance` before another target: name it last, as `ahead_at` reads it",
            );
        }
        let mut graph = self.clone();
        let ahead = graph.ahead(first, "effect");
        for read in graph.passes.iter_mut().flat_map(|pass| &mut pass.read).filter(|read| named(read)) {
            read.clone_from(&ahead);
        }
        Ok(Some(graph))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{EffectSpec, Stage, FRAME};

    /// A game that draws a sky and meshes into `light` and shows them by its own effect
    /// `lens`, which reads `read`.
    fn game(read: &[&str]) -> Graph {
        let pass = |name: &str, work, into: &str, read: &[&str], depth: Option<&str>| PassSpec {
            name: name.to_owned(),
            work,
            into: into.to_owned(),
            read: read.iter().map(|read| (*read).to_owned()).collect(),
            depth: depth.map(str::to_owned),
        };
        let target = |name: &str, format| TargetSpec { name: name.to_owned(), format, size: Size::Frame };
        let lens = Work::Effect { name: "lens".to_owned(), threshold: 0.0, strength: 1.0 };
        Graph {
            targets: vec![target("light", Format::Rgba16Float), target("depth", Format::Depth)],
            passes: vec![
                pass("sky", Work::Sky, "light", &[], None),
                pass("scene", Work::Meshes, "light", &[], Some("depth")),
                pass("shown", lens, FRAME, read, None),
            ],
            materials: Vec::new(),
            effects: vec![EffectSpec {
                name: "lens".to_owned(),
                reads: read.len(),
                stage: Stage { file: "lens.wgsl".to_owned(), wgsl: String::new() },
                pictures: Vec::new(),
            }],
            raster: Default::default(),
        }
    }

    fn names(graph: &Graph) -> Vec<&str> {
        graph.passes.iter().map(|pass| pass.name.as_str()).collect()
    }

    #[test]
    fn a_pass_that_reads_distance_has_the_graph_s_own_or_one_drawn_for_it() {
        let asked = game(&["light", "distance"]);
        // Its own, tested against a depth of its own: the meshes are drawn as they were.
        let made = asked.measured().unwrap().unwrap();
        assert_eq!(names(&made), ["sky", "effect_seen", "scene", "shown"]);
        assert_eq!(made.passes[1].depth.as_deref(), Some("effect_depth"));
        assert_eq!(made.passes[2], asked.passes[1]);
        assert_eq!(made.passes[3].read, ["light", "effect_distance"]);
        assert!(asked.compile().unwrap().culled.is_empty());
        assert_eq!(asked.compile().unwrap(), made.compile().unwrap(), "asked where it is compiled");
        assert_eq!(made.measured().unwrap(), None, "asked again, it is as it was");
        // What reads nothing else reads it as its first and second target alike.
        assert_eq!(game(&["distance"]).measured().unwrap().unwrap().passes[3].read, ["effect_distance"]);
        // The occlusion's or `taa`'s where there is one, and no pass more; an outline's after it.
        for (with, target) in [
            (asked.clone().occluded(1.0, 1.0), "ao_distance"),
            (asked.clone().steadied(1.0), "taa_distance"),
            (asked.clone().occluded(1.0, 1.0).steadied(1.0), "ao_distance"),
            (asked.clone().outlined(), "outline_distance"),
        ] {
            let made = with.measured().unwrap().unwrap();
            assert_eq!(names(&made), names(&with));
            let shown = made.passes.iter().find(|pass| pass.name == "shown").unwrap();
            assert_eq!(shown.read[1], target);
            with.compile().unwrap();
        }
    }

    #[test]
    fn a_graph_that_does_not_ask_or_has_a_target_of_that_name_is_as_it_was() {
        let plain = game(&["light"]);
        assert_eq!(plain.measured().unwrap(), None);
        let mut own = game(&["light", "distance"]);
        own.targets.push(TargetSpec {
            name: "distance".to_owned(),
            format: Format::Rgba8,
            size: Size::Frame,
        });
        assert_eq!(own.measured().unwrap(), None);
    }

    #[test]
    fn it_is_refused_with_no_meshes_before_it_and_anywhere_but_last() {
        let first = game(&["distance", "light"]).measured().unwrap_err().to_string();
        assert!(first.starts_with("pass `shown` reads `distance` before another target"), "{first}");
        let mut none = game(&["light", "distance"]);
        none.passes.remove(1);
        let none = none.measured().unwrap_err().to_string();
        assert!(none.contains("no pass before it has `draw = \"meshes\"`"), "{none}");
    }

    #[test]
    fn only_an_effect_that_calls_it_has_the_function_and_one_with_its_own_keeps_it() {
        let module = |wgsl: &str| {
            let mut effects = game(&["light", "distance"]).effects;
            effects[0].stage.wgsl = wgsl.to_owned();
            crate::stage::effect_module(&effects, "lens", false, false).unwrap()
        };
        let head = "fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {";
        let with = module(&format!("{head} return vec4<f32>(ahead_at(under_two(at))); }}"));
        assert_eq!(with.matches("fn ahead_at(").count(), 1);
        assert!(!module(&format!("{head} return one(under_one(at)); }}")).contains("ahead_at"));
        let own = "fn ahead_at(px: vec2<i32>) -> f32 { return two(px).r; }\n";
        assert_eq!(
            module(&format!("{own}{head} return vec4<f32>(ahead_at(under_two(at))); }}"))
                .matches("fn ahead_at(")
                .count(),
            1
        );
    }
}
