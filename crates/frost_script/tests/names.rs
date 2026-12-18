//! Names are resolved once and mean the same every time: the same word under two
//! components, a mistake after the right name was learnt, and another world with its
//! components in another order.

use frost_core::{InputFrame, InputMap, Schema, Value, World};
use frost_script::ScriptHost;

/// A world with `A { x, y }` and `B { y, x }`, declared in the order given, and one
/// entity named `it` that has both.
fn world(first: &str) -> World {
    let mut world = World::new();
    let a = Schema::new("A").field("x", Value::F32(1.0)).field("y", Value::F32(2.0));
    let b = Schema::new("B").field("y", Value::F32(3.0)).field("x", Value::I32(4));
    let ids = match first {
        "A" => [world.declare(a).unwrap(), world.declare(b).unwrap()],
        _ => [world.declare(b).unwrap(), world.declare(a).unwrap()],
    };
    let it = world.spawn();
    world.name(it, "it").unwrap();
    for id in ids {
        world.insert(it, id).unwrap();
    }
    world
}

#[test]
fn a_name_means_the_same_the_first_time_and_every_time_after() {
    let source = r#"
function step(dt)
    local it = find("it")
    -- The same two words under two components, each read and written twice.
    for round = 1, 2 do
        assert(get(it, "A", "x") == round and get(it, "A", "y") == 2)
        assert(get(it, "B", "x") == 3 + round and get(it, "B", "y") == 3)
        set(it, "A", "x", round + 1)
        set(it, "B", "x", round + 4)
    end
    set(it, "A", "x", 1)
    set(it, "B", "x", 4)
    -- A mistake reads as it always did, also after the names were learnt.
    local ok, said = pcall(set, it, "B", "x", 0.5)
    assert(not ok and string.find(tostring(said), "not a whole number", 1, true), tostring(said))
    ok, said = pcall(get, it, "A", "z")
    assert(not ok and string.find(tostring(said), "no field \"z\"", 1, true), tostring(said))
    ok, said = pcall(get, it, "C", "x")
    assert(not ok and string.find(tostring(said), "no component is named \"C\"", 1, true), tostring(said))
    ok, said = pcall(set, it, "A", "x", "one")
    assert(not ok and string.find(tostring(said), "holds a number", 1, true), tostring(said))
    assert(has(it, "A") and #each("A", "B") == 1)
end
"#;
    let mut host = ScriptHost::new();
    host.load("names", source).unwrap();
    let map = InputMap::new();
    let frame = InputFrame::new(1, &map);
    // One machine, three worlds: the second has the components the other way round, so
    // a place learnt in the first would be the wrong one; the third is a copy.
    let mut one = world("A");
    let mut other = world("B");
    for _ in 0..2 {
        host.step(&mut one, &frame, &map, 1.0 / 60.0).unwrap();
        host.step(&mut other, &frame, &map, 1.0 / 60.0).unwrap();
    }
    let mut copy = one.clone();
    host.step(&mut copy, &frame, &map, 1.0 / 60.0).unwrap();
    assert_eq!(copy.checksum(), one.checksum());
}

#[test]
fn entity_numbers_keep_generation_and_reject_nonhandles() {
    let mut world = world("A");
    let mut host = ScriptHost::new();
    host.load(
        "numbers",
        r#"
        function step(dt)
            local e=each('A')[1]
            for _,bad in {-1,0.5,4294967296.5,2^53,2^64,math.huge,-math.huge,0/0} do
                assert(not has(bad,'A'))
                assert(not pcall(get,bad,'A','x'))
                assert(not pcall(set,bad,'A','x',9))
            end
            assert(get(-0.0,'A','x')==1)
            despawn(e)
            local next=spawn('A')
            assert(next==4294967296+e and not has(e,'A'))
            set(next,'A','x',3)
            assert(get(next,'A','x')==3)
        end
    "#,
    )
    .unwrap();
    let map = InputMap::new();
    host.step(&mut world, &InputFrame::new(1, &map), &map, 0.1).unwrap();
}
