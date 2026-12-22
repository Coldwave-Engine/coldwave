//! What a frame asks of every draw, asked once: the list is long in a big scene and each
//! draw a hundred and fifty bytes, so each pass over it that answers one question costs as
//! much as this one, which answers them all in ranges (`split.rs`).
use super::draws::{key, prepass_opaque, Key};
use crate::{split, MeshDraw};

/// Fewer draws than this a part are not worth a thread.
pub(super) const LEAST: usize = 16_384;

#[derive(Debug, Default)]
pub(super) struct Survey {
    /// Each draw's run membership, for the faces rule it was asked with.
    pub(super) keys: Vec<Key>,
    /// Whether each may seed the depth prepass, by its own look.
    pub(super) opaque: Vec<bool>,
    pub(super) any: Any,
}

/// Whether any draw is posed, seen through a door, blended, outlined, a painted ground's or its grass's,
/// or a tile the camera's pass leaves out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Any {
    pub(super) skin: bool,
    pub(super) door: bool,
    pub(super) over: bool,
    pub(super) outline: bool,
    pub(super) painted: bool,
    pub(super) grass: bool,
    pub(super) hidden: bool,
}

impl Any {
    fn add(&mut self, draw: &MeshDraw) {
        self.skin |= draw.skin != 0;
        self.door |= draw.dither != 0.0;
        self.over |= draw.over();
        self.outline |= draw.outlined();
        self.painted |= draw.material == crate::stage::PAINTED;
        self.grass |= draw.material == crate::stage::GRASS;
        self.hidden |= draw.tile.is_some_and(|tile| !tile.seen);
    }

    fn with(self, other: Self) -> Self {
        Self {
            skin: self.skin | other.skin,
            door: self.door | other.door,
            over: self.over | other.over,
            outline: self.outline | other.outline,
            painted: self.painted | other.painted,
            grass: self.grass | other.grass,
            hidden: self.hidden | other.hidden,
        }
    }
}

impl Survey {
    pub(super) fn keep(&mut self, draws: &[MeshDraw], cull: bool) {
        let count = draws.len();
        let Some(first) = draws.first() else {
            self.keys.clear();
            self.opaque.clear();
            self.any = Any::default();
            return;
        };
        self.keys.resize(count, key(first, cull));
        self.opaque.resize(count, false);
        let size = split::size(count, split::parts(count, LEAST));
        let mut found = vec![Any::default(); count.div_ceil(size)];
        let work = draws.chunks(size).zip(self.keys.chunks_mut(size)).zip(self.opaque.chunks_mut(size));
        split::each(work.zip(&mut found), |(((draws, keys), opaque), found)| {
            for ((draw, to), opaque) in draws.iter().zip(keys).zip(opaque) {
                (*to, *opaque) = (key(draw, cull), prepass_opaque(draw));
                found.add(draw);
            }
        });
        self.any = found.into_iter().fold(Any::default(), Any::with);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_survey_is_what_each_question_asked_alone_says() {
        let plain = MeshDraw {
            mesh: 0,
            rows: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]],
            color: crate::Color::rgb(0xffffff),
            material: 0,
            own: [0.0; 4],
            look: MeshDraw::MODEL_S,
            emission: [0.0; 4],
            tile: None,
            skin: 0,
            dither: 0.0,
            outline: MeshDraw::NO_OUTLINE,
            uv: [0.0; 2],
            solid: false,
        };
        // Enough for several parts, with each odd one in the last.
        let mut draws = vec![plain; LEAST * 4 + 7];
        let mut survey = Survey::default();
        survey.keep(&draws, true);
        assert_eq!(survey.any, Any::default());
        let end = draws.len();
        draws[end - 1].skin = 3;
        draws[end - 2].dither = 0.5;
        draws[end - 3].look[2] = MeshDraw::BLEND;
        draws[end - 4].rows[0][0] = -1.0;
        draws[end - 5].outline = [2.0, 0.0, 0.0, 0.0];
        survey.keep(&draws, true);
        assert_eq!(
            survey.any,
            Any {
                skin: true,
                door: true,
                over: true,
                outline: true,
                painted: false,
                grass: false,
                hidden: false
            }
        );
        assert!(draws.iter().zip(&survey.keys).all(|(draw, kept)| key(draw, true) == *kept));
        assert!(draws.iter().zip(&survey.opaque).all(|(draw, kept)| prepass_opaque(draw) == *kept));
        survey.keep(&[], true);
        assert!(survey.keys.is_empty() && survey.any == Any::default());
    }
}
