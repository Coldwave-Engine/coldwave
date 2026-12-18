//! A mesh cut into square tiles that share their triangles: a ground. Every tile of a level
//! has as many corners as every other, so one list of triangles names the corners of any of
//! them, and a tile is drawn by reading its own run of the level's corners. A level is one
//! buffer of corners and one of triangles on the device, whatever the ground's size.

/// One level of a tiled mesh as it is put on the device: the corners of every tile, tile
/// after tile, `corners` of them a tile, 8 bytes each ([`TileLevel::push`]); and the
/// triangles of one tile, which every tile shares, three corners each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TileLevel {
    /// Corners a tile.
    pub corners: u32,
    /// The corners of every tile, tile after tile.
    pub packed: Vec<u8>,
    /// Three corners of a tile a triangle.
    pub indices: Vec<u16>,
}

impl TileLevel {
    /// Adds a corner to the last tile: its height, and its normal (one long, never
    /// pointing down) kept in two 16-bit numbers, its x and z over the sum of its three
    /// numbers' sizes (`unfolded` in `mesh.wgsl` makes it whole again).
    pub fn push(&mut self, height: f32, normal: [f32; 3]) {
        self.packed.extend_from_slice(&height.to_le_bytes());
        let sum = normal.iter().map(|n| n.abs()).sum::<f32>().max(f32::MIN_POSITIVE);
        for n in [normal[0], normal[2]] {
            let kept = ((n / sum).clamp(-1.0, 1.0) * 32767.0).round() as i16;
            self.packed.extend_from_slice(&kept.to_le_bytes());
        }
    }

    /// How many tiles it holds.
    pub fn tiles(&self) -> u32 {
        let tile = self.corners as usize * GROUND_CORNER_BYTES as usize;
        self.packed.len().checked_div(tile).unwrap_or(0) as u32
    }
}

/// Bytes one corner of a tile takes: its height (32 bits) and its normal (two 16-bit numbers).
pub(crate) const GROUND_CORNER_BYTES: u64 = 8;

/// Which tile of a tiled mesh a draw is, and which passes draw it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    /// Its level (0 the finest).
    pub level: u32,
    /// Its place among the level's tiles.
    pub at: u32,
    /// Whether the picture's pass draws it: it is in the view.
    pub seen: bool,
    /// Whether the sun's shadow pass draws it: it is in the sun's view.
    pub casts: bool,
    /// Its first corner's column and row on the whole ground, the columns between two of
    /// its corners (1 at the finest level), and the ground's last column (and row): what a
    /// corner's place is worked out from, with the paint's `grid`.
    pub place: [f32; 4],
}

/// Checks a tiled mesh's levels before they are put on a device: at least one, each with
/// whole tiles of whole corners, triangles whole, every corner they name one a tile has.
pub(crate) fn check_tiles(levels: &[TileLevel]) -> Result<(), crate::GfxError> {
    let refused = |reason: String| Err(crate::GfxError::Graph { reason });
    if levels.is_empty() {
        return refused("a tiled mesh has no level".to_owned());
    }
    for (at, level) in levels.iter().enumerate() {
        let tile = level.corners as usize * GROUND_CORNER_BYTES as usize;
        if tile == 0 || level.packed.is_empty() || !level.packed.len().is_multiple_of(tile) {
            let bytes = level.packed.len();
            return refused(format!("level {at} of a tiled mesh has {bytes} bytes of corners, which is not whole tiles of {} corners", level.corners));
        }
        if level.indices.is_empty() || !level.indices.len().is_multiple_of(3) {
            let named = level.indices.len();
            return refused(format!(
                "level {at} of a tiled mesh names {named} corners, which is not a whole number of triangles"
            ));
        }
        if let Some(index) = level.indices.iter().find(|index| u32::from(**index) >= level.corners) {
            return refused(format!(
                "level {at} of a tiled mesh names corner {index}, and a tile has {}",
                level.corners
            ));
        }
    }
    Ok(())
}
