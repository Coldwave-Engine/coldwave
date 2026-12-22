use super::*;

#[test]
fn the_layers_said_are_one_bit_each_and_none_is_the_first() {
    assert_eq!(mask(""), 1);
    assert_eq!(mask("0 2"), 0b101);
    assert_eq!(mask("1,3"), 0b1010);
    assert_eq!(mask("15 16 x"), 1 << 15, "a layer past the sixteenth or not a number is none");
}

#[test]
fn a_budget_makes_grass_drawn_less_far_and_a_phone_s_is_less() {
    // Sixty a square metre to 40 metres is some 132,000 blades at most.
    assert_eq!(reach(60.0, 40.0, 300_000.0), 40.0);
    let short = reach(60.0, 40.0, 33_000.0);
    assert!((short - 20.0).abs() < 0.1, "a quarter of the blades, half as far: {short}");
    assert_eq!(reach(0.0, 40.0, 300_000.0), 0.0);
    // A patch has a blade at least: grass this thin is as many blades as that, and drawn
    // no farther than that many keep within the budget.
    let thin = reach(0.000_001, 10_000.0, 100.0);
    assert!((thin - reach(1.0 / (PATCH * PATCH), 10_000.0, 100.0)).abs() < 1e-3 && thin < 40.0, "{thin}");
    let (far, budget) = tier(true, 40.0, 300_000);
    assert!(far < 40.0 && budget < 300_000.0);
    assert_eq!(tier(false, 40.0, 300_000), (40.0, 300_000.0));
}

#[test]
fn a_patch_s_blades_are_the_same_every_time_spread_out_in_any_first_count() {
    let grown = blades(60.0);
    assert_eq!(grown.len(), 960);
    assert_eq!(grown, blades(60.0));
    assert!(grown.iter().all(|([x, z], _, _)| (0.0..PATCH).contains(x) && (0.0..PATCH).contains(z)));
    // The first half, which a far patch draws, has blades in each quarter of the patch.
    let mut quarters = [0; 4];
    for ([x, z], _, _) in &grown[..grown.len() / 2] {
        quarters[usize::from(*x >= PATCH / 2.0) + 2 * usize::from(*z >= PATCH / 2.0)] += 1;
    }
    assert!(quarters.iter().all(|count| (100..140).contains(count)), "{quarters:?}");
}

#[test]
fn a_blade_is_five_corners_and_a_phone_s_three_standing_over_the_ground_s_heights() {
    let grown = blades(10.0);
    let desktop = patch(&grown, grown.len(), false, [-1.0, 30.0]);
    let phone = patch(&grown, grown.len(), true, [-1.0, 30.0]);
    assert_eq!((desktop.positions.len(), desktop.indices.len()), (grown.len() * 5, grown.len() * 9));
    assert_eq!((phone.positions.len(), phone.indices.len()), (grown.len() * 3, grown.len() * 3));
    let ys: Vec<f32> = desktop.positions.iter().map(|p| p[1]).collect();
    assert!(ys.contains(&-1.0) && ys.contains(&30.0));
    // Ranks rise along the patch, from above 0 to below 1.
    let ranks: Vec<f32> = desktop.uv2s.iter().step_by(5).map(|uv| uv[0]).collect();
    assert!(ranks.windows(2).all(|pair| pair[0] < pair[1]) && ranks[0] > 0.0 && ranks[ranks.len() - 1] < 1.0);
}

#[test]
fn a_patch_s_number_is_its_own_beside_a_scatter_s_and_casts_no_shadow() {
    assert!(!crate::scatter::casts(number(7)));
    for at in 0..64 {
        assert_ne!(number(at), crate::scatter::number(at, true));
        assert_ne!(number(at), crate::scatter::number(at, false));
    }
}

#[test]
fn the_eye_is_found_in_a_moved_turned_and_scaled_frame() {
    // A quarter turn about up, twice as large, moved to (10, 0, 5).
    let rows = [[0.0, 0.0, 2.0, 10.0], [0.0, 2.0, 0.0, 0.0], [-2.0, 0.0, 0.0, 5.0]];
    let local = into(&rows, [12.0, 4.0, 1.0]).unwrap();
    assert!(
        (local[0] - 2.0).abs() < 1e-5 && (local[1] - 2.0).abs() < 1e-5 && (local[2] - 1.0).abs() < 1e-5,
        "{local:?}"
    );
    assert_eq!(into(&[[0.0; 4]; 3], [1.0; 3]), None);
}
