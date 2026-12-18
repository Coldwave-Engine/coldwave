//! What stands still, as the navigation bakes its tiles from it: every solid collider of
//! a static body (or of no body at all) and every tilemap's solid tiles, where they are
//! now. Sensors and one-way platforms close nothing; what moves is not in the grid.

use super::{From, Sim};
use crate::ffi::{self, Form};
use crate::nav::flat::Obstacle;
use crate::read::Role;

impl Sim {
    /// Each thing that stands still with its entity's slot, in the order of the slots.
    pub(crate) fn standing(&self) -> Vec<(usize, Obstacle)> {
        let unit = self.settings.unit;
        let mut standing = Vec::new();
        for (slot, record) in self.slots.iter().enumerate() {
            let Some(record) = record else { continue };
            match &record.from {
                From::Collider(made, form) => {
                    if made.role != Role::Static || made.sensor || made.one_way {
                        continue;
                    }
                    let at = self.space.motion(record.body);
                    let (cos, sin) = ffi::cos_sin(at.angle);
                    let place = |x: f32, y: f32| {
                        [(at.x + x * cos - y * sin) * unit, (at.y + x * sin + y * cos) * unit]
                    };
                    let (points, radius) = match form {
                        Form::Box(w, h) => {
                            (vec![place(-w, -h), place(*w, -h), place(*w, *h), place(-w, *h)], 0.0)
                        }
                        Form::Circle(radius) => (vec![place(0.0, 0.0)], *radius),
                        Form::Capsule([x1, y1, x2, y2, radius]) => {
                            (vec![place(*x1, *y1), place(*x2, *y2)], *radius)
                        }
                        Form::Polygon(numbers) => {
                            (numbers.as_chunks::<2>().0.iter().map(|p| place(p[0], p[1])).collect(), 0.0)
                        }
                        Form::Segment(_) => continue,
                    };
                    standing.push((slot, Obstacle::Round(points, radius * unit)));
                }
                From::Tiles(tiles, ..) => {
                    let mut rows: Vec<Vec<bool>> = tiles
                        .rows
                        .lines()
                        .map(|line| line.bytes().map(|tile| tiles.solid.as_bytes().contains(&tile)).collect())
                        .collect();
                    rows.reverse();
                    let size = [tiles.tile.0 as f32 * tiles.scale.0, tiles.tile.1 as f32 * tiles.scale.1];
                    standing.push((slot, Obstacle::Tiles([tiles.at.0, tiles.at.1], size, rows)));
                }
            }
        }
        standing
    }
}
