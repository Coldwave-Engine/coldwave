//! `input.just_pressed` and `input.just_released`: true only on the step an action's state
//! changes, held against the step before's input the host is handed.

use frost_core::{Data, DataKey, InputFrame, InputMap, PlayerId, World};
use frost_script::ScriptHost;

#[test]
fn a_press_and_a_let_go_are_each_true_for_one_step() {
    let mut map = InputMap::new();
    let jump = map.declare("jump");
    let mut world = World::new();
    let mut host = ScriptHost::new();
    host.load(
        "edges.luau",
        r#"
        state.seen = ""
        function step(dt)
            local down = input.just_pressed("jump")
            local up = input.just_released("jump", 0)
            state.seen ..= (if down then "P" elseif up then "R" else ".")
        end
        "#,
    )
    .unwrap();
    host.keep(&mut world).unwrap();
    let mut before = InputFrame::new(1, &map);
    for held in [false, true, true, true, false, false, true, false] {
        let mut now = InputFrame::new(1, &map);
        now.set(PlayerId(0), jump, if held { 1.0 } else { 0.0 });
        host.input_before(&before);
        host.step(&mut world, &now, &map, 1.0 / 60.0).unwrap();
        before = now;
    }
    let Some(Data::Table(kept)) = world.state("edges.luau") else { panic!("no state") };
    let seen = kept.iter().find(|(key, _)| *key == DataKey::Text("seen".into())).map(|(_, value)| value);
    assert_eq!(seen, Some(&Data::Text(".P..R.PR".into())));
}
