//! Screen-space reflections (`[render] ssr`): what a lit surface reflects, found in the
//! picture `taa` kept the frame before and read where the flat mirror is read
//! (`mirror::composed`, `shaders/ssr.wgsl`).
//!
//! The kept picture holds each pixel's colour and how far ahead its surface was
//! (`effects/taa_keep.wgsl`), so it is both what is reflected and what a ray is tested
//! against, one frame's, seen through that frame's camera (`View3::before`). Nothing new is
//! drawn and nothing is kept for it: the runner binds the target `taa` reads this frame as
//! group 3 of the lit pipelines beside a flat mirror's (`Command::Reflections`), where a
//! material's own pictures would be, so a material with pictures of its own traces none.
//! Where a ray leaves the screen, goes behind what nothing in front shows, or the surface is
//! rough, the sky's reflection (or baked light's glossy part) stays, in the share the screen
//! did not stand in for. None of it is the world's: a game's run is the same bits with it.

/// What a lit surface reads, hooked into its light after a flat mirror's reader: what the
/// screen shows along its reflection (`traced`), weighed by the environment fit at the angle
/// it is seen at, in the share of its reflection a mirror did not show. Of the light that is
/// everywhere it keeps as diffuse only what it does not reflect there, and the sky's
/// reflection and baked light's glossy part are taken down by the same share (`open_sky`,
/// `reflection_shown`).
pub(crate) const READ: &str = "{\nlet traced = traced(world, n, seen, rough);\nlet shown = traced.a * (1.0 - reflection_shown);\nif shown > 0.0 {\nlet shine = env_brdf(base, metal, rough, dot(n, seen));\nsum = sum * (1.0 - shine * shown) + traced.rgb * shine * shown * shade;\nopen_sky *= 1.0 - traced.a;\nreflection_shown += shown;\n}\n}\n";

#[cfg(test)]
mod tests {
    use crate::graph::{Graph, Lit, PipelineKind};

    fn valid(wgsl: &str) {
        let module =
            naga::front::wgsl::parse_str(wgsl).unwrap_or_else(|e| panic!("{}", e.emit_to_string(wgsl)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::default(),
        )
        .validate(&module)
        .expect("valid");
    }

    /// The tracer is in the modules of the lit pipelines of a graph with `ssr` and in no
    /// other, alone or after a flat mirror's reader, and each such module is valid.
    #[cfg(feature = "wgpu")]
    #[test]
    fn a_lit_module_that_traces_reads_the_kept_picture_after_the_mirror() {
        let made = |lit, mode| crate::stage::meshes(&[], 0, (true, lit), mode);
        let module = |lit| made(lit, Default::default());
        let plain = module(Lit::default());
        assert!(!plain.contains("kept_map") && !plain.contains("reflection_shown"));
        let traced = module(Lit { ssr: true, ..Lit::default() });
        assert_eq!(traced.matches(super::READ).count(), 1);
        assert!(traced.contains("var kept_map") && !traced.contains("mirror_map"));
        valid(&traced);
        let both = module(Lit { ssr: true, mirror: true, ..Lit::default() });
        let (mirror, screen) = (both.find("let shown = mirrored("), both.find(super::READ));
        assert!(mirror.zip(screen).is_some_and(|(m, s)| m < s), "the mirror's reader first");
        valid(&both);
        for mode in [crate::raster::Mode { baked: true, ..Default::default() }, Default::default()] {
            valid(&made(Lit { ssr: true, ..Lit::default() }, mode));
        }
    }

    /// `ssr` needs `taa`, and then traces in every lit pipeline of its meshes passes but a
    /// material's with pictures of its own.
    #[test]
    fn ssr_needs_taa_and_traces_in_the_meshes_passes() {
        let mut graph = Graph::implicit_3d();
        graph.raster.ssr = true;
        assert!(graph.clone().compile().unwrap_err().to_string().contains("taa"));
        let compiled = graph.steadied(1.0).compile().expect("with taa it compiles");
        let traced = |kind: &PipelineKind| matches!(kind, PipelineKind::Meshes(.., lit) if lit.ssr);
        assert!(compiled.pipelines.iter().any(traced));
        let plain = Graph::implicit_3d().steadied(1.0).compile().unwrap();
        assert!(!plain.pipelines.iter().any(traced));
    }
}
