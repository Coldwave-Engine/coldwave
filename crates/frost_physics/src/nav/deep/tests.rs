use super::*;

fn slab(at: [f32; 3], size: [f32; 3]) -> Solid {
    Solid { form: Form::Box(size.map(|across| across / 2.0)), at, turn: [0.0, 0.0, 0.0, 1.0] }
}

/// A turn by `degrees` about z.
fn about_z(degrees: f64) -> [f32; 4] {
    let half = degrees.to_radians() / 2.0;
    [0.0, 0.0, frost_core::math::sin(half) as f32, frost_core::math::cos(half) as f32]
}

fn baked(solids: &[Solid]) -> Deep {
    let mut deep = Deep::new(NavSettings3d::default());
    deep.take(solids.iter().copied().enumerate().collect(), (&[], 1.0, &[]));
    deep
}

fn path(deep: &mut Deep, from: [f32; 3], to: [f32; 3]) -> NavPath {
    deep.path(&NavAsk { id: 1, from, to }).0
}

#[test]
fn every_shape_faces_outward_and_a_round_one_holds_its_circle() {
    let turn = [0.182_574_19, 0.365_148_37, 0.547_722_6, 0.730_296_74];
    for form in
        [Form::Box([1.0, 2.0, 3.0]), Form::Sphere(2.0), Form::Capsule(1.0, 2.0), Form::Cylinder(1.5, 2.0)]
    {
        let solid = Solid { form, at: [5.0, -3.0, 2.0], turn };
        let mut corners = Vec::new();
        solid.triangles((&[], 1.0, &[]), None, &mut corners);
        assert!(corners.len() >= 12 * 9, "{form:?}");
        for &[ax, ay, az, bx, by, bz, cx, cy, cz] in corners.as_chunks::<9>().0 {
            let (e, f) = ([bx - ax, by - ay, bz - az], [cx - ax, cy - ay, cz - az]);
            let n = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
            let out = [(ax + bx + cx) / 3.0 - 5.0, (ay + by + cy) / 3.0 + 3.0, (az + bz + cz) / 3.0 - 2.0];
            let facing = n[0] * out[0] + n[1] * out[1] + n[2] * out[2];
            assert!(facing > 0.0, "{form:?}: a triangle faces inward ({facing})");
        }
    }
    // A cylinder's sides touch its circle from outside: no corner is nearer the axis.
    let mut corners = Vec::new();
    let upright = Solid { form: Form::Cylinder(2.0, 1.0), at: [0.0; 3], turn: [0.0, 0.0, 0.0, 1.0] };
    upright.triangles((&[], 1.0, &[]), None, &mut corners);
    let far = corners.as_chunks::<3>().0.iter().map(|p| (p[0] * p[0] + p[2] * p[2]).sqrt());
    assert!(far.filter(|far| *far > 0.0).all(|far| (2.0..2.05).contains(&far)));
}

#[test]
fn a_path_over_open_ground_is_straight_and_one_round_a_wall_goes_round() {
    let floor = slab([0.0, -0.5, 0.0], [30.0, 1.0, 30.0]);
    let mut deep = baked(&[floor]);
    let found = path(&mut deep, [-10.0, 0.9, -10.0], [10.0, 0.9, 9.0]);
    assert!(!found.partial, "{found:?}");
    assert_eq!(found.points.len(), 2, "{found:?}");
    assert_eq!((found.points[0][0], found.points[0][2]), (-10.0, -10.0));
    assert_eq!((found.points[1][0], found.points[1][2]), (10.0, 9.0));
    assert!(found.points[0][1].abs() < 0.2, "the path is on the ground: {found:?}");
    // A wall across the middle with a gap at one end.
    let wall = slab([0.0, 1.0, -3.0], [1.0, 2.0, 24.0]);
    let mut deep = baked(&[floor, wall]);
    let found = path(&mut deep, [-10.0, 0.9, -10.0], [10.0, 0.9, -10.0]);
    assert!(!found.partial && found.points.len() > 2, "{found:?}");
    assert!(found.points.iter().any(|point| point[2] > 9.0), "through the gap: {found:?}");
    for pair in found.points.windows(2) {
        // Where the line between two corners crosses the wall's two faces.
        for face in [-0.5f32, 0.5] {
            if (pair[0][0] < face) != (pair[1][0] < face) {
                let along = (face - pair[0][0]) / (pair[1][0] - pair[0][0]);
                let z = pair[0][2] + (pair[1][2] - pair[0][2]) * along;
                assert!(z > 9.0, "through the wall at z {z}: {found:?}");
            }
        }
    }
    // Shut the gap: the path stops short, on the near side.
    let shut = slab([0.0, 1.0, 12.0], [1.0, 2.0, 6.0]);
    let mut deep = baked(&[floor, wall, shut]);
    let found = path(&mut deep, [-10.0, 0.9, -10.0], [10.0, 0.9, -10.0]);
    assert!(found.partial && !found.points.is_empty(), "{found:?}");
    assert!(found.points.iter().all(|point| point[0] < 0.0), "{found:?}");
    // From a place that is not on the mesh there is no way at all.
    let found = path(&mut deep, [-10.0, 30.0, -10.0], [10.0, 0.9, -10.0]);
    assert!(found.partial && found.points.is_empty(), "{found:?}");
    // To one that is not, the path ends as near it as the mesh comes.
    let mut deep = baked(&[floor]);
    let found = path(&mut deep, [-10.0, 0.9, -10.0], [100.0, 50.0, 0.0]);
    assert!(found.partial && found.points.last().is_some_and(|last| last[0] > 14.0), "{found:?}");
}

/// Two floors 3 apart joined by a ramp at `degrees`, or by stairs of `rise` when that is
/// given: whether a path gets from the lower to the upper.
fn climbs(degrees: f64, rise: Option<f32>) -> bool {
    let mut solids = vec![slab([-10.0, -0.5, 0.0], [20.0, 1.0, 10.0])];
    let run = match rise {
        None => {
            let long = 3.0 / frost_core::math::sin(degrees.to_radians());
            let run = (long * frost_core::math::cos(degrees.to_radians())) as f32;
            solids.push(Solid {
                form: Form::Box([long as f32 / 2.0, 0.1, 2.0]),
                at: [run / 2.0, 1.5 - 0.1, 0.0],
                turn: about_z(degrees),
            });
            run
        }
        Some(rise) => {
            let steps = (3.0 / rise).round() as usize;
            for step in 0..steps {
                let high = rise * (step + 1) as f32;
                solids.push(slab([0.25 + 0.5 * step as f32, high / 2.0, 0.0], [0.5, high, 4.0]));
            }
            0.5 * steps as f32
        }
    };
    solids.push(slab([run + 10.0, 2.5, 0.0], [20.0, 1.0, 10.0]));
    let mut deep = baked(&solids);
    let found = path(&mut deep, [-5.0, 0.9, 0.0], [run + 5.0, 3.9, 0.0]);
    assert!(!found.points.is_empty(), "{found:?}");
    !found.partial
}

#[test]
fn a_slope_or_a_step_is_walked_up_to_the_limit_and_not_past_it() {
    // The steepest ground walked is 40 degrees.
    assert!(climbs(30.0, None));
    assert!(climbs(38.0, None));
    assert!(!climbs(42.0, None));
    assert!(!climbs(60.0, None));
    // The highest step climbed is 0.45, which is four cells of height: 0.4.
    assert!(climbs(0.0, Some(0.25)));
    assert!(climbs(0.0, Some(0.375)));
    assert!(!climbs(0.0, Some(0.6)));
    assert!(!climbs(0.0, Some(1.0)));
}

#[test]
fn a_mesh_is_the_same_however_it_came_to_be_and_only_what_changed_is_baked_again() {
    let floor = slab([0.0, -0.5, 0.0], [40.0, 1.0, 40.0]);
    let pillars: Vec<Solid> = (0..12)
        .map(|at| Solid {
            form: Form::Cylinder(0.8, 1.5),
            at: [-15.0 + 2.7 * at as f32, 1.5, -14.0 + 2.3 * at as f32],
            turn: [0.0, 0.0, 0.0, 1.0],
        })
        .collect();
    let all: Vec<Solid> = std::iter::once(floor).chain(pillars.iter().copied()).collect();
    let whole = baked(&all);
    // One thing at a time, asking as it goes, and a pillar taken away and put back.
    let mut grown = Deep::new(NavSettings3d::default());
    for count in 1..=all.len() {
        grown.take(all[..count].iter().copied().enumerate().collect(), (&[], 1.0, &[]));
        path(&mut grown, [-18.0, 0.9, -18.0], [18.0, 0.9, 18.0]);
    }
    let before = grown.baked();
    let without: Vec<(usize, Solid)> =
        all.iter().copied().enumerate().filter(|(slot, _)| *slot != 5).collect();
    grown.take(without, (&[], 1.0, &[]));
    assert_ne!(grown.baked().sum, before.sum);
    let again = grown.baked().bakes - before.bakes;
    assert!((1..=4).contains(&again), "one pillar's tiles are baked again, not {again} of {}", before.tiles);
    grown.take(all.iter().copied().enumerate().collect(), (&[], 1.0, &[]));
    assert_eq!(grown.baked().sum, whole.baked().sum);
    assert_eq!((grown.baked().tiles, grown.baked().polygons), (whole.baked().tiles, whole.baked().polygons));
    // And the same paths, to the bit, with the same count of polygons looked at.
    let (mut whole, mut grown) = (whole, grown);
    for at in 0..20 {
        let ask = NavAsk { id: at, from: [-18.0 + at as f32, 0.9, -18.0], to: [18.0, 0.9, 18.0 - at as f32] };
        let (a, b) = (whole.path(&ask), grown.path(&ask));
        assert_eq!(a, b);
        assert!(!a.0.partial && a.1 > 1, "{a:?}");
    }
    // Nothing changed: nothing is baked.
    let bakes = grown.baked().bakes;
    grown.take(all.iter().copied().enumerate().collect(), (&[], 1.0, &[]));
    assert_eq!(grown.baked().bakes, bakes);
}

#[test]
fn a_search_looks_at_its_budget_at_most_and_then_answers_the_part_it_found() {
    let floor = slab([0.0, -0.5, 0.0], [80.0, 1.0, 80.0]);
    let pillars = (0..100).map(|at| Solid {
        form: Form::Box([0.5, 1.0, 0.5]),
        at: [-36.0 + 8.0 * (at % 10) as f32, 1.0, -36.0 + 8.0 * (at / 10) as f32],
        turn: [0.0, 0.0, 0.0, 1.0],
    });
    let solids: Vec<(usize, Solid)> = std::iter::once(floor).chain(pillars).enumerate().collect();
    let mut deep = Deep::new(NavSettings3d { budget: 6, ..NavSettings3d::default() });
    deep.take(solids.clone(), (&[], 1.0, &[]));
    let ask = NavAsk { id: 1, from: [-39.0, 0.9, -39.0], to: [39.0, 0.9, 39.0] };
    let (found, looked) = deep.path(&ask);
    assert!(found.partial && looked == 6 && found.points.len() >= 2, "{looked}: {found:?}");
    let mut deep = Deep::new(NavSettings3d::default());
    deep.take(solids, (&[], 1.0, &[]));
    let (found, looked) = deep.path(&ask);
    assert!(!found.partial && looked > 6, "{looked}: {found:?}");
}

#[test]
fn a_ground_of_heights_is_walked_where_it_is_not_too_steep() {
    // 17 by 17 heights over 32 by 32: level, but for a cliff across the middle too high to
    // climb, with a gentle way up at one end.
    let side = 17usize;
    let heights: Vec<f32> = (0..side * side)
        .map(|at| match (at % side, at / side) {
            (0..=7, _) => 0.0,
            (i @ 8..=11, 0..=2) => (i - 7) as f32,
            _ => 4.0,
        })
        .collect();
    let grounds = [("hills".to_owned(), side as u32, [2.0, 2.0], heights)];
    let ground = Solid { form: Form::Ground(0), at: [0.0, 0.0, 0.0], turn: [0.0, 0.0, 0.0, 1.0] };
    let mut deep = Deep::new(NavSettings3d::default());
    deep.take(vec![(0, ground)], (&grounds, 1.0, &[]));
    assert!(deep.baked().tiles >= 16, "{:?}", deep.baked());
    let found = path(&mut deep, [-12.0, 0.9, 10.0], [12.0, 4.9, 10.0]);
    assert!(!found.partial, "{found:?}");
    assert!(found.points.iter().any(|point| point[2] < -10.0), "by the gentle way: {found:?}");
    assert!(found.points.last().is_some_and(|last| (last[1] - 4.0).abs() < 0.3), "{found:?}");
}
