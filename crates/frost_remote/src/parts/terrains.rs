//! What `frost check` says of a scene's maps drawn with a terrain set: each arrangement
//! a map has that no key has (`W1206`), a legend character that is also a terrain
//! (`W1207`), and a corner set on cells of an odd size (`W1208`).

use std::path::{Path, PathBuf};

use frost_core::World;
use frost_render::Match;

impl super::Painter {
    /// The terrain a map draws at its cell `(column, row)` (from 0 at the left and at the
    /// first line of its `rows`): the character there when the set of the map's picture has
    /// it as a terrain and its legend does not. What `frame.at` says of a tile, so a brush
    /// knows which terrain it is over.
    pub(crate) fn terrain_at(
        &self,
        world: &World,
        entity: frost_core::Entity,
        (column, row): (u32, u32),
    ) -> Option<char> {
        let map = world.component("Tilemap")?;
        let words = |field| match world.get(entity, map, field) {
            Ok(frost_core::Value::Str(text)) => Some(text),
            _ => None,
        };
        let (image, legend, rows) = (words("image")?, words("legend")?, words("rows")?);
        let found = rows.lines().nth(row as usize)?.chars().nth(column as usize)?;
        let set = self.renderer.terrain(&image)?;
        (set.terrains().any(|terrain| terrain == found) && !legend.contains(found)).then_some(found)
    }

    /// The warnings about the maps of `world`, the scene in `file`: one line each,
    /// starting with the code.
    pub(crate) fn terrain_warnings(&self, world: &World, file: &Path) -> Vec<(PathBuf, String)> {
        let Some(map) = world.component("Tilemap") else { return Vec::new() };
        let words = |field| world.column_str(map, field).unwrap_or_default();
        let wholes = |field| world.column_i32(map, field).unwrap_or_default();
        let (images, legends, rows) = (words("image"), words("legend"), words("rows"));
        let (tiles, talls) = (wholes("tile"), wholes("tile_h"));
        let shown = frost_platform::slashed(file);
        let mut found = Vec::new();
        for (at, entity) in world.entities(map).enumerate() {
            let Some(set) = self.renderer.terrain(&images[at]) else { continue };
            let who = world.name_of(entity).map_or_else(|| "a map".to_owned(), |name| format!("`{name}`"));
            let of = format!("the terrain set of {}", images[at]);
            let both: String =
                legends[at].chars().filter(|&char| set.terrains().any(|terrain| terrain == char)).collect();
            if !both.is_empty() {
                found.push(format!(
                    "W1207 {shown}: {who} has `{both}` in its legend, and {of} has it as a terrain: the map draws the legend's tile there, as a map does with no set. Take it out of the legend to draw the terrain, or give the tile another character."
                ));
            }
            let tall = if talls.at(at) == 0 { tiles.at(at) } else { talls.at(at) };
            if set.matching() == Match::Corners && (tiles.at(at) % 2 != 0 || tall % 2 != 0) {
                found.push(format!(
                    "W1208 {shown}: {who} has cells {} by {tall} and {of} is a corner set, whose tiles at the map's edge are drawn half: a half of an odd size falls between two pixels, where screens may differ. Draw the tiles an even number of pixels wide and high.",
                    tiles.at(at)
                ));
            }
            for missing in set.missing(&rows[at], &legends[at]) {
                let place = match set.matching() {
                    Match::Corners => "the point at the top-left of column",
                    _ => "column",
                };
                found.push(format!(
                    "W1206 {shown}: {who} has terrain `{}` of {of} with no tile for {} (first at {place} {}, line {} of its rows from 0 at the top; {} in all): it draws the tile at column {}, row {} of the picture meanwhile. Draw a tile for it and add its key, `{}`, to the set's `keys`, or change the map.",
                    missing.terrain,
                    match set.matching() {
                        Match::Corners => format!("the corners {}", missing.key),
                        _ => format!("the neighbours {}", missing.key),
                    },
                    missing.column,
                    missing.line,
                    missing.count,
                    missing.drawn.0,
                    missing.drawn.1,
                    missing.key,
                ));
            }
        }
        found.into_iter().map(|message| (file.to_owned(), message)).collect()
    }
}
