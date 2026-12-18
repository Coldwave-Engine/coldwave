//! Headless tests for the script debugger: breakpoints, steps, the stack, errors, and
//! that a debugger which stops nothing changes nothing.
#![cfg(feature = "debug")]

use frost_core::{ComponentId, Data, DataKey, Entity, InputFrame, InputMap, Schema, Value, World};
use frost_script::{DebugVariable, ScriptError, ScriptHost, StepKind, StopReason};

/// A world with one `Probe` entity named `probe`, which scripts write to.
fn probe() -> (World, ComponentId, Entity) {
    let mut world = World::new();
    let component = world.declare(Schema::new("Probe").field("n", Value::F32(0.0))).unwrap();
    let entity = world.spawn();
    world.insert(entity, component).unwrap();
    world.name(entity, "probe").unwrap();
    (world, component, entity)
}

fn step(host: &mut ScriptHost, world: &mut World) -> Result<(), ScriptError> {
    let map = InputMap::new();
    host.step(world, &InputFrame::new(1, &map), &map, 0.5)
}

/// A number a script keeps in `state`, as the world holds it.
fn kept(world: &World, script: &str, key: &str) -> Option<f64> {
    let Some(Data::Table(entries)) = world.state(script) else { return None };
    entries.iter().find_map(|entry| match entry {
        (DataKey::Text(name), Data::Number(value)) if name == key => Some(*value),
        _ => None,
    })
}

/// Where the host stands: the reason, the file and the line.
fn at(host: &ScriptHost) -> Option<(StopReason, String, u32)> {
    host.paused().map(|stop| (stop.reason, stop.file, stop.line))
}

fn shown(variables: &[DebugVariable]) -> Vec<(&str, &str)> {
    variables.iter().map(|variable| (variable.name.as_str(), variable.text.as_str())).collect()
}

/// Line 1 is the first line of the text.
const PLAY: &str = "local base = 10
state.total = state.total or 0

-- nothing runs on this line
local function double(n)
    local twice = n * 2
    return twice
end

function step(dt)
    local a = double(dt)
    local b = a + base
    for _, e in each(\"Probe\") do
        set(e, \"Probe\", \"n\", get(e, \"Probe\", \"n\") + b)
    end
    state.total = state.total + b
    state.seen = { first = a, list = { 1, 2, 3 } }
end
";

fn playing() -> (ScriptHost, World, ComponentId, Entity) {
    let (mut world, component, entity) = probe();
    let mut host = ScriptHost::new();
    host.attach().unwrap();
    host.load("play.luau", PLAY).unwrap();
    host.keep(&mut world).unwrap();
    (host, world, component, entity)
}

#[test]
fn a_breakpoint_is_set_on_its_line_or_moved_to_the_next_line_with_code() {
    let (mut host, ..) = playing();
    assert_eq!(
        host.set_breakpoints("play.luau", &[12, 4, 9, 400]),
        [(12, Some(12)), (4, Some(5)), (9, Some(10)), (400, None)],
        "a comment and a blank line move to the statement below: here, where a function is made"
    );
    assert_eq!(host.set_breakpoints("other.luau", &[3]), [(3, None)], "no code is from that file");
}

#[test]
fn a_breakpoint_stops_the_step_with_the_stack_and_the_locals_and_going_on_passes_it_once() {
    let (mut host, mut world, component, entity) = playing();
    host.set_breakpoints("play.luau", &[14]);
    step(&mut host, &mut world).unwrap();
    assert_eq!(at(&host), Some((StopReason::Breakpoint, "play.luau".into(), 14)));
    assert_eq!(world.get(entity, component, "n"), Ok(Value::F32(0.0)), "line 14 has not run");
    assert_eq!(kept(&world, "play.luau", "total"), Some(0.0), "nor has the step ended");

    let stack = host.stack();
    assert_eq!(stack.len(), 1, "{stack:?}");
    assert_eq!(
        (stack[0].file.as_str(), stack[0].line, stack[0].function.as_deref()),
        ("play.luau", 14, Some("step"))
    );
    let (locals, upvalues) = host.scope(0).unwrap();
    assert_eq!(
        shown(&locals),
        [("_", "1"), ("e", "0"), ("dt", "0.5"), ("a", "1"), ("b", "11")],
        "the innermost block first"
    );
    assert!(shown(&upvalues).contains(&("base", "10")), "{upvalues:?}");
    assert_eq!(host.scope(1), None);
    // The entity the loop handed out is the one the script is about.
    assert_eq!(
        host.paused().unwrap().entity,
        None,
        "`each` hands out numbers; nothing was read or written yet"
    );

    host.resume(&mut world, None).unwrap();
    assert_eq!(at(&host), None, "one entity, so the line runs once and the breakpoint is passed once");
    assert_eq!(world.get(entity, component, "n"), Ok(Value::F32(11.0)));
    assert_eq!(kept(&world, "play.luau", "total"), Some(11.0));

    // The next step stops there again, and now the script has touched the probe.
    step(&mut host, &mut world).unwrap();
    assert_eq!(at(&host), Some((StopReason::Breakpoint, "play.luau".into(), 14)));
    host.resume(&mut world, None).unwrap();
    step(&mut host, &mut world).unwrap();
    host.resume(&mut world, Some(StepKind::Over)).unwrap();
    assert_eq!(at(&host).map(|stop| stop.2), Some(13), "the loop's line, after its body");
    assert_eq!(host.paused().unwrap().entity, Some((entity, Some("probe".into()))));
    host.detach();
    host.resume(&mut world, None).unwrap();
    assert_eq!((at(&host), world.get(entity, component, "n")), (None, Ok(Value::F32(33.0))));
    step(&mut host, &mut world).unwrap();
    assert_eq!(at(&host), None, "detaching forgot the breakpoint");
}

#[test]
fn steps_go_over_into_and_out_of_a_call_by_the_depth_of_the_stack() {
    let (mut host, mut world, ..) = playing();
    host.set_breakpoints("play.luau", &[11]);
    let lines = |host: &ScriptHost| host.stack().iter().map(|frame| frame.line).collect::<Vec<_>>();

    step(&mut host, &mut world).unwrap();
    host.resume(&mut world, Some(StepKind::Over)).unwrap();
    assert_eq!(
        (at(&host).map(|stop| stop.0), lines(&host)),
        (Some(StopReason::Step), vec![12]),
        "over the call"
    );
    host.resume(&mut world, None).unwrap();
    assert_eq!(at(&host), None);

    step(&mut host, &mut world).unwrap();
    host.resume(&mut world, Some(StepKind::Into)).unwrap();
    assert_eq!(lines(&host), [6, 11], "into `double`, called from line 11");
    assert_eq!(host.stack()[0].function.as_deref(), Some("double"));
    assert_eq!(shown(&host.scope(0).unwrap().0), [("n", "0.5")]);
    assert_eq!(&shown(&host.scope(1).unwrap().0)[..1], [("dt", "0.5")], "the caller's locals are there too");
    host.resume(&mut world, Some(StepKind::Over)).unwrap();
    assert_eq!(lines(&host), [7, 11]);
    assert_eq!(shown(&host.scope(0).unwrap().0), [("n", "0.5"), ("twice", "1")]);
    host.resume(&mut world, Some(StepKind::Out)).unwrap();
    assert_eq!(lines(&host), [12], "back in the caller: nothing of line 11 is left to run");
    host.resume(&mut world, Some(StepKind::Over)).unwrap();
    assert_eq!(lines(&host), [13]);

    // Stepping off the end of the script ends the step; the command then stops at the
    // first line that runs next.
    host.set_breakpoints("play.luau", &[]);
    host.resume(&mut world, Some(StepKind::Out)).unwrap();
    assert_eq!(at(&host), None);
    step(&mut host, &mut world).unwrap();
    assert_eq!(at(&host), Some((StopReason::Step, "play.luau".into(), 11)));
    host.resume(&mut world, None).unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(at(&host), None, "and only once");
}

#[test]
fn a_pause_stops_at_the_first_line_that_runs() {
    let (mut host, mut world, ..) = playing();
    host.pause();
    step(&mut host, &mut world).unwrap();
    assert_eq!(at(&host), Some((StopReason::Pause, "play.luau".into(), 11)));
    host.resume(&mut world, None).unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(at(&host), None);
}

#[test]
fn tables_are_read_by_reference_a_hundred_entries_at_a_time() {
    let (mut world, ..) = probe();
    let mut host = ScriptHost::new();
    host.attach().unwrap();
    let source = "function step(dt)\n local big = {}\n for i = 1, 250 do big[i] = i * 2 end\n local nest = { name = \"n\", inner = { 7 } }\n return big, nest\nend\n";
    host.load("t.luau", source).unwrap();
    host.set_breakpoints("t.luau", &[5]);
    step(&mut host, &mut world).unwrap();
    let (locals, _) = host.scope(0).unwrap();
    assert_eq!(shown(&locals), [("dt", "0.5"), ("big", "table"), ("nest", "table")]);
    let (first, more) = host.expand(locals[1].reference.unwrap(), 0).unwrap();
    assert_eq!((first.len(), more), (100, true));
    assert_eq!(shown(&first[..2]), [("[1]", "2"), ("[2]", "4")]);
    // The rest is read from where the last answer ended.
    let (second, more) = host.expand(locals[1].reference.unwrap(), 100).unwrap();
    assert_eq!((second.len(), more, shown(&second[..1])), (100, true, vec![("[101]", "202")]));
    let (last, more) = host.expand(locals[1].reference.unwrap(), 200).unwrap();
    assert_eq!((last.len(), more, shown(&last[49..])), (50, false, vec![("[250]", "500")]));
    assert_eq!(host.expand(locals[1].reference.unwrap(), 400).unwrap(), (Vec::new(), false));
    let (entries, more) = host.expand(locals[2].reference.unwrap(), 0).unwrap();
    assert!(!more);
    let mut names = shown(&entries);
    names.sort_unstable();
    assert_eq!(names, [("inner", "table"), ("name", "\"n\"")]);
    let inner = entries.iter().find(|entry| entry.name == "inner").unwrap();
    assert_eq!(shown(&host.expand(inner.reference.unwrap(), 0).unwrap().0), [("[1]", "7")]);
    assert_eq!(host.expand(0, 0), None);
    assert_eq!(host.expand(999, 0), None);

    let reference = locals[1].reference.unwrap();
    host.resume(&mut world, None).unwrap();
    assert_eq!(host.expand(reference, 0), None, "a reference is good only while the script stands still");
}

#[test]
fn text_is_evaluated_where_the_script_stands_and_can_change_the_game() {
    let (mut host, mut world, component, entity) = playing();
    host.set_breakpoints("play.luau", &[14]);
    step(&mut host, &mut world).unwrap();
    let text = |host: &mut ScriptHost, world: &mut World, text: &str| {
        host.evaluate(world, 0, text).map(|value| value.text)
    };
    assert_eq!(text(&mut host, &mut world, "a + b"), Ok("12".into()), "locals");
    assert_eq!(text(&mut host, &mut world, "base * 2"), Ok("20".into()), "an upvalue");
    assert_eq!(text(&mut host, &mut world, "double(4)"), Ok("8".into()), "a function of the script");
    assert_eq!(text(&mut host, &mut world, "state.total"), Ok("0".into()), "the script's state");
    assert_eq!(text(&mut host, &mut world, "get(e, \"Probe\", \"n\")"), Ok("0".into()), "the world");
    assert_eq!(text(&mut host, &mut world, "nothing_by_this_name"), Ok("nil".into()));
    // Statements run too, against the world.
    assert_eq!(text(&mut host, &mut world, "set(e, \"Probe\", \"n\", 100)"), Ok("nil".into()));
    assert_eq!(world.get(entity, component, "n"), Ok(Value::F32(100.0)));
    assert_eq!(text(&mut host, &mut world, "a = 99"), Ok("nil".into()));
    assert_eq!(text(&mut host, &mut world, "a"), Ok("1".into()), "a local is a copy");

    let error = host.evaluate(&mut world, 0, "a +").unwrap_err();
    assert_eq!((error.code(), error.script()), ("E0301", "(evaluate)"));
    let error = host.evaluate(&mut world, 0, "error(\"no\")").unwrap_err();
    assert_eq!(error.code(), "E0302");
    assert_eq!(host.evaluate(&mut world, 5, "a").unwrap_err().code(), "E0302", "no such frame");
    let error = host.evaluate(&mut world, 0, "(function() while true do end end)()").unwrap_err();
    assert_eq!(error.code(), "E0305", "evaluated text has a budget of its own");

    // The step goes on from where it stood, with what the evaluation changed.
    assert_eq!(at(&host).map(|stop| stop.2), Some(14));
    host.resume(&mut world, None).unwrap();
    assert_eq!(world.get(entity, component, "n"), Ok(Value::F32(111.0)));
}

#[test]
fn a_stop_inside_pcall_goes_on_inside_it_and_a_caught_error_does_not_stop() {
    let (mut world, component, entity) = probe();
    let mut host = ScriptHost::new();
    host.attach().unwrap();
    let source = "local function risky(n)
    local doubled = n * 2
    if doubled > 5 then
        error(\"too big\")
    end
    return doubled
end

function step(dt)
    local ok, value = pcall(risky, 2)
    local failed, why = pcall(risky, 4)
    local e = each(\"Probe\")[1]
    set(e, \"Probe\", \"n\", (ok and value or -1) + (failed and 100 or 0))
end
";
    host.load("p.luau", source).unwrap();
    let mut plain = probe();
    let mut bare = ScriptHost::new();
    bare.load("p.luau", source).unwrap();
    step(&mut bare, &mut plain.0).unwrap();

    host.set_breakpoints("p.luau", &[2]);
    step(&mut host, &mut world).unwrap();
    let frames: Vec<_> = host.stack().iter().map(|frame| (frame.function.clone(), frame.line)).collect();
    assert_eq!(frames, [(Some("risky".into()), 2), (Some("step".into()), 10)], "pcall itself is left out");
    host.resume(&mut world, Some(StepKind::Over)).unwrap();
    assert_eq!(at(&host).map(|stop| stop.2), Some(3));
    host.resume(&mut world, Some(StepKind::Out)).unwrap();
    assert_eq!(at(&host).map(|stop| (stop.0, stop.2)), Some((StopReason::Step, 11)), "out through pcall");
    // The second call stops at the breakpoint, then raises inside pcall: caught, no stop.
    host.resume(&mut world, None).unwrap();
    assert_eq!(at(&host).map(|stop| (stop.0, stop.2)), Some((StopReason::Breakpoint, 2)));
    assert_eq!(shown(&host.scope(0).unwrap().0), [("n", "4")]);
    host.resume(&mut world, None).unwrap();
    assert_eq!(at(&host), None);
    assert_eq!(world.get(entity, component, "n"), Ok(Value::F32(4.0)));
    assert_eq!(world.checksum(), plain.0.checksum(), "the same as with no debugger");
}

#[test]
fn an_error_stops_where_it_was_raised_with_its_locals_and_going_on_ends_the_step_with_it() {
    let source = "local function check(e, limit)
    local n = get(e, \"Probe\", \"n\")
    local over = n - limit
    if over >= 0 then
        error(\"over by \" .. over)
    end
end

state.steps = 0
function step(dt)
    state.steps += 1
    for _, e in each(\"Probe\") do
        set(e, \"Probe\", \"n\", state.steps)
        check(e, 2)
    end
end
";
    let run = |attach: bool| {
        let (mut world, ..) = probe();
        let mut host = ScriptHost::new();
        if attach {
            host.attach().unwrap();
        }
        host.load("e.luau", source).unwrap();
        step(&mut host, &mut world).unwrap();
        (host, world)
    };
    let (mut bare, mut plain) = run(false);
    let expected = step(&mut bare, &mut plain).unwrap_err();
    assert_eq!(expected.to_string(), "E0302 e.luau line 5: over by 0");

    let (mut host, mut world) = run(true);
    step(&mut host, &mut world).unwrap();
    let stop = host.paused().unwrap();
    assert_eq!((stop.reason, stop.file.as_str(), stop.line), (StopReason::Error, "e.luau", 5));
    assert_eq!(stop.error.as_ref(), Some(&expected), "the error is the one a run with no debugger gets");
    assert_eq!(stop.entity.map(|(_, name)| name), Some(Some("probe".into())));
    let frames: Vec<_> = host.stack().iter().map(|frame| (frame.function.clone(), frame.line)).collect();
    assert_eq!(frames, [(Some("check".into()), 5), (Some("step".into()), 14)]);
    let locals = host.scope(0).unwrap().0;
    assert_eq!(&shown(&locals)[1..], [("limit", "2"), ("n", "2"), ("over", "0")], "{locals:?}");
    assert_eq!(host.evaluate(&mut world, 0, "over + limit").map(|value| value.text), Ok("2".into()));
    assert_eq!(kept(&world, "e.luau", "steps"), Some(1.0), "the step is not over");

    assert_eq!(host.resume(&mut world, None), Err(expected));
    assert_eq!(host.paused(), None);
    assert_eq!(world.checksum(), plain.checksum(), "and the world is the one a run with no debugger leaves");
}

#[test]
fn a_breakpoint_in_a_reloaded_script_or_a_library_is_set_in_the_new_code() {
    let (mut world, component, entity) = probe();
    let mut host = ScriptHost::new();
    host.attach().unwrap();
    host.add_library(
        "lib/kit.luau",
        "local kit = {}\nfunction kit.add(a, b)\n    return a + b\nend\nreturn kit\n",
    )
    .unwrap();
    let source = |bonus: i32| {
        format!("local kit = library(\"lib/kit.luau\")\nfunction step(dt)\n    local e = each(\"Probe\")[1]\n    set(e, \"Probe\", \"n\", kit.add(1, {bonus}))\nend\n")
    };
    // Asked for before any code is loaded: kept, and set as the code arrives.
    assert_eq!(host.set_breakpoints("main.luau", &[4]), [(4, None)]);
    host.load("main.luau", &source(1)).unwrap();
    assert_eq!(host.set_breakpoints("lib/kit.luau", &[3]), [(3, Some(3))]);

    step(&mut host, &mut world).unwrap();
    assert_eq!(at(&host), Some((StopReason::Breakpoint, "main.luau".into(), 4)));
    host.resume(&mut world, None).unwrap();
    assert_eq!(at(&host), Some((StopReason::Breakpoint, "lib/kit.luau".into(), 3)));
    assert_eq!(host.stack().len(), 2);
    host.resume(&mut world, None).unwrap();
    assert_eq!(world.get(entity, component, "n"), Ok(Value::F32(2.0)));

    host.reload("main.luau", &source(5)).unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(at(&host), Some((StopReason::Breakpoint, "main.luau".into(), 4)), "the new code has it");
    host.resume(&mut world, None).unwrap();
    assert_eq!(
        at(&host).map(|stop| stop.1),
        Some("lib/kit.luau".into()),
        "and so has the library it took in again"
    );
    host.resume(&mut world, None).unwrap();
    assert_eq!(world.get(entity, component, "n"), Ok(Value::F32(6.0)));
}

#[test]
fn a_debugger_that_stops_nothing_changes_nothing() {
    // Every way a step can end: well, with an error from the script, with one from the
    // API, out of budget, out of memory, by yielding where nothing can.
    let sources = [
        PLAY,
        "function step(dt) local t = nil; return t.x end",
        "function step(dt) get(12345, \"Probe\", \"n\") end",
        "function step(dt) set(each(\"Probe\")[1], \"Nope\", \"n\", 1) end",
        "function step(dt) while true do end end",
        "function step(dt) pcall(function() while true do end end) end",
        "local s = \"x\"\nfunction step(dt) while true do s = s .. s end end",
        "function step(dt) coroutine.yield(1) end",
        "function step(dt) error({ code = 1 }) end",
        "function step(dt) local co = coroutine.wrap(function() error(\"inside\") end); co() end",
    ];
    for source in sources {
        let run = |attach: bool| {
            let (mut world, ..) = probe();
            let mut host = ScriptHost::new();
            host.load("s.luau", source).unwrap();
            let mut results = Vec::new();
            for turn in 0..3 {
                if attach && turn == 0 {
                    host.attach().unwrap();
                }
                let mut result = step(&mut host, &mut world);
                // An error stops the script; going on gives the error.
                if host.paused().is_some() {
                    assert_eq!(result, Ok(()));
                    result = host.resume(&mut world, None);
                }
                // A table has no text of its own but its address.
                let text =
                    result.map_err(|error| error.to_string().split("table: ").next().unwrap().to_owned());
                results.push((text, world.checksum()));
            }
            results
        };
        assert_eq!(run(true), run(false), "{source}");
    }
}

#[test]
fn where_a_script_cannot_be_stopped_it_runs_on() {
    // Luau cannot leave a comparator of `table.sort` and come back to it, and the
    // debugger stops only the coroutine a step runs in, not one the script made.
    let source = "function step(dt)
    local list = { 3, 1, 2 }
    table.sort(list, function(a, b)
        return a < b
    end)
    local co = coroutine.wrap(function()
        local inside = list[1]
        coroutine.yield(inside)
    end)
    set(each(\"Probe\")[1], \"Probe\", \"n\", co() + list[3])
end
";
    let (mut world, component, entity) = probe();
    let mut host = ScriptHost::new();
    host.attach().unwrap();
    host.load("c.luau", source).unwrap();
    assert_eq!(host.set_breakpoints("c.luau", &[4, 7, 10]), [(4, Some(4)), (7, Some(7)), (10, Some(10))]);
    step(&mut host, &mut world).unwrap();
    assert_eq!(at(&host), Some((StopReason::Breakpoint, "c.luau".into(), 10)), "lines 4 and 7 were passed");
    // A step into the coroutine's call does not stop inside it either.
    host.resume(&mut world, Some(StepKind::Into)).unwrap();
    assert_eq!(at(&host), Some((StopReason::Step, "c.luau".into(), 11)), "the function's last line");
    assert_eq!(world.get(entity, component, "n"), Ok(Value::F32(4.0)));
    host.resume(&mut world, None).unwrap();
    assert_eq!(at(&host), None);
}

#[test]
fn scripts_are_compiled_as_a_shipped_game_s_unless_a_debugger_is_attached() {
    let source = "local turns = 0
function step(dt)
    local probe = each(\"Probe\")[1]
    turns += 1
    set(probe, \"Probe\", \"n\", turns)
end
";
    let (mut world, component, entity) = probe();
    let mut host = ScriptHost::new();
    host.load("a.luau", source).unwrap();
    step(&mut host, &mut world).unwrap();
    let (memory, checksum) = (host.memory(), world.checksum());

    // Attaching runs nothing and compiles nothing again: the script keeps its count,
    // and stops without the names of its locals.
    host.attach().unwrap();
    assert!(!host.named());
    assert_eq!((host.memory(), world.checksum()), (memory, checksum));
    assert_eq!(host.set_breakpoints("a.luau", &[5]), [(5, Some(5))]);
    step(&mut host, &mut world).unwrap();
    assert_eq!(at(&host), Some((StopReason::Breakpoint, "a.luau".into(), 5)));
    let (locals, upvalues) = host.scope(0).unwrap();
    assert_eq!((shown(&locals), shown(&upvalues)), (vec![], vec![("(upvalue 1)", "2")]), "no names");
    host.resume(&mut world, None).unwrap();
    assert_eq!(world.get(entity, component, "n"), Ok(Value::F32(2.0)), "the count went on");

    // Asked to, it compiles the script again with them: a reload, so the count starts over.
    host.recompile();
    assert!(host.named() && host.memory() > memory);
    step(&mut host, &mut world).unwrap();
    let (locals, upvalues) = host.scope(0).unwrap();
    assert_eq!(
        (shown(&locals), shown(&upvalues)),
        (vec![("dt", "0.5"), ("probe", "0")], vec![("turns", "1")])
    );
    host.resume(&mut world, None).unwrap();

    // Detached, what is loaded stays until it is asked to be put back; then the code
    // takes the memory it took before any debugger came.
    host.detach();
    assert!(host.named());
    host.recompile();
    assert!(!host.named());
    assert_eq!(host.memory(), memory);
    // And a script loaded now is compiled as before.
    host.load("b.luau", "function step(dt) end").unwrap();
    assert!(!host.named());
}

#[test]
fn only_the_debugger_asks_for_another_way_to_compile() {
    // By construction: every script goes through the one compiler `math.rs` makes, and
    // the only place that asks it for the names of locals is the attached debugger.
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut asking = Vec::new();
    let mut folders = vec![folder.clone()];
    while let Some(next) = folders.pop() {
        for entry in std::fs::read_dir(next).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if std::fs::read_to_string(&path).unwrap().contains(".set_debug_level(") {
                asking.push(path.strip_prefix(&folder).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    assert_eq!(asking, ["host/debugger.rs"]);
    let makers = std::fs::read_to_string(folder.join("math.rs")).unwrap();
    assert_eq!(makers.matches("Compiler::new()").count(), 1, "one compiler, made in one place");
}

#[test]
fn an_error_passes_by_when_the_debugger_is_told_not_to_stop_at_errors() {
    let (mut world, ..) = probe();
    let source = "function step(dt)\n    local n = nil\n    return n.x\nend\n";
    let failed = |host: &mut ScriptHost, world: &mut World| step(host, world).unwrap_err().to_string();
    let mut plain = ScriptHost::new();
    plain.load("e.luau", source).unwrap();
    let undebugged = failed(&mut plain, &mut world);

    let mut host = ScriptHost::new();
    host.attach().unwrap();
    host.load("e.luau", source).unwrap();
    assert!(host.stops_on_errors());
    host.stop_on_errors(false);
    assert_eq!(failed(&mut host, &mut world), undebugged, "the error a game with no debugger ends with");
    assert_eq!(at(&host), None);
    // Breakpoints stop as before, and the switch goes back.
    host.set_breakpoints("e.luau", &[3]);
    step(&mut host, &mut world).unwrap();
    assert_eq!(at(&host), Some((StopReason::Breakpoint, "e.luau".to_owned(), 3)));
    assert_eq!(host.resume(&mut world, None).unwrap_err().to_string(), undebugged);
    host.set_breakpoints("e.luau", &[]);
    host.stop_on_errors(true);
    step(&mut host, &mut world).unwrap();
    assert_eq!(at(&host), Some((StopReason::Error, "e.luau".to_owned(), 3)));
}

#[test]
fn prints_are_kept_with_their_file_and_line_with_and_without_a_debugger() {
    let library = "local tally = {}\nfunction tally.say(n)\n    print(\"tally\", n)\nend\nreturn tally\n";
    let source = "local tally = library(\"tally.luau\")\nprint(\"loaded\")\nfunction step(dt)\n    print(\"step\", dt)\n    tally.say(2)\n    pcall(print, \"handed on\")\nend\n";
    for attached in [false, true] {
        let (mut world, ..) = probe();
        let mut host = ScriptHost::new();
        if attached {
            host.attach().unwrap();
        }
        frost_script::hold_prints();
        host.add_library("tally.luau", library).unwrap();
        host.load("p.luau", source).unwrap();
        assert_eq!(host.take_prints(), [], "nothing is kept until it is asked for");
        host.keep_prints();
        step(&mut host, &mut world).unwrap();
        let kept = host.take_prints();
        let kept: Vec<_> = kept
            .iter()
            .map(|printed| (printed.file.as_deref(), printed.line, printed.text.as_str()))
            .collect();
        assert_eq!(
            kept,
            [
                (Some("p.luau"), Some(4), "step\t0.5"),
                (Some("tally.luau"), Some(3), "tally\t2"),
                (Some("p.luau"), Some(6), "handed on"),
            ],
            "attached: {attached}"
        );
        assert_eq!(host.take_prints(), []);
        assert_eq!(frost_script::hold_prints().len(), 4, "and they are written where they were");
    }
}
