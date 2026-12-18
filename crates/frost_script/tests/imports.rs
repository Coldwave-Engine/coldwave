//! A script's globals are found when it is loaded, not at every use: the engine's
//! functions and Luau's libraries cannot change under a script, so `get` and `math.floor`
//! are looked up once. What may change is still read each time, and the work a script
//! does is counted exactly as before: no call is made without being counted.
use frost_core::{InputFrame, InputMap, Schema, Value, World};
use frost_script::ScriptHost;

fn step(host: &mut ScriptHost, world: &mut World) {
    let map = InputMap::new();
    host.step(world, &InputFrame::new(1, &map), &map, 1.0 / 60.0).unwrap();
}

/// Every kind of call Luau's compiler could make without a call (its built-in
/// functions, `pcall`, the loops over `pairs` and `ipairs`), each counted.
const BUSY: &str = r##"
local list = { 3, 1, 2 }
function step(dt)
    local n = 0
    for i, v in ipairs(list) do n += math.floor(v + 0.5) + math.ceil(v) + math.round(v) end
    for k, v in pairs(list) do n += math.max(v, 1) + math.min(v, 9) + math.abs(-v) + math.sign(v) end
    for k, v in next, list do n += math.clamp(v, 0, 2) + math.sqrt(v * v) + math.fmod(v, 2) end
    for k, v in list do n += math.deg(math.rad(v)) end
    n += select("#", 1, 2, 3) + #tostring(n) + string.len("abc") + string.byte("a") + #string.char(65)
    n += #string.sub("hello", 2, 3) + tonumber("4")
    n += bit32.band(7, 3) + bit32.bor(1, 2) + bit32.bxor(1, 3) + bit32.lshift(1, 2) + bit32.rshift(8, 1)
    n += bit32.bnot(0) % 2 + bit32.extract(7, 0, 2) + bit32.countlz(1) + bit32.countrz(8)
    table.insert(list, 1)
    table.remove(list)
    n += table.unpack(list) + rawget(list, 1) + rawlen(list)
    rawset(list, 1, 3)
    assert(rawequal(list, list) and type(n) == "number" and typeof(n) == "number")
    assert(getmetatable(list) == nil and setmetatable(list, nil) == list)
    local ok, kind = pcall(function() return type(n) end)
    assert(ok and kind == "number")
    local b = buffer.create(8)
    buffer.writef64(b, 0, n)
    n = buffer.readf64(b, 0)
    local v = vector.create(1, 2, 3)
    n += vector.dot(v, v) + vector.magnitude(v) * 0
    state.n = n
end
"##;

#[test]
fn every_call_and_loop_turn_is_counted_as_it_was() {
    let mut host = ScriptHost::new();
    let mut world = World::new();
    host.load("busy.luau", BUSY).unwrap();
    let loaded = host.work();
    step(&mut host, &mut world);
    let once = host.work() - loaded;
    step(&mut host, &mut world);
    assert_eq!(host.work() - loaded, 2 * once);
    // The count of the engine before a script's globals were found at load (r414).
    assert_eq!((loaded, once), (1, 94));
}

/// What a script may change is read each time it is used: its own globals, what
/// `state` holds, a field of the world, a tuning value set while the game runs, and an
/// engine function it names its own.
#[test]
fn what_can_change_is_still_read_each_time() {
    let mut host = ScriptHost::new();
    let mut world = World::new();
    let unit = world.declare(Schema::new("Unit").field("speed", Value::F32(1.0))).unwrap();
    let entity = world.spawn();
    world.insert(entity, unit).unwrap();
    world.name(entity, "hero").unwrap();
    host.tune([("jump".to_owned(), 300.0)]);
    host.load(
        "own.luau",
        r#"
        count = 0
        local function floor(x) return math.floor(x) end
        function has(entity, part) return "mine" end
        function bump() count += 1 end
        function step(dt)
            bump()
            state.seen = (state.seen or 0) + count
            state.speed = get(find("hero"), "Unit", "speed")
            state.has = has(find("hero"), "Unit")
            state.jump = tuning.jump
            state.floor = floor(2.5) + math.max(1, state.seen)
            if count == 2 then
                -- Reaching for the environment still works, and what is put there is used.
                getfenv().find = function() return nil end
                state.found = find("hero")
            end
        end"#,
    )
    .unwrap();
    step(&mut host, &mut world);
    world.set(entity, unit, "speed", Value::F32(4.0)).unwrap();
    host.tune([("jump".to_owned(), 280.0)]);
    step(&mut host, &mut world);
    let kept = format!("{:?}", world.state("own.luau").unwrap());
    for held in ["seen", "3", "4", "mine", "5", "280"] {
        assert!(kept.contains(held), "{held} is not in {kept}");
    }
    assert!(!kept.contains("found"), "the script's own `find` gave nil: {kept}");
}
