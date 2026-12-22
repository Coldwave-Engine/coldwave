//! Recording device: count real runner work without a graphics adapter.
use super::*;
use crate::{graph::Graph, Camera, Color, Shadow, SpotShadow};

#[derive(Default)]
struct Recorder {
    next: u32,
    compute: bool,
    plans: Vec<Vec<u8>>,
    targets: Vec<(u32, u32)>,
    passes: usize,
    pipelines: usize,
    cookies: Vec<u32>,
    formats: Vec<Format>,
    hdr: Vec<(PipelineKind, bool)>,
    draws: usize,
    attachments: Vec<(u32, Format, u32)>,
    resolves: Vec<u32>,
    modes: Vec<(u32, PipelineKind, crate::raster::Mode)>,
    drawn: Vec<u32>,
    freed: Vec<u32>,
    recorded: Vec<RecordedPass>,
    reads: Vec<[u32; 2]>,
    joint_rows: Vec<u32>,
    /// Each shadow group, by its number, and the frame's floats it was made with.
    shadow_groups: std::collections::HashMap<u32, u32>,
    /// Whether each view group was asked with the grid's bindings (a game with baked light).
    baked_views: Vec<bool>,
    joints_written: Vec<usize>,
    buffers: std::collections::HashMap<u32, Vec<u8>>,
    uploads: Vec<(u32, usize)>,
}
struct RecordedPass {
    name: String,
    instances: Vec<u8>,
    target: Option<u32>,
    multisample: Option<(u32, bool)>,
    clear: Option<[f64; 4]>,
    depth: Option<(u32, bool)>,
    commands: Vec<Command>,
}
impl Recorder {
    fn id(&mut self) -> u32 {
        self.next += 1;
        self.next
    }
}
impl Device for Recorder {
    type View = ();
    type Image = ();
    type Mesh = (bool, bool);
    fn placed(_: &()) -> (u32, u32, bool) {
        (0, 0, false)
    }
    fn window(_: &()) -> bool {
        false
    }
    fn paint(paint: &(bool, bool)) -> (bool, bool) {
        *paint
    }
    fn compute_culling(&self) -> bool {
        self.compute
    }
    fn cull(&mut self, _: u32, _: u32, plan: &crate::cull::Plan) -> bool {
        self.plans.push(plan.bytes.clone());
        true
    }
    fn samplers(&mut self, _: bool) {}
    fn buffer(&mut self, bytes: u64, _: BufferUse) -> u32 {
        let id = self.id();
        self.buffers.insert(id, vec![0; bytes as usize]);
        id
    }
    fn write_at(&mut self, buffer: u32, offset: u64, bytes: &[u8]) {
        self.buffers.get_mut(&buffer).unwrap()[offset as usize..offset as usize + bytes.len()]
            .copy_from_slice(bytes);
        self.uploads.push((buffer, bytes.len()));
    }
    fn copy_buffer(&mut self, from: u32, to: u32, read: u64, write: u64, bytes: u64) {
        let bytes = self.buffers[&from][read as usize..(read + bytes) as usize].to_vec();
        self.buffers.get_mut(&to).unwrap()[write as usize..write as usize + bytes.len()]
            .copy_from_slice(&bytes);
    }
    fn free_buffer(&mut self, buffer: u32) {
        self.buffers.remove(&buffer);
    }
    fn uniforms(&mut self, _: u32) -> u32 {
        self.id()
    }
    #[cfg(feature = "lights2d")]
    fn lights2d(&mut self, _: &[u8]) {}
    fn target(&mut self, format: Format, w: u32, h: u32, samples: u32, _: bool) -> u32 {
        self.targets.push((w, h));
        self.formats.push(format);
        let id = self.id();
        self.attachments.push((id, format, samples));
        id
    }
    fn free_target(&mut self, id: u32) {
        self.freed.push(id);
    }
    fn view(
        &mut self,
        _: u32,
        _: Option<u32>,
        _: Option<u32>,
        _: Option<u32>,
        _: [Option<u32>; 2],
        _: u32,
        read: crate::run::Read<'_>,
    ) -> u32 {
        self.baked_views.push(read.bakes);
        self.id()
    }
    fn shadow_group(&mut self, _: u32, joints: u32) -> u32 {
        let id = self.id();
        self.shadow_groups.insert(id, joints);
        id
    }
    fn joints(&mut self, rows: u32) -> u32 {
        self.joint_rows.push(rows);
        self.id()
    }
    fn write_joints(&mut self, _: u32, _: u32, bytes: &[u8]) {
        self.joints_written.push(bytes.len());
    }
    fn shadow_pipeline(&mut self, _: &[MaterialSpec], _: u32, _: bool) -> Result<u32, GfxError> {
        self.pipelines += 1;
        Ok(self.id())
    }
    fn effect(&mut self, reads: [u32; 3], _: u32) -> u32 {
        self.reads.push([reads[0], reads[1]]);
        self.id()
    }
    fn picture(&mut self, _: u32) -> u32 {
        self.id()
    }
    fn free_group(&mut self, _: u32) {}
    fn pipeline(
        &mut self,
        kind: &PipelineKind,
        _: &[MaterialSpec],
        _: &[EffectSpec],
        mode: crate::raster::Mode,
    ) -> Result<u32, GfxError> {
        self.hdr.push((kind.clone(), mode.hdr));
        let id = self.id();
        self.modes.push((id, kind.clone(), mode));
        Ok(id)
    }
    fn pass(
        &mut self,
        name: &str,
        into: Dest<'_, ()>,
        depth: Option<(u32, bool)>,
        clear: Option<[f64; 4]>,
        commands: &[Command],
        _: crate::run::Things<'_, Self>,
        multisample: Option<(u32, bool)>,
    ) {
        self.draws += 1;
        let instances = commands
            .iter()
            .find_map(|command| match command {
                Command::MeshInstances(buffer, bytes) => {
                    Some(self.buffers[buffer][..*bytes as usize].to_vec())
                }
                _ => None,
            })
            .unwrap_or_default();
        self.recorded.push(RecordedPass {
            name: name.to_owned(),
            instances,
            target: if let Dest::Target(id) | Dest::Beside(id, _) = into { Some(id) } else { None },
            multisample,
            clear,
            depth,
            commands: commands.to_vec(),
        });
        if let Some((id, _)) = multisample {
            self.resolves.push(id);
        }
        self.drawn.extend(commands.iter().filter_map(|c| {
            if let Command::Pipeline(id) = c {
                Some(*id)
            } else {
                None
            }
        }));
        self.cookies.extend(commands.iter().filter_map(|c| match c {
            Command::Cookie(at) => Some(*at),
            _ => None,
        }));
        if matches!(into, Dest::Nothing) {
            self.passes += 1;
        }
    }
    fn submit(&mut self) {}
}

#[test]
fn torch_off_allocates_no_map_or_pipeline_and_draws_no_pass_even_after_on() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let mut batch = Batch::new(Color::rgb(0), Camera::pixels(64.0, 64.0), &[]);
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
    assert_eq!(device.passes, 0);
    assert_eq!(device.pipelines, 0);
    assert_eq!(device.targets, [(64, 64)]);
    let shadow = Shadow { clip: batch.view.clip, lift: 0.01, bias: 0.0001 };
    batch.view.spot_shadow = Some(SpotShadow { light: 0, shadow });
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
    assert_eq!(device.passes, 1);
    assert_eq!(device.targets.last(), Some(&(1024, 1024)));
    let made = device.next;
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
    assert_eq!(device.next, made, "resources reused");
    assert_eq!(device.passes, 1, "the map is kept: nothing moved");
    batch.view.spot_shadow = None;
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
    assert_eq!(device.next, made);
    assert_eq!(device.passes, 1);
    batch.view.shadow = Some(shadow);
    batch.view.spot_shadow = Some(SpotShadow { light: 0, shadow });
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
    assert_eq!(
        device.passes, 3,
        "sun and torch coexist, the torch's map drawn again after a frame with none"
    );
}

#[test]
fn cookie_uses_existing_picture_binding_without_a_new_resource_or_pass() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let mut batch = Batch::new(Color::rgb(0), Camera::pixels(64.0, 64.0), &[]);
    batch.view.spot_shadow =
        Some(SpotShadow { light: 0, shadow: Shadow { clip: batch.view.clip, lift: 0.01, bias: 0.0001 } });
    runner.frame(&mut device, &(), (64, 64), &batch, &[(), ()], &[]);
    assert_eq!(device.cookies.last(), Some(&0));
    let resources = device.next;
    batch.view.cookie = Some(1);
    runner.frame(&mut device, &(), (64, 64), &batch, &[(), ()], &[]);
    assert_eq!(device.cookies.last(), Some(&2));
    assert_eq!(device.next, resources);
    assert_eq!(device.passes, 1, "the spot's map, drawn once and kept: nothing moved");
    batch.view.cookie = None;
    runner.frame(&mut device, &(), (64, 64), &batch, &[(), ()], &[]);
    assert_eq!(device.cookies.last(), Some(&0));
    assert_eq!(device.next, resources);
}

#[test]
fn aces_is_an_explicit_float_target_and_presentation_pass_without_off_path_work() {
    use crate::graph::{PassSpec, TargetSpec};
    let mut graph = Graph::implicit_3d();
    let plain = graph.compile().unwrap();
    graph.targets.push(TargetSpec {
        name: "light".into(),
        format: Format::Rgba16Float,
        size: crate::graph::Size::Frame,
    });
    graph.passes[0].into = "light".into();
    graph.passes.insert(
        1,
        PassSpec {
            name: "present".into(),
            work: Work::Effect { name: "aces".into(), threshold: 0.0, strength: 1.45 },
            into: "frame".into(),
            read: vec!["light".into()],
            depth: None,
        },
    );
    let mut device = Recorder::default();
    let batch = Batch::new(Color::rgb(0x183040), Camera::pixels(64.0, 64.0), &[]);
    for (compiled, count, floats) in [(plain.clone(), 2, 0), (graph.compile().unwrap(), 3, 1), (plain, 2, 0)]
    {
        device.formats.clear();
        device.hdr.clear();
        device.draws = 0;
        let mut runner = Runner::new(&mut device, compiled).unwrap();
        runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
        assert_eq!(device.draws, count);
        assert_eq!(device.formats.iter().filter(|f| **f == Format::Rgba16Float).count(), floats);
        assert_eq!(device.hdr.iter().any(|(_, hdr)| *hdr), floats == 1);
        let made = device.targets.len();
        runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
        assert_eq!(device.targets.len(), made, "no per-frame target creation");
    }
    // Even an existing float graph keeps its old encoding until ACES is requested.
    graph.passes[1].work = Work::Effect { name: "copy".into(), threshold: 0.0, strength: 1.0 };
    device.hdr.clear();
    Runner::new(&mut device, graph.compile().unwrap()).unwrap();
    assert!(device.hdr.iter().all(|(_, hdr)| !hdr));
}

#[test]
fn msaa_resolves_float_colour_reuses_resources_and_leaves_shadow_maps_single_sampled() {
    use crate::graph::{Format, PassSpec, TargetSpec};
    let mut graph = Graph::implicit_3d();
    graph.raster.samples = 4;
    graph.targets.push(TargetSpec {
        name: "radiance".into(),
        format: Format::Rgba16Float,
        size: crate::graph::Size::Frame,
    });
    graph.passes[0].into = "radiance".into();
    graph.passes.insert(
        1,
        PassSpec {
            name: "tone".into(),
            into: "frame".into(),
            depth: None,
            read: vec!["radiance".into()],
            work: Work::Effect { name: "copy".into(), threshold: 0.0, strength: 1.0 },
        },
    );
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, graph.compile().unwrap()).unwrap();
    let mut batch = Batch::new(Color::rgb(0), Camera::pixels(64.0, 64.0), &[]);
    let shadow = Shadow { clip: batch.view.clip, lift: 0.01, bias: 0.0001 };
    batch.view.shadow = Some(shadow);
    batch.view.spot_shadow = Some(SpotShadow { light: 0, shadow });
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
    let samples: Vec<_> = device.attachments.iter().map(|(_, format, samples)| (*format, *samples)).collect();
    assert_eq!(
        samples,
        [
            (Format::Depth, 4),
            (Format::Rgba16Float, 1),
            (Format::Rgba16Float, 4),
            (Format::Depth, 1),
            (Format::Depth, 1)
        ]
    );
    assert_eq!(device.resolves.len(), 1);
    let made = device.next;
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
    assert_eq!(device.next, made, "steady frames allocate no new resources");
    runner.frame(&mut device, &(), (128, 64), &batch, &[], &[]);
    assert_eq!(device.freed.len(), 3, "resize releases only graph colour/depth and MSAA attachments");
}

#[test]
fn culling_splits_mirrored_instances_and_coverage_is_only_for_masks() {
    let mut graph = Graph::implicit_3d();
    graph.raster.samples = 4;
    graph.raster.cull = true;
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, graph.compile().unwrap()).unwrap();
    let draw = crate::MeshDraw {
        mesh: 0,
        rows: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]],
        color: Color::rgb(0xffffff),
        material: 0,
        own: [0.; 4],
        look: crate::MeshDraw::MODEL_S,
        emission: [0.; 4],
        tile: None,
        skin: 0,
        dither: 0.0,
        outline: crate::MeshDraw::NO_OUTLINE,
        uv: [0.0; 2],
        solid: false,
    };
    let mut mirror = draw;
    mirror.rows[0][0] = -1.;
    let draws = [draw, mirror, crate::MeshDraw { mesh: 1, ..draw }, crate::MeshDraw { mesh: 2, ..draw }];
    let batch = Batch { meshes: &draws, ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]) };
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false), (true, true), (true, false)]);
    let modes: Vec<_> = device
        .drawn
        .iter()
        .filter_map(|id| {
            device
                .modes
                .iter()
                .find(|(made, kind, _)| made == id && matches!(kind, PipelineKind::Meshes(..)))
                .map(|(_, _, m)| (m.faces, m.coverage))
        })
        .collect();
    assert_eq!(modes, [(1, false), (2, false), (0, true), (0, false)]);
}

/// Only a masked part drawn with one sample is drawn by a module that can discard a
/// pixel: its variants are made when a masked mesh is there, of each of the
/// pipeline's choices by faces, and with its skinned one where posed meshes were drawn.
#[test]
fn only_a_masked_part_with_one_sample_is_drawn_by_a_module_that_discards() {
    let mut graph = Graph::implicit_3d();
    graph.raster.cull = true;
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, graph.compile().unwrap()).unwrap();
    assert!(device.modes.iter().all(|(_, _, mode)| !mode.mask), "none is made before a masked mesh is");
    runner.warm(&mut device, crate::Warm { posed: true, ..Default::default() });
    let draw = crate::MeshDraw {
        mesh: 0,
        rows: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]],
        color: Color::rgb(0xffffff),
        material: 0,
        own: [0.; 4],
        look: crate::MeshDraw::MODEL_S,
        emission: [0.; 4],
        tile: None,
        skin: 0,
        dither: 0.0,
        outline: crate::MeshDraw::NO_OUTLINE,
        uv: [0.0; 2],
        solid: false,
    };
    let mut mirror = crate::MeshDraw { mesh: 1, ..draw };
    mirror.rows[0][0] = -1.;
    let posed = crate::MeshDraw { mesh: 1, skin: 1, ..draw };
    let draws =
        [draw, crate::MeshDraw { mesh: 1, ..draw }, mirror, crate::MeshDraw { mesh: 2, ..draw }, posed];
    let batch = Batch { meshes: &draws, ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]) };
    // A whole part, a masked one with one side, and a masked one with two.
    let meshes = [(false, false), (false, true), (true, true)];
    let made = device.modes.len();
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &meshes);
    let lit = |id: &u32| {
        let found = device
            .modes
            .iter()
            .find(|(made, kind, _)| made == id && matches!(kind, PipelineKind::Meshes(..)));
        found.map(|(_, _, mode)| (mode.faces, mode.mask, mode.skin))
    };
    let modes: Vec<_> = device.drawn.iter().filter_map(lit).collect();
    assert_eq!(
        modes,
        [(1, false, false), (1, true, false), (2, true, false), (0, true, false), (1, true, true)],
        "the whole part by the module that cannot discard, each masked one by its own"
    );
    assert!(device.modes[made..].iter().all(|(_, _, mode)| mode.mask), "and nothing else was made for them");
    let count = device.modes.len();
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &meshes);
    assert_eq!(device.modes.len(), count, "once");
}

#[test]
fn default_raster_has_no_resolve_target_or_extra_pipeline() {
    let graph = Graph::implicit_3d().compile().unwrap();
    let count = graph.pipelines.len();
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, graph).unwrap();
    let batch = Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]);
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
    assert_eq!(device.modes.len(), count);
    assert!(device.resolves.is_empty());
    assert!(device.attachments.iter().all(|(_, _, samples)| *samples == 1));
}

#[test]
fn sky_and_meshes_share_samples_then_ui_uses_the_resolved_frame() {
    let mut graph = Graph::implicit_sky();
    graph.raster.samples = 4;
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, graph.compile().unwrap()).unwrap();
    let batch = Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]);
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
    assert_eq!(device.resolves.len(), 2);
    assert_eq!(device.resolves[0], device.resolves[1]);
    assert_eq!(device.attachments.len(), 2, "one depth and one MSAA colour; UI adds no attachment");
    assert!(device
        .modes
        .iter()
        .filter(|(_, kind, _)| matches!(kind, PipelineKind::Sky(..)))
        .all(|(_, _, mode)| mode.samples == 4));
    assert!(device
        .modes
        .iter()
        .filter(|(_, kind, _)| matches!(kind, PipelineKind::Quads(..)))
        .all(|(_, _, mode)| mode.samples == 1));
}

#[test]
fn hdr_msaa_resolves_linear_sky_and_meshes_before_aces_then_single_sample_ui() {
    use crate::graph::{PassSpec, TargetSpec};
    let mut graph = Graph::implicit_sky();
    graph.raster.samples = 4;
    graph.raster.cull = true;
    graph.targets.push(TargetSpec {
        name: "radiance".into(),
        format: Format::Rgba16Float,
        size: crate::graph::Size::Frame,
    });
    for pass in &mut graph.passes[..2] {
        pass.into = "radiance".into();
    }
    graph.passes.insert(
        2,
        PassSpec {
            name: "present".into(),
            into: "frame".into(),
            depth: None,
            read: vec!["radiance".into()],
            work: Work::Effect { name: "aces".into(), threshold: 0.0, strength: 1.45 },
        },
    );
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, graph.compile().unwrap()).unwrap();
    let quads = [Quad::flat(8., 8., 4., 4., Color::rgb(0x808080))];
    let rows = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]];
    let draw = MeshDraw { rows, emission: [8., 2., 1., 1.], ..bindings::mesh() };
    let draws = [draw, draw];
    let mut batch = Batch::new(Color::rgb(0x183040), Camera::pixels(64., 64.), &quads);
    batch.meshes = &draws;
    batch.specks = 1;
    batch.view.sky = Some(crate::SkyView::default());
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, true)]);
    assert_eq!(device.recorded.len(), 4, "sky, meshes, ACES, UI");
    let passes = &device.recorded;
    let resolved = passes[0].target.unwrap();
    let (sampled, kept) = passes[0].multisample.unwrap();
    assert!(kept, "the sky's samples are kept for the meshes");
    assert_eq!(passes[1].target, Some(resolved));
    assert_eq!(passes[1].multisample, Some((sampled, false)), "the last pass into them only resolves");
    assert!(device.attachments.contains(&(resolved, Format::Rgba16Float, 1)));
    assert!(device.attachments.contains(&(sampled, Format::Rgba16Float, 4)));
    assert!(!device.attachments.iter().any(|(_, format, _)| *format == Format::Rgba8));
    assert_eq!(device.reads, [[resolved, resolved]], "ACES reads the float resolve");
    assert_eq!(passes[0].clear.unwrap()[0], f64::from(crate::lit::linear(24. / 255.)));
    assert!(passes[1].clear.is_none(), "meshes retain the sky's samples");
    for pass in &passes[2..] {
        assert_eq!(pass.target, None, "presentation and UI draw into the frame");
        assert_eq!(pass.multisample, None);
    }
    let kinds = |pass: &RecordedPass| -> Vec<_> {
        pass.commands
            .iter()
            .filter_map(|command| {
                let Command::Pipeline(id) = command else { return None };
                device.modes.iter().find(|(made, _, _)| made == id).map(|(_, kind, mode)| (kind, mode))
            })
            .collect()
    };
    assert!(matches!(kinds(&passes[0])[0].0, PipelineKind::Sky(Format::Rgba16Float)));
    assert!(kinds(&passes[1]).iter().any(|(_, mode)| mode.coverage && mode.faces == 1));
    assert!(kinds(&passes[1]).iter().any(|(kind, _)| matches!(kind, PipelineKind::Specks(..))));
    for pass in &passes[..2] {
        assert!(kinds(pass).iter().all(|(_, mode)| mode.hdr && mode.samples == 4));
    }
    assert!(
        matches!(kinds(&passes[2])[0].0, PipelineKind::Effect(name, Format::Rgba8, false) if name == "aces")
    );
    assert!(matches!(kinds(&passes[3])[0].0, PipelineKind::Quads(Format::Rgba8)));
    assert!(kinds(&passes[3]).iter().all(|(_, mode)| !mode.hdr && mode.samples == 1));
    assert!(passes[3].clear.is_none(), "UI loads the tone-mapped frame");
}

#[test]
fn the_frame_s_joints_are_written_each_frame_and_their_picture_grows_only_when_outgrown() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let mut batch = Batch::new(Color::rgb(0), Camera::pixels(64.0, 64.0), &[]);
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
    assert_eq!(
        (device.joint_rows.as_slice(), device.joints_written.len()),
        (&[1][..], 0),
        "nothing to write"
    );
    let row = crate::skin::ROW as usize * crate::skin::TEXEL;
    let few = vec![[0.0; 4]; 3 * 66 * 16];
    batch.joints = &few;
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
    assert_eq!(device.joint_rows, [1, 4], "3,168 texels are four rows");
    assert_eq!(device.joints_written, [4 * row, 4 * row], "whole rows, each frame");
    let made = device.next;
    let fewer = vec![[0.0; 4]; 10];
    batch.joints = &fewer;
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
    assert_eq!((device.next, device.joints_written.last()), (made, Some(&row)), "no new picture or group");
}

/// A frame poses as many joints whatever sky it has: the frame's floats keep the rows of the
/// largest pictured sky whether it has one or not, so a sky never takes joints from it; and
/// a frame that poses more is refused aloud, never cut short.
#[test]
fn a_frame_poses_as_many_joints_whatever_its_sky_and_one_more_is_refused_aloud() {
    // 2,048 rows but the sky's 192 and its largest picture's 1,024, of 1,024 texels; three a joint.
    let most = 283_989;
    assert_eq!(crate::MOST_JOINTS, most);
    let mut biggest = crate::SkyData::default();
    biggest.set_picture(1024);
    biggest.prepare_upload();
    for sky in [None, Some(std::sync::Arc::new(biggest))] {
        let pose = |joints: usize| {
            let mut device = Recorder::default();
            let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
            let texels = vec![[1.0; 4]; joints * 3];
            let mut batch =
                Batch { joints: &texels, ..Batch::new(Color::rgb(0), Camera::pixels(64.0, 64.0), &[]) };
            batch.view.atmosphere = sky.clone();
            let frame = || runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(frame))
                .map(|()| device.joints_written.clone())
        };
        let written = pose(most).expect("the most a frame poses");
        assert!(
            written.last().is_some_and(|bytes| *bytes >= most * 3 * crate::skin::TEXEL),
            "every joint written"
        );
        assert!(pose(most + 1).is_err(), "one more is refused, with a sky ({}) or not", sky.is_some());
    }
}

#[test]
fn skinned_pipelines_are_made_once_when_a_posed_mesh_is_first_drawn_and_only_its_runs_use_them() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let skins = |device: &Recorder| device.modes.iter().filter(|(_, _, mode)| mode.skin).count();
    let plain = crate::MeshDraw {
        mesh: 0,
        rows: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]],
        color: Color::rgb(0xffffff),
        material: 0,
        own: [0.0; 4],
        look: crate::MeshDraw::MODEL_S,
        emission: [0.0; 4],
        tile: None,
        skin: 0,
        dither: 0.0,
        outline: crate::MeshDraw::NO_OUTLINE,
        uv: [0.0; 2],
        solid: false,
    };
    let unposed = [plain, plain];
    let mut batch = Batch { meshes: &unposed, ..Batch::new(Color::rgb(0), Camera::pixels(64.0, 64.0), &[]) };
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert_eq!(skins(&device), 0, "a game that poses nothing builds no skinned pipeline");
    let mut warmed = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let before = skins(&device);
    warmed.warm(&mut device, crate::Warm { posed: true, ..Default::default() });
    let made = skins(&device) - before;
    assert!(made > 0, "made as the game loads");
    let posed = [plain, crate::MeshDraw { skin: 1, ..plain }];
    let at_play = Batch { meshes: &posed, ..batch.clone() };
    warmed.frame(&mut device, &(), (64, 64), &at_play, &[], &[(false, false)]);
    assert_eq!(skins(&device) - before, made, "and none while it plays");
    let posed = [plain, crate::MeshDraw { skin: 1, ..plain }];
    batch.meshes = &posed;
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    let made = skins(&device);
    assert!(made > 0);
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert_eq!(skins(&device), made, "made once");
    let bent: Vec<u32> = device.modes.iter().filter(|(_, _, mode)| mode.skin).map(|(id, _, _)| *id).collect();
    let used = |commands: &[Command]| {
        commands
            .iter()
            .filter_map(|c| if let Command::Pipeline(p) = c { Some(*p) } else { None })
            .collect::<Vec<_>>()
    };
    let meshed = device
        .recorded
        .iter()
        .rev()
        .find(|pass| pass.commands.iter().any(|c| matches!(c, Command::Mesh { .. })));
    let last = meshed.map(|pass| used(&pass.commands)).unwrap_or_default();
    assert_eq!(last.iter().filter(|p| bent.contains(p)).count(), 1, "the posed run alone: {last:?}");
    assert_eq!(last.len(), 2, "a plain run and a posed one");
}

#[test]
fn a_physical_sky_draws_with_lit_twins_made_once_and_a_frame_without_one_never_does() {
    // A sky as the renderer hands one over: its bytes made, which the frame's picture holds.
    let sky = || {
        let mut sky = crate::SkyData::default();
        sky.prepare_upload();
        sky
    };
    let mut graph = Graph::implicit_3d();
    graph.raster.cull = true;
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, graph.compile().unwrap()).unwrap();
    let draw = crate::MeshDraw {
        mesh: 0,
        rows: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]],
        color: Color::rgb(0xffffff),
        material: 0,
        own: [0.; 4],
        look: crate::MeshDraw::MODEL_S,
        emission: [0.; 4],
        tile: None,
        skin: 0,
        dither: 0.0,
        outline: crate::MeshDraw::NO_OUTLINE,
        uv: [0.0; 2],
        solid: false,
    };
    let draws = [draw];
    let mut batch = Batch { meshes: &draws, ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]) };
    let physical = |device: &Recorder| -> Vec<(bool, bool)> {
        let pass = device
            .recorded
            .iter()
            .rev()
            .find(|pass| pass.commands.iter().any(|c| matches!(c, Command::Mesh { .. })))
            .unwrap();
        pass.commands
            .iter()
            .filter_map(|command| {
                let Command::Pipeline(id) = command else { return None };
                device
                    .modes
                    .iter()
                    .find(|(made, _, _)| made == id)
                    .map(|(_, _, mode)| (mode.physical, mode.skin))
            })
            .collect()
    };
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert_eq!(physical(&device), [(false, false)]);
    assert!(device.modes.iter().all(|(_, _, mode)| !mode.physical), "none made before a physical sky");
    let plain = device.modes.len();
    batch.view.atmosphere = Some(std::sync::Arc::new(sky()));
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert_eq!(physical(&device), [(true, false)]);
    let twins = device.modes.len() - plain;
    let lit =
        device.modes[..plain].iter().filter(|(_, kind, _)| matches!(kind, PipelineKind::Meshes(..))).count();
    assert_eq!(twins, lit, "one twin for each lit pipeline and variant");
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert_eq!(device.modes.len() - plain, twins, "made once");
    batch.view.atmosphere = None;
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert_eq!(physical(&device), [(false, false)], "the sky gone, the plain pipelines again");
    // A posed mesh under the sky: its skinned pipeline's twin, made once skinned ones are.
    let posed = [crate::MeshDraw { skin: 1, ..draw }];
    batch.meshes = &posed;
    batch.view.atmosphere = Some(std::sync::Arc::new(sky()));
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert_eq!(physical(&device), [(true, true)], "both specialisations at once");
    // A thing fading through a screen door under the sky: its door pipeline's twin.
    let fading = [crate::MeshDraw { dither: 0.5, ..draw }];
    batch.meshes = &fading;
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    let drawn: Vec<_> = {
        let pass = device
            .recorded
            .iter()
            .rev()
            .find(|pass| pass.commands.iter().any(|c| matches!(c, Command::Mesh { .. })))
            .unwrap();
        pass.commands
            .iter()
            .filter_map(|command| {
                let Command::Pipeline(id) = command else { return None };
                device
                    .modes
                    .iter()
                    .find(|(made, _, _)| made == id)
                    .map(|(_, _, mode)| (mode.physical, mode.dither))
            })
            .collect()
    };
    assert_eq!(drawn, [(true, true)], "a door's twin too");
}

#[test]
fn each_view_compacts_survivors_into_one_run_without_uploading_reordered_payloads() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let draw = |x| MeshDraw {
        mesh: 0,
        rows: [[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, -5.0]],
        color: Color::rgb(0xffffff),
        material: 0,
        own: [0.0; 4],
        look: MeshDraw::MODEL_S,
        emission: [0.0; 4],
        tile: None,
        skin: 0,
        dither: 0.0,
        outline: crate::MeshDraw::NO_OUTLINE,
        uv: [0.0; 2],
        solid: false,
    };
    let draws = [draw(1.0), draw(2.0), draw(3.0)];
    let mut batch = Batch::new(Color::rgb(0), Camera::pixels(64.0, 64.0), &[]);
    batch.meshes = &draws;
    batch.instance_ids = &[(1, 0), (2, 0), (3, 0)];
    batch.visibility = &[(1 << 16) | 1, (1 << 17) | 1, (1 << 16) | (1 << 17)];
    let shadow = Shadow { clip: batch.view.clip, lift: 0.0, bias: 0.0 };
    batch.view.shadow = Some(shadow);
    batch.view.faces[0] = Some(crate::ShadowFace { shadow, at: [0, 0], side: 512 });
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    for (name, selected) in [
        ("meshes", [draws[0], draws[2]]),
        ("shadow.sun", [draws[1], draws[2]]),
        ("shadow.atlas", [draws[0], draws[1]]),
    ] {
        let pass = device.recorded.iter().find(|pass| pass.name == name).unwrap();
        let mut bytes = Vec::new();
        crate::batch::pack_meshes(&selected, &mut bytes);
        assert_eq!(pass.instances, bytes, "{name}");
        let runs: Vec<_> = pass
            .commands
            .iter()
            .filter_map(|command| match command {
                Command::Mesh { first, count, .. } => Some((*first, *count)),
                _ => None,
            })
            .collect();
        assert_eq!(runs, [(0, 2)], "{name} does not split a run round an invisible instance");
    }
    let source = runner.meshes.as_ref().unwrap().source;
    device.uploads.clear();
    let reordered = [draws[2], draws[0]];
    batch.meshes = &reordered;
    batch.instance_ids = &[(3, 0), (1, 0)];
    batch.visibility = &[];
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert!(
        !device.uploads.iter().any(|(buffer, _)| *buffer == source),
        "despawn and reordering upload no payload"
    );
}

#[test]
fn a_few_draws_are_selected_on_the_cpu_where_the_device_could_cull_and_one_out_of_view_is_not_drawn() {
    let mut device = Recorder { compute: true, ..Recorder::default() };
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let draw = |mesh| MeshDraw {
        mesh,
        rows: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.5]],
        color: Color::rgb(0xffffff),
        material: 0,
        own: [0.; 4],
        look: MeshDraw::MODEL_S,
        emission: [0.; 4],
        tile: None,
        skin: 0,
        dither: 0.,
        outline: crate::MeshDraw::NO_OUTLINE,
        uv: [0.0; 2],
        solid: false,
    };
    let draws = [draw(0), draw(1), draw(0)];
    let mut batch = Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]);
    batch.meshes = &draws;
    // The second is far out of view.
    let bounds = [[0., 0., 0.5, 0.1], [100., 0., 0.5, 0.1], [0., 0., 0.5, 0.1]];
    batch.bounds = &bounds;
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false), (false, false)]);
    assert!(device.plans.is_empty(), "nothing is culled on the device");
    let pass = device.recorded.iter().find(|pass| pass.name == "meshes").unwrap();
    let mut bytes = Vec::new();
    crate::batch::pack_meshes(&[draws[0], draws[2]], &mut bytes);
    assert_eq!(pass.instances, bytes, "only what the view holds");
    let meshes: Vec<_> = pass
        .commands
        .iter()
        .filter_map(|command| match command {
            Command::Mesh { mesh, first, count, .. } => Some((*mesh, *first, *count)),
            _ => None,
        })
        .collect();
    assert_eq!(meshes, [(0, 0, 2)], "the draw out of view is not asked of the device");
}

#[test]
fn compute_runs_cover_every_colour_and_shadow_indirect_command_in_order() {
    let mut device = Recorder { compute: true, ..Recorder::default() };
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let mut draws = vec![
        MeshDraw {
            mesh: 0,
            rows: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., -5.]],
            color: Color::rgb(0xffffff),
            material: 0,
            own: [0.; 4],
            look: MeshDraw::MODEL_S,
            emission: [0.; 4],
            tile: None,
            skin: 0,
            dither: 0.,
            outline: crate::MeshDraw::NO_OUTLINE,
            uv: [0.0; 2],
            solid: false,
        };
        // More than a frame the CPU selects whatever the device.
        instances::FEW + 140
    ];
    // Shadow runs join alpha things whose colour draws must each keep their two sides.
    let few = instances::FEW;
    for draw in &mut draws[few + 65..few + 130] {
        draw.look[2] = MeshDraw::BLEND;
    }
    for draw in &mut draws[few + 130..] {
        draw.look[2] = MeshDraw::ADD;
    }
    let mut batch = Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]);
    batch.meshes = &draws;
    batch.specks = 3;
    let bounds = vec![[0., 0., -5., 1.]; draws.len()];
    batch.bounds = &bounds;
    let shadow = Shadow { clip: batch.view.clip, lift: 0., bias: 0. };
    batch.view.shadow = Some(shadow);
    batch.view.faces[0] = Some(crate::ShadowFace { shadow, at: [0, 0], side: 512 });
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    // Supplying an explicit all-visible mask forces the compact-copy path. Borrowing
    // the whole candidate list must produce the identical plan and draw commands.
    let original_plans = device.plans.clone();
    let original_commands: Vec<_> = device.recorded.iter().map(|p| format!("{:?}", p.commands)).collect();
    let mask = vec![u32::MAX; draws.len()];
    batch.visibility = &mask;
    device.plans.clear();
    device.recorded.clear();
    // Drawn again, not kept (`kept.rs`), so the two frames' commands compare.
    runner.forget_shadows();
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert_eq!(device.plans, original_plans);
    assert_eq!(
        device.recorded.iter().map(|p| format!("{:?}", p.commands)).collect::<Vec<_>>(),
        original_commands
    );
    let passes: Vec<_> = device
        .recorded
        .iter()
        .filter(|p| p.commands.iter().any(|c| matches!(c, Command::MeshInstances(..))))
        .collect();
    assert_eq!(passes.len(), device.plans.len());
    for (pass, plan) in passes.iter().zip(&device.plans) {
        let words: Vec<u32> = plan.as_chunks::<4>().0.iter().map(|w| u32::from_le_bytes(*w)).collect();
        let runs: Vec<_> =
            words[26..26 + words[24] as usize * 2].as_chunks::<2>().0.iter().map(|w| (w[0], w[1])).collect();
        assert_eq!(runs[0].0, 0);
        assert!(runs.windows(2).all(|p| p[0].0 + p[0].1 == p[1].0));
        for command in &pass.commands {
            if let Command::Mesh { first, count, .. } = command {
                assert!(runs.contains(&(*first, *count)), "{}: {first}+{count}, {runs:?}", pass.name);
            }
        }
        if pass.name.starts_with("shadow.") {
            assert_eq!(runs, [(0, few as u32 + 130)], "alpha-over shares the shadow run");
        }
    }
}

#[path = "shadow_tests/bindings.rs"]
mod bindings;
#[path = "shadow_tests/cascades.rs"]
mod cascades;
#[path = "shadow_tests/kept.rs"]
mod kept;
#[path = "shadow_tests/many.rs"]
mod many;
#[cfg(feature = "mirror")]
#[path = "shadow_tests/mirror.rs"]
mod mirror;
#[path = "shadow_tests/outlines.rs"]
mod outlines;
#[path = "shadow_tests/steady.rs"]
mod steady;

/// A game with no baked light binds its view as before there was a bake: no view group
/// with the grid's bindings and no pipeline of its modules; one with it, every one.
#[cfg(feature = "baked")]
#[test]
fn only_a_game_with_baked_light_binds_the_grid() {
    for bakes in [false, true] {
        let mut graph = Graph::implicit_3d();
        graph.raster.samples = 1;
        graph.raster.baked = bakes;
        let mut device = Recorder::default();
        let mut runner = Runner::new(&mut device, graph.compile().unwrap()).unwrap();
        let batch = Batch::new(Color::rgb(0), Camera::pixels(64.0, 64.0), &[]);
        runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
        assert!(!device.baked_views.is_empty() && device.baked_views.iter().all(|&with| with == bakes));
        assert!(device.modes.iter().all(|(_, _, mode)| mode.baked == bakes));
    }
}

#[test]
fn only_a_graph_with_taa_draws_motion_and_marks_what_is_see_through() {
    for (graph, steadied) in [(Graph::implicit_3d(), false), (Graph::implicit_3d().steadied(1.0), true)] {
        let mut device = Recorder::default();
        Runner::new(&mut device, graph.compile().unwrap()).unwrap();
        for (_, kind, mode) in &device.modes {
            let lit = matches!(kind, PipelineKind::Meshes(..) | PipelineKind::Specks(..));
            assert_eq!(mode.motion, steadied && matches!(kind, PipelineKind::Distance(..)), "{kind:?}");
            assert_eq!(mode.marks, steadied && lit, "{kind:?}");
        }
    }
}
