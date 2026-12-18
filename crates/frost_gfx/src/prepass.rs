//! Dense opaque geometry can reject hidden fragments before lighting. The prepass
//! biases depth a few units away and leaves the lit pass's strict comparison untouched:
//! coplanar triangles still keep the first writer, unlike an Equal colour pass.
use crate::run::Command;

#[derive(Debug, Default)]
pub(crate) struct Prepass {
    pub(crate) twins: std::collections::HashMap<u32, u32>,
    pub(crate) commands: Vec<Command>,
}
impl Prepass {
    /// The depth twins' commands for a pass of `commands` into a target of `pixels`, and
    /// how many draws they make; 0 when a prepass would not pay (see the end).
    pub(crate) fn prepare(
        &mut self,
        commands: &[Command],
        triangles_of: impl Fn(u32) -> u32,
        pixels: u64,
    ) -> u64 {
        let (mut instances, mut triangles, mut calls, mut twin) = (0u64, 0u64, 0u64, None);
        self.commands.clear();
        // Depth twins share the mesh layout, including group 2. They sample no
        // cookie, so bind white without borrowing the colour pass's images.
        self.commands.push(Command::Cookie(0));
        for command in commands {
            match *command {
                Command::Pipeline(id) => {
                    twin = self.twins.get(&id).copied();
                    if let Some(id) = twin {
                        self.commands.push(Command::Pipeline(id));
                    }
                }
                Command::Mesh { mesh, count, opaque: true, .. } if twin.is_some() => {
                    instances += u64::from(count);
                    triangles += u64::from(triangles_of(mesh)) * u64::from(count);
                    self.commands.push(*command);
                    calls += 1;
                }
                Command::View(_) | Command::MeshInstances(..) => self.commands.push(*command),
                // A draw in a pass of meshes is the depth reset before a view model
                // (`run/views.rs`): what follows it is the rig, which no prepass holds.
                Command::Draw { .. } => break,
                _ => {}
            }
        }
        // Measured on an Apple GPU: 115,000 instances halve the colour pass
        // (15 to 7.5 ms); fixtures/crowd/held's 1,100 gain nothing. Where between the two
        // it starts to pay is not known.
        let crowd = instances >= 4096 && triangles >= 50_000;
        // A dense scene of few, large meshes pays too, while its triangles are no more
        // than twice the target's pixels: the prepass costs about 0.3 ms a million
        // triangles and saves every hidden pixel's lighting (M4 Max, the card's
        // own times: Bistro's exterior, 2.8 M triangles, meshes 66 to 27 ms at 4096x2218
        // and 22 to 13 at 1920x1080; its interior, 1.3 M, 7.4 to 3.9 and 3.4 to 2.0;
        // Zero-Day, 5.9 M, 8.0 to 4.1 + 1.9 at 4096x2218 but 5.6 to 4.4 + 1.9 at
        // 1920x1080, where it loses). The picture is the same either way (`lit` keeps
        // its strict comparison).
        let dense = triangles >= 250_000 && triangles <= 2 * pixels;
        if crowd || dense {
            calls
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn depth_draws_bind_every_group_of_the_mesh_layout() {
        let mut prepass = Prepass::default();
        // Plain and skinned twins use the same three-group mesh layout. A depth
        // pass reads no cookie, but the explicit layout still requires one bound.
        prepass.twins.extend([(7, 9), (8, 10)]);
        let commands = [
            Command::Cookie(4),
            Command::MeshInstances(2, 120_000),
            Command::Pipeline(7),
            Command::View(3),
            Command::Mesh { mesh: 0, first: 0, count: 4600, tile: None, opaque: true, outline: false },
            Command::Pipeline(8),
            Command::View(3),
            Command::Mesh { mesh: 1, first: 4600, count: 400, tile: None, opaque: true, outline: false },
        ];
        assert_eq!(prepass.prepare(&commands, |_| 100, 0), 2);
        let (mut view, mut cookie) = (false, false);
        for command in &prepass.commands {
            match command {
                Command::View(_) => view = true,
                Command::Cookie(id) => {
                    assert_eq!(*id, 0, "depth needs no external images");
                    cookie = true;
                }
                Command::Mesh { .. } => {
                    // Mesh::draw binds group 1 (paint, including corner joints).
                    assert!(view && cookie, "view/joints and cookie must precede every draw");
                }
                _ => {}
            }
        }
    }

    #[test]
    fn only_dense_opaque_runs_with_a_warmed_twin_are_prepassed() {
        let mut prepass = Prepass::default();
        prepass.twins.insert(7, 9);
        let draw =
            |count, opaque| Command::Mesh { mesh: 0, first: 0, count, tile: None, opaque, outline: false };
        let commands = [
            Command::Pipeline(7),
            Command::View(3),
            draw(4600, true),
            draw(10, false),
            Command::Pipeline(8),
            draw(4600, true),
        ];
        assert_eq!(prepass.prepare(&commands, |_| 100, 0), 1);
        assert_eq!(prepass.commands.iter().filter(|c| matches!(c, Command::Mesh { .. })).count(), 1);
        assert_eq!(prepass.prepare(&[Command::Pipeline(7), draw(10, true)], |_| 100, 0), 0);
        assert_eq!(prepass.prepare(&[Command::Pipeline(7), draw(4600, false)], |_| 100, 0), 0);
        assert_eq!(prepass.prepare(&commands, |_| 2, 0), 0);
    }

    #[test]
    fn a_few_large_meshes_are_prepassed_while_their_triangles_fit_the_pixels() {
        let mut prepass = Prepass::default();
        prepass.twins.insert(7, 9);
        let draw =
            |mesh| Command::Mesh { mesh, first: 0, count: 1, tile: None, opaque: true, outline: false };
        // Bistro's exterior: 533 draws of 2.8 M triangles in all.
        let commands: Vec<Command> =
            std::iter::once(Command::Pipeline(7)).chain((0..533).map(draw)).collect();
        let (hd, wide) = (1920 * 1080, 4096 * 2218);
        assert_eq!(prepass.prepare(&commands, |_| 5_300, hd), 533, "2.8 M triangles in 2.1 M pixels");
        assert_eq!(prepass.prepare(&commands, |_| 5_300, wide), 533);
        // Zero-Day's 5.9 M triangles: over twice 1080p's pixels, within 4096x2218's.
        assert_eq!(prepass.prepare(&commands, |_| 11_000, hd), 0);
        assert_eq!(prepass.prepare(&commands, |_| 11_000, wide), 533);
        // A small scene keeps the colour pass alone, as before.
        assert_eq!(prepass.prepare(&commands, |_| 400, hd), 0);
    }
}
