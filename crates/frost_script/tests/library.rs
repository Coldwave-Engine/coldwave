//! What a tool is told of a library: the members of the table it returns.

use frost_core::{InputFrame, InputMap, Schema, Value, World};
use frost_script::ScriptHost;

#[test]
fn a_library_s_members_are_what_its_table_holds_when_it_has_run() {
    let mut host = ScriptHost::new();
    let source = "local kit = {}
-- Half of it.
-- Rounded down.
function kit.half(value)
    return value // 2
end

kit.sum = function(first, ...) return first end
local function hidden() end
kit.both = function(a) return function(b) return b end end
kit.speed, kit.name, kit.on = 4.5, \"kit\", true
kit.inner = { deep = function() end, [1] = 2 }
kit.shapes = { box = hidden }
for _, made in { \"up\", \"down\" } do kit[made] = function(by) return by end end
kit.half_again = kit.half
return kit";
    host.add_library("kit.luau", source).unwrap();
    host.add_library("list.luau", "return { 1, 2 }").unwrap();
    host.add_library("bad.luau", "error('no')").unwrap();
    host.add_library("reads.luau", "return { n = #each('Transform') }").unwrap();
    let function = |params: &[&str], variadic, about: &[&str]| frost_script::Member::Function {
        params: params.iter().map(|&name| name.to_owned()).collect(),
        variadic,
        about: about.iter().map(|&line| line.to_owned()).collect(),
    };
    let members = host.library_members("kit.luau").unwrap();
    let names: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
    // Made in a loop or under another name: found, because the table was looked at.
    let all = ["both", "down", "half", "half_again", "inner", "name", "on", "shapes", "speed", "sum", "up"];
    assert_eq!(names, all);
    let member = |name: &str| members.iter().find(|(known, _)| known == name).unwrap().1.clone();
    assert_eq!(member("half"), function(&["value"], false, &["Half of it.", "Rounded down."]));
    assert_eq!(member("half_again"), member("half"));
    assert_eq!(member("sum"), function(&["first"], true, &[]));
    assert_eq!(member("up"), function(&["by"], false, &[]));
    // Two functions on a line: how many it takes is known, what they are called is not.
    assert_eq!(member("both"), function(&["a1"], false, &[]));
    assert_eq!(member("speed"), frost_script::Member::Number);
    assert_eq!(member("name"), frost_script::Member::Text);
    assert_eq!(member("on"), frost_script::Member::Bool);
    assert_eq!(member("inner"), frost_script::Member::Other, "a table with a key that is no name");
    let shapes = frost_script::Member::Table(vec![("box".to_owned(), function(&[], false, &[]))]);
    assert_eq!(member("shapes"), shapes);
    // What is no plain table, fails, reads the world or is not there has no members.
    for none in ["list.luau", "bad.luau", "reads.luau", "none.luau"] {
        assert_eq!(host.library_members(none), None, "{none}");
    }
    // Asking changes nothing a script sees.
    host.load("main.luau", "assert(library('kit.luau').half(5) == 2)").unwrap();
}

#[test]
fn a_library_is_run_anew_each_time_with_globals_of_its_own() {
    let mut world = World::new();
    let entity = world.spawn();
    world.declare(Schema::new("Seen").field("n", Value::I32(0))).unwrap();
    let seen = world.component("Seen").unwrap();
    world.insert(entity, seen).unwrap();
    let mut host = ScriptHost::new();
    // A global, and a function that closes over nothing: what a kept copy of the code could share.
    host.add_library("count.luau", "count = 0 function up() count += 1 return count end return up").unwrap();
    let script = "local a, b = library('count.luau'), library('count.luau')
        function step() a() a() set(each('Seen')[1], 'Seen', 'n', a() * 100 + b()) end";
    host.load("main", script).unwrap();
    let map = InputMap::new();
    host.step(&mut world, &InputFrame::new(1, &map), &map, 1.0 / 60.0).unwrap();
    assert_eq!(world.get(entity, seen, "n"), Ok(Value::I32(301)));
    // Given anew, it is the new text that is run from then on.
    host.add_library("count.luau", "return function() return 7 end").unwrap();
    host.reload("main", script).unwrap();
    host.step(&mut world, &InputFrame::new(1, &map), &map, 1.0 / 60.0).unwrap();
    assert_eq!(world.get(entity, seen, "n"), Ok(Value::I32(707)));
}
