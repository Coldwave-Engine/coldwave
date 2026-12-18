//! One conservative frustum test and wire layout for both compute backends and the
//! CPU fallback. A run owns its original range: compaction never reorders survivors.

use crate::split;

pub(crate) const SHADER: &str = crate::shipped::shipped!(include_str!("cull.wgsl"));
pub(crate) const ARGUMENTS: &str = crate::shipped::shipped!(include_str!("cull_arguments.wgsl"));

pub(crate) fn planes(clip: &[f32; 16]) -> [[f32; 4]; 6] {
    let row = |r: usize| std::array::from_fn::<_, 4, _>(|c| f64::from(clip[c * 4 + r]));
    let (x, y, z, w) = (row(0), row(1), row(2), row(3));
    let planes = [
        std::array::from_fn(|c| w[c] + x[c]),
        std::array::from_fn(|c| w[c] - x[c]),
        std::array::from_fn(|c| w[c] + y[c]),
        std::array::from_fn(|c| w[c] - y[c]),
        std::array::from_fn(|c| w[c] - z[c]),
        z,
    ];
    planes.map(|p| {
        let length = p[..3].iter().map(|x| x * x).sum::<f64>().sqrt();
        if length == 0.0 || !length.is_finite() || p.iter().any(|v| !v.is_finite()) {
            [0.0; 4]
        } else {
            p.map(|v| (v / length) as f32)
        }
    })
}

pub(crate) fn visible(ball: [f32; 4], planes: &[[f32; 4]; 6]) -> bool {
    if ball[3] < 0.0 || ball.iter().any(|v| !v.is_finite()) {
        return true;
    }
    planes.iter().all(|p| {
        let distance = p[0] * ball[0] + p[1] * ball[1] + p[2] * ball[2] + p[3];
        // Fail open around float rounding, including backend multiply-add contraction.
        let error = 1e-5 * (ball[0].abs() + ball[1].abs() + ball[2].abs() + p[3].abs() + ball[3] + 1.0);
        distance.is_nan() || distance >= -ball[3] - error
    })
}

#[derive(Debug, Default)]
pub(crate) struct Plan {
    pub(crate) bytes: Vec<u8>,
    pub(crate) runs: u32,
    pub(crate) count: u32,
}
impl Plan {
    pub(crate) fn keep(
        &mut self,
        planes: &[[f32; 4]; 6],
        runs: &[(usize, usize)],
        slots: &[usize],
        bounds: &[[f32; 4]],
    ) {
        /// Fewer draws than this a part are not worth a thread.
        const LEAST: usize = 32_768;
        const ITEM: usize = 20;
        self.runs = runs.len() as u32;
        self.count = slots.len() as u32;
        let head = 26 + runs.len() * 2;
        self.bytes.resize(head * 4 + slots.len().min(bounds.len()) * ITEM, 0);
        let (before, items) = self.bytes.split_at_mut(head * 4);
        let words = planes.iter().flatten().map(|v| v.to_bits()).chain([self.runs, head as u32]);
        let words = words.chain(runs.iter().flat_map(|&(first, count)| [first as u32, count as u32]));
        for (bytes, word) in before.as_chunks_mut::<4>().0.iter_mut().zip(words) {
            *bytes = word.to_le_bytes();
        }
        let size = split::size(slots.len(), split::parts(slots.len(), LEAST));
        let work = slots.chunks(size).zip(bounds.chunks(size)).zip(items.chunks_mut(size * ITEM));
        split::each(work, |((slots, bounds), items)| {
            for ((&slot, ball), item) in slots.iter().zip(bounds).zip(items.as_chunks_mut::<ITEM>().0) {
                let ball = if ball.iter().all(|v| v.is_finite()) { *ball } else { [0., 0., 0., -1.] };
                let [x, y, z, radius] = ball.map(f32::to_bits);
                for (bytes, word) in
                    item.as_chunks_mut::<4>().0.iter_mut().zip([slot as u32, x, y, z, radius])
                {
                    *bytes = word.to_le_bytes();
                }
            }
        });
    }
}

#[cfg(all(test, feature = "wgpu"))]
mod tests {
    use super::*;
    #[test]
    fn compute_modules_validate_without_a_device() {
        for shader in [SHADER, ARGUMENTS] {
            let module = naga::front::wgsl::parse_str(shader).unwrap();
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap();
        }
        assert_eq!(crate::batch::MESH_INSTANCE_BYTES, 32 * 4);
    }
    #[test]
    fn bounds_fail_open_and_planes_use_reversed_zero_to_one_depth() {
        let p = planes(&[1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.]);
        assert!(visible([0., 0., 0.5, 0.1], &p));
        for ball in [[2., 0., 0.5, 0.1], [0., 2., 0.5, 0.1], [0., 0., -0.5, 0.1], [0., 0., 1.5, 0.1]] {
            assert!(!visible(ball, &p));
        }
        assert!(visible([1.1, 0., 0.5, 0.1], &p));
        assert!(visible([100., 0., 0., -1.], &p));
        assert!(visible([f32::NAN, 0., 0., 1.], &p));
        assert!(visible([100., 0., 0., 1.], &planes(&[f32::NAN; 16])));
    }
}
