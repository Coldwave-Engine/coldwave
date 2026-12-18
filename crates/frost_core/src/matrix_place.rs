//! Decomposing a sampled joint for the same placement rules ordinary parents use.
use crate::{quat, Mat4, Place};
impl Mat4 {
    /// Translation, turn and scale of an affine matrix. As with Parent, shear is not
    /// representable: an unevenly scaled, turned child keeps its own shape.
    pub fn place(&self) -> Place {
        let m = self.0.map(f64::from);
        let mut scale = [0, 1, 2].map(|c| f64::sqrt((0..3).map(|r| m[c * 4 + r] * m[c * 4 + r]).sum()));
        let det = m[0] * (m[5] * m[10] - m[6] * m[9]) - m[4] * (m[1] * m[10] - m[2] * m[9])
            + m[8] * (m[1] * m[6] - m[2] * m[5]);
        if det < 0.0 {
            scale[0] = -scale[0];
        }
        let a =
            |r: usize, c: usize| if scale[c] != 0.0 { m[c * 4 + r] / scale[c] } else { f64::from(r == c) };
        let trace = a(0, 0) + a(1, 1) + a(2, 2);
        let turn = if trace > 0.0 {
            let s = 2.0 * f64::sqrt(trace + 1.0);
            [(a(2, 1) - a(1, 2)) / s, (a(0, 2) - a(2, 0)) / s, (a(1, 0) - a(0, 1)) / s, s / 4.0]
        } else {
            let i = if a(0, 0) > a(1, 1) && a(0, 0) > a(2, 2) {
                0
            } else if a(1, 1) > a(2, 2) {
                1
            } else {
                2
            };
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            let s = 2.0 * f64::sqrt((1.0 + a(i, i) - a(j, j) - a(k, k)).max(0.0));
            let mut q = [0.0; 4];
            q[i] = s / 4.0;
            q[j] = (a(j, i) + a(i, j)) / s;
            q[k] = (a(k, i) + a(i, k)) / s;
            q[3] = (a(k, j) - a(j, k)) / s;
            q
        };
        Place { at: [m[12], m[13], m[14]], turn: quat::unit(turn), scale }
    }
}
