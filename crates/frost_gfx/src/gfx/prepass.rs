//! Record the shared opaque depth prepass.
use super::{Command, Dest, Mesh, Wgpu};
pub(super) use crate::prepass::Prepass;

impl Wgpu {
    pub(super) fn opaque_depth(
        &mut self,
        depth: Option<(u32, bool)>,
        commands: &[Command],
        meshes: &[Mesh],
    ) -> bool {
        let Some((target, true)) = depth else {
            return false;
        };
        let pixels = self.targets[target as usize]
            .as_ref()
            .map_or(0, |(texture, _)| u64::from(texture.width()) * u64::from(texture.height()));
        let calls = self.prepass.prepare(
            commands,
            |mesh| meshes.get(mesh as usize).map_or(0, Mesh::triangles),
            pixels,
        );
        if calls == 0 {
            return false;
        }
        let commands = std::mem::take(&mut self.prepass.commands);
        self.draw_pass(
            "depth.prepass",
            Dest::Nothing,
            Some((target, true)),
            None,
            &commands,
            (&[], meshes, &[]),
            None,
        );
        self.prepass.commands = commands;
        frost_profile::count("draw_calls", calls);
        frost_profile::count("depth_prepass_draws", calls);
        true
    }
}
