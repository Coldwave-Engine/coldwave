//! The tangents a mesh's uvs give its corners, and the few sums on vectors they take: the
//! cook makes them where a file has none, and a cooked model says of each only what differs
//! from them (`streams.rs`), so the player makes them too.

/// `a × b` for three-vectors.
pub(crate) fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(crate) fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `v` made a unit vector, or `fallback` when it has no length.
pub(crate) fn unit(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let length = dot(v, v).sqrt();
    if length > 0.0 && length.is_finite() {
        [v[0] / length, v[1] / length, v[2] / length]
    } else {
        fallback
    }
}

/// Tangents for `triangles` of these corners (Lengyel): each triangle's direction of
/// growing u and of growing v, summed at its corners, the first made square to the
/// normal; the sign says whether the second agrees with normal × tangent.
pub(crate) fn tangents(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
    triangles: &[u32],
) -> Vec<[f32; 4]> {
    let mut along_u = vec![[0f32; 3]; positions.len()];
    let mut along_v = vec![[0f32; 3]; positions.len()];
    for triangle in triangles.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|at| at as usize);
        let (e1, e2) = (sub(positions[b], positions[a]), sub(positions[c], positions[a]));
        let (du1, dv1) = (uvs[b][0] - uvs[a][0], uvs[b][1] - uvs[a][1]);
        let (du2, dv2) = (uvs[c][0] - uvs[a][0], uvs[c][1] - uvs[a][1]);
        let area = du1 * dv2 - du2 * dv1;
        if area == 0.0 || !area.is_finite() {
            continue;
        }
        let r = 1.0 / area;
        let u: [f32; 3] = std::array::from_fn(|axis| (e1[axis] * dv2 - e2[axis] * dv1) * r);
        let v: [f32; 3] = std::array::from_fn(|axis| (e2[axis] * du1 - e1[axis] * du2) * r);
        for corner in [a, b, c] {
            for axis in 0..3 {
                along_u[corner][axis] += u[axis];
                along_v[corner][axis] += v[axis];
            }
        }
    }
    (0..positions.len())
        .map(|at| {
            let n = normals[at];
            let t = unit(sub(along_u[at], n.map(|x| x * dot(n, along_u[at]))), [1.0, 0.0, 0.0]);
            let sign = if dot(cross(n, t), along_v[at]) < 0.0 { -1.0 } else { 1.0 };
            [t[0], t[1], t[2], sign]
        })
        .collect()
}
