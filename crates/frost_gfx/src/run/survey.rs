//! What a frame asks of every draw, asked once: the list is long in a big scene and each
//! draw a hundred and fifty bytes, so each pass over it that answers one question costs as
//! much as this one, which answers them all in ranges (`split.rs`).
use super::draws::{is_opaque, key, Key};
use crate::{split, MeshDraw};

/// Fewer draws than this a part are not worth a thread.
pub(super) const LEAST: usize = 16_384;

#[derive(Debug, Default)]
pub(super) struct Survey {
    /// Each draw's run membership, for the faces rule it was asked with.
    pub(super) keys: Vec<Key>,
    /// Whether nothing shows through each, by its own look ([`is_opaque`]).
    pub(super) opaque: Vec<bool>,
    pub(super) any: Any,
}

/// Whether any draw is posed, fades (through a door, by its opacity, or see-through and writing
/// depth: what a lit pipeline's door twin draws), is a scatter's far places, blended, outlined, a
/// painted ground's or its grass's, fur, or a tile the camera's pass leaves out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Any {
    pub(super) skin: bool,
    pub(super) door: bool,
    pub(super) impostors: bool,
    pub(super) over: bool,
    pub(super) outline: bool,
    pub(super) painted: bool,
    pub(super) grass: bool,
    pub(super) fur: bool,
    pub(super) hidden: bool,
}

impl Any {
    /// A `speck`'s dither is no door: how much it is lit, or that it is a ribbon's or a decal's.
    fn add(&mut self, draw: &MeshDraw, speck: bool) {
        self.skin |= draw.skin != 0;
        self.door |= !speck && !draw.impostors && (draw.dither != 0.0 || !(is_opaque(draw) || draw.over()));
        self.impostors |= draw.impostors;
        // Fur is blended by twins of its own.
        let fur = crate::stage::fur(draw.material);
        self.over |= !fur && draw.over();
        self.outline |= draw.outlined();
        self.painted |= draw.material == crate::stage::PAINTED;
        self.grass |= draw.material == crate::stage::GRASS;
        self.fur |= fur;
        self.hidden |= draw.tile.is_some_and(|tile| !tile.seen);
    }

    fn with(self, other: Self) -> Self {
        Self {
            skin: self.skin | other.skin,
            door: self.door | other.door,
            impostors: self.impostors | other.impostors,
            over: self.over | other.over,
            outline: self.outline | other.outline,
            painted: self.painted | other.painted,
            grass: self.grass | other.grass,
            fur: self.fur | other.fur,
            hidden: self.hidden | other.hidden,
        }
    }
}

impl Survey {
    /// Of `draws`, the last `specks` a 3D game's specks (`Batch::specks`).
    pub(super) fn keep(&mut self, draws: &[MeshDraw], specks: usize, cull: bool) {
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
        let solid = count.saturating_sub(specks);
        let work =
            draws.chunks(size).enumerate().zip(self.keys.chunks_mut(size)).zip(self.opaque.chunks_mut(size));
        split::each(work.zip(&mut found), |((((part, draws), keys), opaque), found)| {
            for (at, ((draw, to), opaque)) in draws.iter().zip(keys).zip(opaque).enumerate() {
                (*to, *opaque) = (key(draw, cull), is_opaque(draw));
                found.add(draw, part * size + at >= solid);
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
            impostors: false,
        };
        // Enough for several parts, with each odd one in the last.
        let mut draws = vec![plain; LEAST * 4 + 7];
        let mut survey = Survey::default();
        survey.keep(&draws, 0, true);
        assert_eq!(survey.any, Any::default());
        let end = draws.len();
        draws[end - 1].skin = 3;
        draws[end - 2].dither = 0.5;
        draws[end - 3].look[2] = MeshDraw::BLEND;
        draws[end - 4].rows[0][0] = -1.0;
        draws[end - 5].outline = [2.0, 0.0, 0.0, 0.0];
        draws[end - 6].impostors = true;
        survey.keep(&draws, 0, true);
        assert_eq!(
            survey.any,
            Any {
                skin: true,
                door: true,
                impostors: true,
                over: true,
                outline: true,
                painted: false,
                grass: false,
                fur: false,
                hidden: false
            }
        );
        survey.keep(&draws, 2, true);
        assert!(!survey.any.door && survey.any.skin, "the one at the door is a speck");
        assert!(draws.iter().zip(&survey.keys).all(|(draw, kept)| key(draw, true) == *kept));
        assert!(draws.iter().zip(&survey.opaque).all(|(draw, kept)| is_opaque(draw) == *kept));
        // A thing that fades by its opacity, or is see-through and writes depth, needs the door's
        // twin, which blends; one that writes none has its own.
        let mut door = |change: fn(&mut MeshDraw)| {
            let mut draw = plain;
            change(&mut draw);
            survey.keep(&[draw], 0, true);
            survey.any.door
        };
        assert!(door(|draw| draw.look[3] = 0.5));
        assert!(door(|draw| draw.look[2] = MeshDraw::BLEND + MeshDraw::WRITES_DEPTH));
        assert!(!door(|draw| draw.look[2..].copy_from_slice(&[MeshDraw::BLEND, 0.5])));
        // A scatter's far places have twins of their own, and no door's.
        assert!(!door(|draw| draw.impostors = true));
        survey.keep(&[], 0, true);
        assert!(survey.keys.is_empty() && survey.any == Any::default());
    }
}
