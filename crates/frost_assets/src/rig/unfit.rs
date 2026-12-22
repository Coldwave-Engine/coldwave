//! A program that cooks nothing fits no clip to a body (`fit.rs` is the cook's): there is
//! no `Fit` to hand `Rig::carry`, which then only borrows a clip joint by joint, and none
//! of the fitting is built into it.

use super::{Local, Rig};

type Q = [f32; 4];

/// What `fit.rs` works out from two rigs' roles. Never made here.
pub(super) enum Fit {}

impl Fit {
    pub(super) fn facing(&self) -> Option<Q> {
        match *self {}
    }

    pub(super) fn stood(&self, _: usize) -> Option<Q> {
        match *self {}
    }

    pub(super) fn pace(&self) -> f32 {
        match *self {}
    }

    pub(super) fn rolls(&self, _: usize) -> bool {
        match *self {}
    }

    pub(super) fn places(&self, _: usize) -> bool {
        match *self {}
    }

    pub(super) fn moment(
        &self,
        _: &Rig,
        _: (&[usize], &[Option<usize>]),
        _: &mut [Q],
        _: (&[Local], &[[f32; 16]]),
    ) -> Vec<Local> {
        match *self {}
    }
}
