//! A flat mirror (`[render] mirror`): the meshes drawn once more, as a mirror in the plane
//! `y = h` shows them, into a target of their own, which the lit pass reads where a part
//! painted with one of the mirror's materials is drawn (`shaders/mirror.wgsl`).
//!
//! The mirrored pass sees the world through the eye's own matrix times the reflection in the
//! plane. Two more changes to that matrix leave every pipeline, module and pixel of the pass
//! as a lit pass's, so it needs no discard and no device clip plane (the browser's backend
//! has none):
//!
//! - It is turned left for right (clip `x` negated). A reflection turns every triangle the
//!   other way round; turned again, each winds as it does for the eye, so the faces a pass
//!   culls are the ones it always culls. The lit pass reads the mirror at `1 - x`.
//! - What is under the plane is cut away by the near plane: clip `z` becomes
//!   `w - s * (y - h)`, so `w - z`, which a device keeps at or above 0, is `s` times the
//!   height above the plane (Lengyel, "Oblique View Frustum Depth Projection and Clipping",
//!   Journal of Game Development 1(2), 2005, here for the engine's reversed depth). Along
//!   each ray from the mirrored eye, which is under the plane, depth still falls as distance
//!   grows, so the depth test is as it always is; `s` is the largest that keeps every
//!   point the eye can see in the mirror at or above depth 0 (`steepness`).
//!
//! A point on the plane is where it is for the eye, so the lit pass reads the mirror at the
//! place the eye's own matrix puts the pixel's surface. The culling planes of the mirrored
//! pass are worked out from its matrix as any view's are, so what is under the plane is
//! culled before it is drawn.

use crate::graph::{Format, Graph, PassSpec, Size, TargetSpec, Work, FRAME};
use crate::view3::View3;

/// The names the mirror's target, its depth and its pass take in a graph.
pub(crate) const MIRROR: &str = "mirror";
const MIRROR_DEPTH: &str = "mirror_depth";
const MIRRORED: &str = "mirrored";

impl Graph {
    /// This graph with a flat mirror in the plane at height `y` (`[render] mirror`): before
    /// its first pass that draws meshes, a pass named `mirrored` draws the meshes mirrored
    /// ([`Work::Mirror`]) into a target `mirror` of `size` (tested against `mirror_depth`),
    /// in the format that pass writes, and every pass that draws meshes then reads it. The
    /// parts painted with one of `materials` (models' materials, by name) are the mirror. A
    /// graph that draws no meshes is as it was.
    pub fn mirrored(mut self, y: f32, materials: Vec<String>, size: Size) -> Self {
        let Some(first) = self.passes.iter().position(|pass| pass.work == Work::Meshes) else {
            return self;
        };
        let into = &self.passes[first].into;
        let format = match into.as_str() {
            FRAME => Format::Rgba8,
            name => {
                self.targets.iter().find(|target| target.name == name).map_or(Format::Rgba8, |t| t.format)
            }
        };
        for pass in self.passes.iter_mut().filter(|pass| pass.work == Work::Meshes) {
            pass.read.push(MIRROR.to_owned());
        }
        self.targets.push(TargetSpec { name: MIRROR.to_owned(), format, size });
        self.targets.push(TargetSpec { name: MIRROR_DEPTH.to_owned(), format: Format::Depth, size });
        let pass = PassSpec {
            name: MIRRORED.to_owned(),
            work: Work::Mirror { y, materials },
            into: MIRROR.to_owned(),
            read: Vec::new(),
            depth: Some(MIRROR_DEPTH.to_owned()),
        };
        self.passes.insert(first, pass);
        self
    }
}

/// The view the mirror in the plane at height `y` is drawn with: `view`'s, from the eye
/// mirrored in the plane, turned left for right, what is under the plane cut away by the
/// near plane (see the top of this file). Its lights, shadows and sky are `view`'s.
pub(crate) fn view(view: &View3, y: f32) -> View3 {
    let m = view.clip.map(f64::from);
    let h = f64::from(y);
    let s = steepness(&m);
    let mut out = m;
    for r in 0..4 {
        // The world mirrored first: its y turned round about the plane.
        out[4 + r] = -m[4 + r];
        out[12 + r] = m[12 + r] + 2.0 * h * m[4 + r];
    }
    for c in 0..4 {
        out[c * 4] = -out[c * 4];
    }
    // Depth: w - s (y - h).
    out[2] = out[3];
    out[6] = out[7] - s;
    out[10] = out[11];
    out[14] = out[15] + s * h;
    let [x, eye_y, z] = view.eye;
    View3 { clip: out.map(|v| v as f32), eye: [x, (2.0 * h) as f32 - eye_y, z], ..view.clone() }
}

/// How steeply depth falls with height above the plane in the mirrored view of `clip` (`s`
/// in `w - s * (y - h)`): the inverse of the most a point the mirror shows can stand above
/// the plane for each unit ahead of the eye, which is the most any corner ray of the eye's
/// view falls for each unit ahead (a point the mirror shows is a point the eye sees,
/// mirrored, and starts from an eye above the plane). Held under 1000, where that is
/// already more than any point needs; 1 when the eye looks nowhere down, and so sees
/// nothing in the mirror; 1/1000 for a view with no perspective, whose `w` is 1 everywhere.
fn steepness(clip: &[f64; 16]) -> f64 {
    let row = |r: usize| [clip[r], clip[4 + r], clip[8 + r]];
    let [a, b, c] = [row(0), row(1), row(3)];
    let det = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| {
        a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0])
    };
    let whole = det(a, b, c);
    if whole.abs() < 1e-12 {
        return 1e-3;
    }
    let mut falls = f64::NEG_INFINITY;
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        // The ray through a corner, a unit ahead: x and y at the edges of clip space, w 1.
        // Its height by Cramer's rule: the system with the second column replaced.
        let column = |row: [f64; 3], given: f64| [row[0], given, row[2]];
        let height = det(column(a, x), column(b, y), column(c, 1.0)) / whole;
        falls = falls.max(-height);
    }
    if falls <= 0.0 {
        return 1.0;
    }
    (0.999 / falls).min(1000.0)
}

/// What a part of the mirror reads, hooked into its light (`shaders/lights.wgsl`) before the
/// sun's: it reflects what the mirror shows by the environment fit at the angle it is seen at,
/// in place of the sky's reflection where it shows anything, and of the light that is
/// everywhere it keeps as diffuse only what it does not reflect, so a white floor under light
/// the same every way gives that light back, no more (`tests/mirror.rs`). The sky's
/// reflections are taken down by what it shows (`open_sky`, `stage::OPEN_SKY`), and so is
/// baked light's glossy part, added after it (`mirror_shown`, [`baked_shine`]): where the
/// mirror shows something it stands in for that part, so no part gets both.
const READ: &str = "var mirror_shown = 0.0;\nif paint.look.w > 0.5 {\nlet shown = mirrored(world, n, rough);\nif shown.a >= 0.0 {\nlet shine = env_brdf(base, metal, rough, dot(n, seen));\nsum = sum * (1.0 - shine) + shown.rgb * shine * shade;\nopen_sky *= 1.0 - shown.a;\nmirror_shown = shown.a;\n}\n}\n";

/// Baked light's two hooks (`stage::baked`): where the light that is everywhere is first
/// summed, and before the sun's light. In a module that reads a mirror, the bake's diffuse
/// part (which already keeps only what the surface does not reflect) waits in `baked_diffuse`
/// and is added after the mirror's reader ([`READ`]), which scales the sum before it by the
/// same share, so it is scaled once; and its glossy part is taken down by what the mirror
/// shows (`mirror_shown`), which stands in for it.
#[cfg(feature = "baked")]
pub(crate) fn baked_hooks(wgsl: &str) -> (&'static str, &'static str) {
    if wgsl.contains("var mirror_shown = 0.0;") {
        (BAKED_OPEN_MIRRORED, "sum += baked_diffuse + baked_shine * (1.0 - mirror_shown);\n")
    } else {
        (crate::stage::BAKED_OPEN, "sum += baked_shine;\n")
    }
}

/// [`crate::stage::BAKED_OPEN`] in a module that reads a mirror: the bake's diffuse part kept
/// apart in `baked_diffuse`.
#[cfg(feature = "baked")]
const BAKED_OPEN_MIRRORED: &str = "var baked_shine = vec3<f32>(0.0);\nvar baked_diffuse = vec3<f32>(0.0);\nif baked_ready() {\nlet read = baked_light(world, n, reflect(-seen, n));\nlet baked = read[0];\nopen_sky = baked.w;\nlet shine = env_brdf(base, metal, rough, dot(n, seen));\nbaked_shine = mix(read[1].rgb, baked.rgb, rough * rough) * shine * shade;\nbaked_diffuse = baked.rgb * (1.0 - metal) * (1.0 - shine) * base * shade;\nsum = view.ambient.rgb * open_sky * base * shade;\n}\n";

/// The lit module `wgsl` as a pass of `lit` draws it: with the mirror's reader hooked in
/// where it reads one ([`READ`]); else as it is, so a game with no mirror has the text it
/// had before there was one.
pub(crate) fn composed(wgsl: String, lit: crate::graph::Lit) -> String {
    if !lit.mirror {
        return wgsl;
    }
    let mut wgsl = crate::stage::open_sky(wgsl);
    let at = wgsl.find(crate::stage::SUN).expect("lights.wgsl takes the sun's light");
    wgsl.insert_str(at, READ);
    wgsl + crate::stage::MIRROR_READER
}

/// A mesh on the `wgpu` backend says whether it is a flat mirror's part.
#[cfg(feature = "wgpu")]
impl crate::run::Part for crate::mesh::Mesh {
    fn mirror(&self) -> bool {
        self.mirror
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hook_is_in_the_lit_module_once() {
        let plain = crate::stage::module(&[], 0, false, crate::graph::Lit::default());
        assert_eq!(plain.matches(crate::stage::SUN).count(), 1, "{}", crate::stage::SUN);
        let lit = crate::graph::Lit { mirror: true, ..crate::graph::Lit::default() };
        let read = crate::stage::module(&[], 0, false, lit);
        for (_, hooked) in crate::stage::OPEN_SKY {
            assert_eq!(read.matches(hooked).count(), 1, "{hooked}");
        }
        assert_eq!(read.matches(READ).count(), 1);
        assert!(!plain.contains("mirror_map") && !plain.contains("open_sky"));
    }

    /// Baked light's glossy part is added after the mirror's reader, taken down by what the
    /// mirror shows (`mirror_shown`), so no part gets both; and its diffuse part after the
    /// reader too, which would scale it a second time by what the surface reflects. A module
    /// with baked light and no mirror adds both as it did before there was a mirror.
    #[cfg(all(feature = "baked", feature = "wgpu"))]
    #[test]
    fn where_the_mirror_shows_something_it_stands_in_for_baked_light_s_glossy_part() {
        let mode = crate::raster::Mode { baked: true, ..crate::raster::Mode::default() };
        let read = crate::graph::Lit { mirror: true, ..crate::graph::Lit::default() };
        let both = crate::stage::specialize(crate::stage::module(&[], 0, false, read), mode);
        let shine = "sum += baked_diffuse + baked_shine * (1.0 - mirror_shown);\n";
        assert_eq!(both.matches(shine).count(), 1);
        assert!(!both.contains("sum += baked_shine;\n"));
        let (shown, added) = (both.find("mirror_shown = shown.a;"), both.find(shine));
        assert!(shown.zip(added).is_some_and(|(shown, added)| shown < added), "the reader first");
        let module = naga::front::wgsl::parse_str(&both).expect("the module with both parses");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::default(),
        )
        .validate(&module)
        .expect("and is valid");
        let baked = crate::stage::specialize(crate::stage::module(&[], 0, false, Default::default()), mode);
        assert!(baked.contains("sum += baked_shine;\n") && !baked.contains("mirror_shown"));
        assert!(
            !baked.contains("baked_diffuse")
                && both.contains("sum = view.ambient.rgb * open_sky * base * shade;")
        );
    }

    /// Column-major `a` times `b`.
    fn times(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
        let mut out = [0.0; 16];
        for c in 0..4 {
            for r in 0..4 {
                out[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
            }
        }
        out
    }

    /// Clip space of `p` by column-major `m`.
    fn clip(m: &[f32; 16], p: [f64; 3]) -> [f64; 4] {
        let m = m.map(f64::from);
        std::array::from_fn(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r])
    }

    /// An eye at (0, 2, 6) looking a little down along -z, 60 degrees tall at 16:9, its
    /// depth reversed with no far plane: as the renderer's.
    fn eye() -> View3 {
        // `frost_core::Mat4::lens(60, 16 / 9, 0.1, no far)`: depth reversed, 1 at `near`.
        let focal = 1.0 / (30f64).to_radians().tan();
        let mut lens = [0.0; 16];
        (lens[0], lens[5], lens[11], lens[14]) = (focal * 9.0 / 16.0, focal, -1.0, 0.1);
        let (down, eye) = (0.3f64, [0.0, 2.0, 6.0]);
        // Turned down about x by `down`, then moved: the world to the eye.
        let (c, s) = (down.cos(), down.sin());
        let turn = [1.0, 0.0, 0.0, 0.0, 0.0, c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0];
        let moved =
            [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -eye[0], -eye[1], -eye[2], 1.0];
        let world_to_clip = times(&lens, &times(&turn, &moved));
        View3 { clip: world_to_clip.map(|v| v as f32), eye: eye.map(|v| v as f32), ..View3::default() }
    }

    fn screen(c: [f64; 4]) -> [f64; 3] {
        [c[0] / c[3], c[1] / c[3], c[2] / c[3]]
    }

    #[test]
    fn a_point_above_the_plane_is_where_the_eye_sees_its_reflection_turned_left_for_right() {
        let (seen, h) = (eye(), -0.5);
        let mirrored = view(&seen, h as f32);
        assert_eq!(mirrored.eye, [0.0, -3.0, 6.0], "the eye mirrored in the plane");
        for p in [[0.3, 0.7, -2.0], [-1.5, 1.4, -6.0], [2.0, -0.4, 1.0]] {
            let reflected = [p[0], 2.0 * h - p[1], p[2]];
            let [x, y, depth] = screen(clip(&mirrored.clip, p));
            let [ex, ey, _] = screen(clip(&seen.clip, reflected));
            assert!((x + ex).abs() < 1e-5 && (y - ey).abs() < 1e-5, "{p:?}: ({x}, {y}) against ({ex}, {ey})");
            assert!((0.0..=1.0).contains(&depth), "{p:?}: kept, at depth {depth}");
        }
        // A point on the plane is where the eye sees it.
        let on = [0.8, h, -3.0];
        let ([x, y, _], [ex, ey, _]) = (screen(clip(&mirrored.clip, on)), screen(clip(&seen.clip, on)));
        assert!((x + ex).abs() < 1e-5 && (y - ey).abs() < 1e-5);
    }

    #[test]
    fn what_is_under_the_plane_is_cut_away_and_depth_falls_with_distance() {
        let (seen, h) = (eye(), -0.5);
        let mirrored = view(&seen, h as f32);
        // Under the plane: past the near plane (depth above 1), so cut away.
        let under = screen(clip(&mirrored.clip, [0.0, h - 0.01, -3.0]));
        assert!(under[2] > 1.0, "{under:?}");
        let over = screen(clip(&mirrored.clip, [0.0, h + 0.01, -3.0]));
        assert!(over[2] <= 1.0 && over[2] >= 0.0, "{over:?}");
        // Along one ray from the mirrored eye, farther is deeper (smaller, depth reversed): the
        // eye's own looking ahead and down, mirrored.
        let from = [0.0, -3.0, 6.0];
        let towards = [0.1, 0.3f64.sin(), -(0.3f64.cos())];
        let at = |t: f64| std::array::from_fn::<f64, 3, _>(|k| from[k] + t * towards[k]);
        let depths: Vec<f64> = [12.0, 16.0, 40.0, 400.0, 4000.0]
            .iter()
            .map(|t| screen(clip(&mirrored.clip, at(*t)))[2])
            .collect();
        assert!(depths.windows(2).all(|pair| pair[1] < pair[0]), "{depths:?}");
        assert!(depths.iter().all(|depth| (0.0..=1.0).contains(depth)), "{depths:?}");
    }

    #[test]
    fn triangles_wind_as_the_eye_sees_them_and_the_culling_planes_cut_under_the_plane() {
        let (seen, h) = (eye(), -0.5);
        let mirrored = view(&seen, h as f32);
        // A triangle above the plane, counter-clockwise for the eye: in the mirror too.
        let area = |m: &[f32; 16], t: [[f64; 3]; 3]| {
            let [a, b, c] = t.map(|p| screen(clip(m, p)));
            (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
        };
        let triangle = [[0.0, 0.5, -3.0], [1.0, 0.5, -3.0], [0.0, 1.5, -3.0]];
        let mirror = triangle.map(|p| [p[0], 2.0 * h - p[1], p[2]]);
        assert!(area(&seen.clip, triangle) * area(&mirrored.clip, triangle) > 0.0);
        assert!(
            area(&seen.clip, mirror) * area(&mirrored.clip, triangle) < 0.0,
            "a reflection alone would turn it"
        );
        let planes = crate::cull::planes(&mirrored.clip);
        assert!(
            !crate::cull::visible([0.0, h as f32 - 2.0, -3.0, 1.0], &planes),
            "a ball under the plane is culled"
        );
        assert!(crate::cull::visible([0.0, h as f32 + 2.0, -3.0, 1.0], &planes));
    }

    #[test]
    fn the_mirror_is_one_target_and_pass_before_the_first_meshes_pass_which_reads_it() {
        let mut graph = Graph::implicit_3d().mirrored(-1.0, vec!["floor".to_owned()], Size::Divided(2));
        graph.raster.samples = 4;
        let names: Vec<&str> = graph.passes.iter().map(|pass| pass.name.as_str()).collect();
        assert_eq!(names, ["mirrored", "meshes", "layers"]);
        assert_eq!(graph.passes[1].read, ["mirror"]);
        let compiled = graph.compile().unwrap();
        assert_eq!(compiled.raster.samples, 4, "the frame keeps its samples; the mirror has one");
        let lit = |mirrored: bool, mirror: bool| crate::graph::Lit { mirrored, mirror, occlusion: false };
        let kinds = &compiled.pipelines;
        assert!(kinds.contains(&crate::graph::PipelineKind::Meshes(
            Format::Rgba8,
            true,
            0,
            lit(true, false)
        )));
        assert!(kinds.contains(&crate::graph::PipelineKind::Meshes(
            Format::Rgba8,
            true,
            0,
            lit(false, true)
        )));
        // With none, the graph is as it was.
        assert_eq!(Graph::implicit().mirrored(0.0, Vec::new(), Size::Frame), Graph::implicit());
        let mut reads_twice = Graph::implicit_3d().mirrored(0.0, Vec::new(), Size::Frame);
        reads_twice.passes[1].read.push("mirror".to_owned());
        assert!(reads_twice.compile().is_err(), "a pass reads one mirror");
    }
}
