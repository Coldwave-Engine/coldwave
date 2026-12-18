//! A shader's module is made once for each text. A graph asks for a pipeline per pass, per
//! material and per way of drawing (which faces, by coverage, bent by joints), and many of
//! them are one text with other pipeline settings: parsing and checking that text again for
//! each was most of the wait before a game's first picture.
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use super::{block_on, Wgpu};

/// The modules made so far, by their text. A pipeline keeps its module alive whether or
/// not it is also here, so keeping them costs the map alone.
#[derive(Debug, Default)]
pub(super) struct Modules {
    made: HashMap<(usize, u64, u64), wgpu::ShaderModule>,
    /// How many texts were parsed: one for each that differs.
    pub(super) parsed: usize,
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

impl Wgpu {
    /// The module of `wgsl`: the one made for the same text before, or a new one. A text
    /// the device refuses is not kept, and what the device said of it is returned.
    pub(crate) fn module(&mut self, label: &'static str, wgsl: String) -> Result<wgpu::ShaderModule, String> {
        let name = name(&wgsl);
        if let Some(module) = self.modules.made.get(&name) {
            return Ok(module.clone());
        }
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(wgsl.into()),
        });
        if let Some(error) = block_on(scope.pop()) {
            return Err(error.to_string());
        }
        self.modules.parsed += 1;
        self.modules.made.insert(name, module.clone());
        Ok(module)
    }
}
