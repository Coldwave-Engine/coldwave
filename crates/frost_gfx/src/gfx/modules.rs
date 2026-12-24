//! A shader's module is made once for each text. A graph asks for a pipeline per pass, per
//! material and per way of drawing (which faces, by coverage, bent by joints), and many of
//! them are one text with other pipeline settings: parsing and checking that text again for
//! each was most of the wait before a game's first picture.
//!
//! On the web a mesh's module is made when a pipeline of it is first built ([`super::later`]):
//! a large game asks for three hundred and its first picture draws with some forty. The others
//! are made while it plays, one a frame that has time for it ([`Wgpu::module_ahead`]), so one
//! first drawn late has its module by then. The game's own text was refused at its file and
//! line by the check and the export. What only the page's device refuses, of a module or of a
//! pipeline of it, is said on its console once, and the thing is drawn with the plain
//! material ([`Module::drawn`]): the game plays on.
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
// The pipelines' threads share a module; a page has none, and its device is that thread's.
#[cfg(target_family = "wasm")]
use std::rc::Rc as Shared;
#[cfg(not(target_family = "wasm"))]
use std::sync::Arc as Shared;
use std::sync::{Mutex, OnceLock, PoisonError};
#[cfg(any(test, target_family = "wasm"))]
use std::time::{Duration, Instant};

use super::{block_on, Wgpu};

/// The share of a frame's time a module is made ahead in, counted from the frame's start.
#[cfg(any(test, target_family = "wasm"))]
const AHEAD: Duration = Duration::from_millis(8);

/// The modules by their text. A pipeline keeps its module alive whether or not it is also
/// here, so keeping them costs the map alone.
#[derive(Debug, Default)]
pub(super) struct Modules {
    kept: HashMap<(usize, u64, u64), Module>,
    #[cfg(any(test, target_family = "wasm"))]
    ahead: Ahead,
}

/// The modules asked for to be made later, in that order, and when one was last made ahead
/// and how long it took.
#[cfg(any(test, target_family = "wasm"))]
#[derive(Debug, Default)]
struct Ahead {
    waiting: std::collections::VecDeque<Module>,
    last: Option<(Instant, Duration)>,
}

impl Modules {
    /// How many texts were parsed: one for each that differs and is made.
    pub(super) fn parsed(&self) -> usize {
        self.kept.values().filter(|module| module.0.made.get().is_some()).count()
    }
}

/// A text's name in the map: its length and two hashes of it, in place of its 50,000 bytes.
fn name(wgsl: &str) -> (usize, u64, u64) {
    let hash = |salt: u8| {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        salt.hash(&mut hasher);
        wgsl.hash(&mut hasher);
        hasher.finish()
    };
    (wgsl.len(), hash(0), hash(1))
}

/// A shader's module, made by the first who needs it.
#[derive(Clone, Debug)]
pub(crate) struct Module(Shared<Text>);

struct Text {
    label: &'static str,
    /// Empty once the module is made.
    wgsl: Mutex<String>,
    device: wgpu::Device,
    made: OnceLock<wgpu::ShaderModule>,
    #[cfg(any(test, target_family = "wasm"))]
    plain: Option<Plain>,
}

/// What stands in for a module with a game's functions that the page's device refuses.
#[cfg(any(test, target_family = "wasm"))]
struct Plain {
    /// Whose lines come first in the refused text ([`crate::whose`]).
    whose: String,
    /// How its refusal ends on the console: what is drawn all the same.
    then: &'static str,
    /// The same module with the engine's functions, and that made.
    wgsl: Box<dyn Fn() -> String + Send + Sync>,
    made: OnceLock<wgpu::ShaderModule>,
}

impl std::fmt::Debug for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Text").field("label", &self.label).field("made", &self.made).finish_non_exhaustive()
    }
}

impl Module {
    /// Makes the module if it is not yet: what the device said when it refused the text.
    fn make(&self) -> Option<String> {
        let Text { label, wgsl, device, made, .. } = &*self.0;
        let mut refused = None;
        made.get_or_init(|| {
            let wgsl = std::mem::take(&mut *wgsl.lock().unwrap_or_else(PoisonError::into_inner));
            let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let source = wgpu::ShaderSource::Wgsl(wgsl.as_str().into());
            let module =
                device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source });
            refused = block_on(scope.pop()).map(|error| error.to_string());
            module
        });
        refused
    }

    /// What `make` builds of the module; of the plain one when the page's device refuses the
    /// module or what is built of it. A browser's driver has the last word on a pipeline, so no
    /// check before it is whole, and what it refuses must not end a game that is playing.
    pub(crate) fn drawn<P>(&self, make: impl Fn(&wgpu::ShaderModule) -> P) -> P {
        #[cfg(any(test, target_family = "wasm"))]
        if let Some(plain) = &self.0.plain {
            return self.or_plain(plain, make);
        }
        make(self)
    }

    #[cfg(any(test, target_family = "wasm"))]
    fn or_plain<P>(&self, plain: &Plain, make: impl Fn(&wgpu::ShaderModule) -> P) -> P {
        let device = &self.0.device;
        if plain.made.get().is_none() {
            let mut refused = self.make();
            if refused.is_none() {
                let invalid = device.push_error_scope(wgpu::ErrorFilter::Validation);
                let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
                let made = make(self);
                let internal = block_on(internal.pop());
                let Some(error) = internal.or(block_on(invalid.pop())) else { return made };
                refused = Some(error.to_string());
            }
            crate::whose::tell(crate::whose::refused_late(
                &plain.whose,
                &refused.unwrap_or_default(),
                plain.then,
            ));
        }
        make(plain.made.get_or_init(|| {
            let source = wgpu::ShaderSource::Wgsl((plain.wgsl)().into());
            device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(self.0.label), source })
        }))
    }
}

impl std::ops::Deref for Module {
    type Target = wgpu::ShaderModule;

    fn deref(&self) -> &wgpu::ShaderModule {
        // Nothing stands in for one of the engine's own: its pipeline is refused next.
        if let Some(error) = self.make() {
            eprintln!("{error}");
        }
        self.0.made.get().expect("made above")
    }
}

impl Wgpu {
    /// The module of `wgsl`: the one made for the same text before, or a new one. A text
    /// the device refuses is not kept, and what the device said of it is returned.
    pub(crate) fn module(&mut self, label: &'static str, wgsl: String) -> Result<Module, String> {
        let (name, device) = (name(&wgsl), self.device.clone());
        let module = self.kept(name, || Text::new(label, wgsl, &device));
        if let Some(error) = module.make() {
            self.modules.kept.remove(&name);
            return Err(error);
        }
        Ok(module)
    }

    fn kept(&mut self, name: (usize, u64, u64), new: impl FnOnce() -> Text) -> Module {
        self.modules.kept.entry(name).or_insert_with(|| Module(Shared::new(new()))).clone()
    }
}

impl Text {
    fn new(label: &'static str, wgsl: String, device: &wgpu::Device) -> Self {
        Self {
            label,
            wgsl: Mutex::new(wgsl),
            device: device.clone(),
            made: OnceLock::new(),
            #[cfg(any(test, target_family = "wasm"))]
            plain: None,
        }
    }
}

#[cfg(any(test, target_family = "wasm"))]
impl Wgpu {
    /// The module of `wgsl`, made when a pipeline of it is first built or by
    /// [`Wgpu::module_ahead`], whichever is first. `whose` says which of its first lines are
    /// the game's (empty: none), and `plain` how the console says it is drawn if they are
    /// refused and the text it is drawn with.
    pub(crate) fn module_later(
        &mut self,
        label: &'static str,
        wgsl: String,
        whose: String,
        (then, plain): (&'static str, impl Fn() -> String + Send + Sync + 'static),
    ) -> Module {
        let (name, known, device) = (name(&wgsl), self.modules.kept.len(), self.device.clone());
        let module = self.kept(name, || Text {
            plain: (!whose.is_empty()).then(|| Plain {
                whose,
                then,
                wgsl: Box::new(plain),
                made: OnceLock::new(),
            }),
            ..Text::new(label, wgsl, &device)
        });
        if self.modules.kept.len() > known {
            self.modules.ahead.waiting.push_back(module.clone());
        }
        module
    }

    /// Makes the next module that waits, if the frame that `began` has time left for one as
    /// long as the last; where no frame has, as a slow phone's, one in sixteen times as long
    /// as it takes. Returns whether it made one.
    pub(crate) fn module_ahead(&mut self, began: Instant) -> bool {
        let last = self.modules.ahead.last;
        let fits = last.is_none_or(|(at, took)| began.elapsed() + took <= AHEAD || at.elapsed() >= took * 16);
        if !fits {
            return false;
        }
        // Those a frame drew with since are made.
        while let Some(module) = self.modules.ahead.waiting.pop_front() {
            if module.0.made.get().is_none() {
                let _span = frost_profile::span("module.ahead");
                let at = Instant::now();
                // One refused is said here, and stands in for from its first pipeline on.
                module.drawn(|_| ());
                self.modules.ahead.last = Some((Instant::now(), at.elapsed()));
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILL: &str = "@fragment fn f() -> @location(0) vec4<f32> { return vec4<f32>(0.5); }";

    fn later(wgpu: &mut Wgpu, wgsl: String) -> Module {
        wgpu.module_later("test", wgsl, String::new(), ("", String::new))
    }

    /// What a page does: nothing is made as it is asked for, one a frame is made ahead, and one
    /// first drawn late has its module by then, so its frame makes none.
    #[test]
    fn a_module_asked_for_later_is_made_ahead_one_a_frame_or_when_it_is_drawn_with() {
        let Ok(mut gfx) = crate::Gfx::headless() else {
            eprintln!("skipped: no graphics adapter");
            return;
        };
        let wgpu = &mut gfx.wgpu;
        let before = wgpu.modules.parsed();
        let asked: Vec<Module> = (0..4).map(|at| later(wgpu, format!("{FILL} // {at}"))).collect();
        // The same text again is the same module, and waits once.
        later(wgpu, format!("{FILL} // 3"));
        assert_eq!((wgpu.modules.parsed(), wgpu.modules.ahead.waiting.len()), (before, 4));
        // The first picture draws with the second.
        let _: &wgpu::ShaderModule = &asked[1];
        assert_eq!(wgpu.modules.parsed(), before + 1);
        for made in 2..=4 {
            wgpu.modules.ahead.last = None; // However long the last took here.
            assert!(wgpu.module_ahead(Instant::now()));
            assert_eq!(wgpu.modules.parsed(), before + made);
        }
        assert!(!wgpu.module_ahead(Instant::now()), "none waits");
        // Drawn late: nothing is made then.
        for module in &asked {
            assert_eq!(module.make(), None);
            assert_eq!(*module.0.wgsl.lock().unwrap(), "", "its text is let go of");
        }
        assert_eq!(wgpu.modules.parsed(), before + 4);
    }

    #[test]
    fn a_frame_with_no_time_left_makes_no_module_until_one_is_a_sixteenth_of_the_time() {
        let Ok(mut gfx) = crate::Gfx::headless() else {
            eprintln!("skipped: no graphics adapter");
            return;
        };
        let wgpu = &mut gfx.wgpu;
        later(wgpu, format!("{FILL} // late"));
        let (now, took) = (Instant::now(), Duration::from_millis(20));
        wgpu.modules.ahead.last = Some((now, took));
        assert!(!wgpu.module_ahead(now), "the last took longer than a frame's share");
        wgpu.modules.ahead.last = now.checked_sub(took * 16).map(|at| (at, took));
        assert!(wgpu.module_ahead(now));
    }

    /// A module refused, and one the device takes whose pipeline it refuses, as a browser's
    /// driver may: what is built is built of the plain one, and the device's error goes no
    /// further (it would end the program).
    #[test]
    fn what_a_device_refuses_late_is_drawn_with_the_plain_module() {
        let Ok(mut gfx) = crate::Gfx::headless() else {
            eprintln!("skipped: no graphics adapter");
            return;
        };
        let wgpu = &mut gfx.wgpu;
        let device = wgpu.device.clone();
        let built = |module: &wgpu::ShaderModule| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: None,
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("v"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Always),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: None,
                multiview_mask: None,
                cache: None,
            })
        };
        let plain = "@vertex fn v() -> @builtin(position) vec4<f32> { return vec4<f32>(0.0); }";
        let whose = "//whose:3 art/sea.wgsl|";
        for wrong in ["fn one() -> f32 {\n    return nothing;\n}", FILL, plain] {
            let module =
                wgpu.module_later("test", wrong.to_owned(), whose.to_owned(), ("", || plain.to_owned()));
            let _the_first_and_another = (module.drawn(built), module.drawn(built));
            let stands_in = module.0.plain.as_ref().unwrap().made.get().is_some();
            assert_eq!(stands_in, wrong != plain, "{wrong}");
        }
    }

    #[test]
    fn a_text_refused_late_is_said_at_the_games_file_and_line() {
        let Ok(mut gfx) = crate::Gfx::headless() else {
            eprintln!("skipped: no graphics adapter");
            return;
        };
        let wrong = "fn one() -> f32 { return 1.0; }\nfn two() -> f32 {\n    return nothing;\n}";
        let whose = "\n//whose:1 |3 art/sea.wgsl|1 |";
        let error = later(&mut gfx.wgpu, wrong.to_owned()).make().unwrap();
        let said = crate::whose::refused_late(whose, &error, crate::whose::PLAIN);
        assert!(said.starts_with("the browser refused art/sea.wgsl line 2: "), "{said}");
        assert!(said.contains("nothing"), "{said}");
        // A driver names no line: the files are.
        let said = crate::whose::refused_late(whose, "Shader compilation error: no", "");
        assert!(said.starts_with("the browser refused art/sea.wgsl: Shader compilation error: no"), "{said}");
    }
}
