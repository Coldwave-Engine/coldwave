//! Each collider as the lines that show it: what an overlay draws over a 3D game's
//! picture. A box by its twelve edges, a sphere by three rings, a capsule and a cylinder
//! by their rings and sides, a ground by the rows and columns of its heights, and a mesh
//! or a hull by the edges of its model's triangles: the shape the simulation holds, where
//! the body is now.

use super::{Form, Sim};

/// How many straight pieces draw a ring.
const RING: usize = 24;

/// `point` turned by the quaternion `turn` (x, y, z, w).
fn turned(turn: [f32; 4], point: [f32; 3]) -> [f32; 3] {
    let [x, y, z, w] = turn;
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    };
    let once = cross([x, y, z], point);
    let twice = cross([x, y, z], once);
    [0, 1, 2].map(|side| point[side] + 2.0 * (w * once[side] + twice[side]))
}

/// A part of a ring of `radius` round `middle`, from `from` to `to` of a whole turn, in
/// the plane of the axes `across` and `up`.
fn arc(
    lines: &mut Vec<[[f32; 3]; 2]>,
    middle: [f32; 3],
    radius: f32,
    axes: (usize, usize),
    turn: (f32, f32),
) {
    let pieces = ((turn.1 - turn.0) * RING as f32).round() as usize;
    let at = |piece: usize| {
        let angle = (turn.0 + piece as f32 / RING as f32) * std::f32::consts::TAU;
        let mut point = middle;
        point[axes.0] += radius * frost_core::math::cos(f64::from(angle)) as f32;
        point[axes.1] += radius * frost_core::math::sin(f64::from(angle)) as f32;
        point
    };
    lines.extend((0..pieces).map(|piece| [at(piece), at(piece + 1)]));
}

/// A capsule's or a cylinder's two rings round y at `half` above and below its middle,
/// and the four sides between them.
fn sides(lines: &mut Vec<[[f32; 3]; 2]>, radius: f32, half: f32) {
    for y in [half, -half] {
        arc(lines, [0.0, y, 0.0], radius, (0, 2), (0.0, 1.0));
    }
    for (x, z) in [(radius, 0.0), (-radius, 0.0), (0.0, radius), (0.0, -radius)] {
        lines.push([[x, half, z], [x, -half, z]]);
    }
}

impl Sim {
    /// Every collider as lines in the world's units, in the order of the entities' slots.
    pub(crate) fn wires(&self) -> Vec<crate::Wires3d> {
        let unit = self.settings.unit;
        let wires = |record: &super::Record| {
            let mut lines = Vec::new();
            match record.made.form {
                Form::Box(half) => {
                    let corner = |n: usize| {
                        [0, 1, 2].map(|side| if n >> side & 1 == 1 { half[side] } else { -half[side] })
                    };
                    for n in 0..8 {
                        for side in 0..3 {
                            if n >> side & 1 == 0 {
                                lines.push([corner(n), corner(n | 1 << side)]);
                            }
                        }
                    }
                }
                Form::Sphere(radius) => {
                    for axes in [(0, 1), (0, 2), (2, 1)] {
                        arc(&mut lines, [0.0; 3], radius, axes, (0.0, 1.0));
                    }
                }
                Form::Capsule(radius, half) => {
                    sides(&mut lines, radius, half);
                    for axes in [(0, 1), (2, 1)] {
                        arc(&mut lines, [0.0, half, 0.0], radius, axes, (0.0, 0.5));
                        arc(&mut lines, [0.0, -half, 0.0], radius, axes, (0.5, 1.0));
                    }
                }
                Form::Cylinder(radius, half) => sides(&mut lines, radius, half),
                Form::Ground(at) => {
                    // Its samples from the corner at -x and -z, rows from -z (`jolt.cpp`).
                    let (_, side, cell, heights) = &self.space.grounds[at as usize];
                    let side = *side as usize;
                    let far = 0.5 * (side as f32 - 1.0);
                    let at = |x: usize, z: usize| {
                        [(x as f32 - far) * cell[0], heights[z * side + x], (z as f32 - far) * cell[1]]
                    };
                    for a in 0..side {
                        for b in 1..side {
                            lines.push([at(b - 1, a), at(b, a)]);
                            lines.push([at(a, b - 1), at(a, b)]);
                        }
                    }
                }
                Form::Mesh(key, scale) | Form::Hull(key, scale) => {
                    if let Some(model) = self.space.model(key) {
                        let at = |corner: u32| {
                            let point = model.points[corner as usize];
                            [0, 1, 2].map(|side| point[side] * scale[side])
                        };
                        for [a, b, c] in &model.triangles {
                            lines.extend([[at(*a), at(*b)], [at(*b), at(*c)], [at(*c), at(*a)]]);
                        }
                    }
                }
            }
            let now = self.space.motion(record.number);
            let placed = |point: [f32; 3]| {
                let point = turned(now.turn, point);
                [0, 1, 2].map(|side| (point[side] + now.at[side]) * unit)
            };
            crate::Wires3d {
                body: record.made.role.name(),
                sensor: record.made.stuff.sensor,
                lines: lines.into_iter().map(|[from, to]| [placed(from), placed(to)]).collect(),
            }
        };
        self.slots.iter().flatten().map(wires).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_closes_and_a_turn_turns() {
        let mut lines = Vec::new();
        arc(&mut lines, [1.0, 2.0, 3.0], 2.0, (0, 2), (0.0, 1.0));
        assert_eq!(lines.len(), RING);
        for (at, [from, to]) in lines.iter().enumerate() {
            let next = lines[(at + 1) % RING][0];
            assert!((0..3).all(|side| (to[side] - next[side]).abs() < 1e-5), "piece {at} meets the next");
            let far = ((from[0] - 1.0).powi(2) + (from[2] - 3.0).powi(2)).sqrt();
            assert!((far - 2.0).abs() < 1e-5 && from[1] == 2.0);
        }
        let mut half = Vec::new();
        arc(&mut half, [0.0; 3], 1.0, (0, 1), (0.5, 1.0));
        assert_eq!(half.len(), RING / 2);
        assert!(half.iter().all(|[from, _]| from[1] < 1e-5), "the lower half");
        // A quarter turn about y takes +x to -z.
        let quarter = [0.0, std::f32::consts::FRAC_1_SQRT_2, 0.0, std::f32::consts::FRAC_1_SQRT_2];
        let [x, y, z] = turned(quarter, [1.0, 0.0, 0.0]);
        assert!(x.abs() < 1e-6 && y == 0.0 && (z + 1.0).abs() < 1e-6, "{x} {y} {z}");
    }
}
