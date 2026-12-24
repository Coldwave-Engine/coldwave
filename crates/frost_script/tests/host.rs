//! Headless tests for the host: hot reload, errors, the sandbox and the script API.

use frost_core::{ComponentId, Entity, InputFrame, InputMap, PlayerId, Schema, Value, World};
use frost_script::{ScriptError, ScriptHost};

/// A world with one `Probe` entity that scripts write to, so a test can read the result.
fn probe() -> (World, ComponentId, Entity) {
    let mut world = World::new();
    let schema = Schema::new("Probe")
        .field("n", Value::F32(0.0))
        .field("count", Value::I32(0))
        .field("flag", Value::Bool(false))
        .field("text", Value::Str(String::new()));
    let component = world.declare(schema).unwrap();
    let entity = world.spawn();
    world.insert(entity, component).unwrap();
    (world, component, entity)
}

fn step(host: &mut ScriptHost, world: &mut World) -> Result<(), ScriptError> {
    let map = InputMap::new();
    host.step(world, &InputFrame::new(1, &map), &map, 0.5)
}

/// Loads one script, steps it once and returns the world it wrote to.
fn run_once(source: &str) -> (World, ComponentId, Entity) {
    let (mut world, component, entity) = probe();
    let mut host = ScriptHost::new();
    host.load("test", source).unwrap();
    step(&mut host, &mut world).unwrap();
    (world, component, entity)
}

/// Counts steps in `state` and moves the probe by a constant, which the reload changes.
fn mover(speed: i32) -> String {
    format!(
        r#"
        local SPEED = {speed}
        state.steps = state.steps or 0
        function step(dt)
            state.steps += 1
            for _, e in each("Probe") do
                set(e, "Probe", "count", state.steps)
                set(e, "Probe", "n", get(e, "Probe", "n") + SPEED * dt)
            end
        end
        "#
    )
}

#[test]
fn a_reload_changes_the_code_and_keeps_the_world_and_the_script_state() {
    let (mut world, probe, e) = probe();
    let mut host = ScriptHost::new();
    host.load("mover", &mover(2)).unwrap();
    for _ in 0..10 {
        step(&mut host, &mut world).unwrap();
    }
    assert_eq!(world.get(e, probe, "n"), Ok(Value::F32(10.0)));
    assert_eq!(world.get(e, probe, "count"), Ok(Value::I32(10)));

    host.reload("mover", &mover(-4)).unwrap();
    for _ in 0..10 {
        step(&mut host, &mut world).unwrap();
    }
    assert_eq!(world.get(e, probe, "count"), Ok(Value::I32(20)), "the step count carried on from 10");
    assert_eq!(world.get(e, probe, "n"), Ok(Value::F32(-10.0)), "from 10, ten steps at the new speed");
}

#[test]
fn a_reload_that_fails_keeps_the_old_code_running() {
    let (mut world, probe, e) = probe();
    let mut host = ScriptHost::new();
    host.load("mover", &mover(2)).unwrap();
    step(&mut host, &mut world).unwrap();

    let broken =
        host.reload("mover", "local SPEED = 9\nfunction step(dt)\n  set(e, \"Probe\" \"n\", 1)\nend");
    let error = broken.unwrap_err();
    assert_eq!((error.code(), error.script(), error.line()), ("E0301", "mover", Some(3)));

    let fails_at_load = host.reload("mover", "function step(dt) end\nerror(\"not ready\")").unwrap_err();
    assert_eq!((fails_at_load.code(), fails_at_load.line()), ("E0302", Some(2)));

    step(&mut host, &mut world).unwrap();
    assert_eq!(world.get(e, probe, "n"), Ok(Value::F32(2.0)), "two steps at the old speed");
    assert_eq!(world.get(e, probe, "count"), Ok(Value::I32(2)));
}

#[test]
fn a_reload_whose_top_level_fails_puts_state_back_as_the_last_step_left_it() {
    let (mut world, probe, e) = probe();
    let mut host = ScriptHost::new();
    host.load("mover", &mover(2)).unwrap();
    step(&mut host, &mut world).unwrap();
    // The new top level writes into `state`, then fails: what it wrote is undone.
    let failed = host.reload("mover", "state.steps = 99\nstate.extra = {1, 2}\nerror(\"not ready\")");
    assert_eq!(failed.unwrap_err().code(), "E0302");
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.get(e, probe, "count"), Ok(Value::I32(2)), "the count goes on from 1, not from 99");
}

#[test]
fn errors_carry_a_code_the_script_name_a_line_and_plain_words() {
    let mut host = ScriptHost::new();
    let syntax = host.load("typo", "local x = 1\nlocal y = = 2").unwrap_err();
    assert_eq!((syntax.code(), syntax.script(), syntax.line()), ("E0301", "typo", Some(2)));
    let text = syntax.to_string();
    assert!(text.starts_with("E0301 typo line 2: the script is not valid Luau: "), "{text}");
    assert!(text.ends_with("Fix that line and load it again."), "{text}");
    host.load("typo", "function step(dt) end").expect("a failed load leaves the name free");

    let (mut world, _, _) = probe();
    host.load("raises", "function step(dt)\n  local t = nil\n  return t.x\nend").unwrap();
    let raised = step(&mut host, &mut world).unwrap_err();
    assert_eq!((raised.code(), raised.script(), raised.line()), ("E0302", "raises", Some(3)));
    assert!(raised.to_string().contains("attempt to index nil"), "{raised}");
    assert_eq!(world.entity_count(), 1, "the world came back from the failed step");

    assert_eq!(host.load("raises", "").unwrap_err().code(), "E0303");
    let missing = host.reload("ghost", "").unwrap_err();
    assert_eq!((missing.code(), missing.script(), missing.line()), ("E0304", "ghost", None));
    assert_eq!(missing.to_string(), "E0304 ghost: no script with this name is loaded. Use `load` first.");
}

#[test]
fn a_wrong_call_into_the_api_says_what_to_try_and_where() {
    let message_of = |source: &str| {
        let (mut world, _, _) = probe();
        let mut host = ScriptHost::new();
        host.load("test", source).unwrap();
        let error = step(&mut host, &mut world).unwrap_err();
        assert_eq!((error.code(), error.line()), ("E0302", Some(2)), "{error}");
        error.to_string()
    };
    let in_step = |call: &str| format!("function step(dt)\n  {call}\nend");

    assert_eq!(
        message_of(&in_step("each(\"Prob\")")),
        "E0302 test line 2: no component is named \"Prob\". Did you mean \"Probe\"? Declared components: Probe. See `frost reference project`."
    );
    // What was nil is named, with what it most likely meant; Rust's types are not said.
    for (call, said) in [
        ("sound.paly(1)", "`sound.paly` is not a function (it is nil). Did you mean `sound.play`?"),
        // Both would speak: the nil is named, then the one "did you mean", from `guesses`.
        ("Destroy(1)", "`Destroy` is not a function (it is nil). There is no `Destroy` here; did you mean `despawn`? e.g. `despawn(e)`"),
        ("local q = undefinedthing.foo", "attempt to index nil with 'foo': `undefinedthing` is an undefined global."),
        ("set(nil, \"Probe\", \"n\", 1)", "`set` was given nil as argument 1, where it takes a number or a table. See `frost reference set`. `set` takes its arguments in this order, e.g. `set(entity, \"Component\", \"field\", value)`"),
    ] {
        assert_eq!(message_of(&in_step(call)), format!("E0302 test line 2: {said}"));
    }
    assert_eq!(
        message_of(&in_step("set(each(\"Probe\")[1], \"Probe\", \"n\", \"fast\")")),
        "E0302 test line 2: field \"Probe.n\" holds a number, but was given a string. See `frost reference set`."
    );
    assert_eq!(
        message_of(&in_step("set(each(\"Probe\")[1], \"Probe\", \"text\", 7)")),
        "E0302 test line 2: field \"Probe.text\" holds a string, but was given the number 7. See `frost reference set`."
    );
    assert_eq!(
        message_of(&in_step("set(each(\"Probe\")[1], \"Probe\", \"count\", 3e10)")),
        "E0302 test line 2: field \"Probe.count\" holds a whole number that fits 32 bits, but was given 30000000000, which does not fit 32 bits. See `frost reference set`."
    );
    assert_eq!(
        message_of(&in_step("set(each(\"Probe\")[1], \"Probe\", \"count\", 1.5)")),
        "E0302 test line 2: field \"Probe.count\" holds a whole number that fits 32 bits, but was given 1.5, which is not a whole number. Round it with math.floor or math.round, or declare the field with a fraction (0.0) in the project file. See `frost reference set`."
    );
    assert_eq!(
        message_of(&in_step("input.get(\"fly\", 1)")),
        "E0302 test line 2: there is no player 1. This game has 1, counted from 0: player 0. The project file sets how many with `players` under `[input]`. See `frost reference input.get`."
    );
    assert!(message_of(&in_step("input.held(\"fly\", -1)")).contains("there is no player -1"));
    assert!(message_of(&in_step("input.get(\"fly\", 0.5)")).contains("there is no player 0.5"));
    assert!(message_of(&in_step("get(each(\"Probe\")[1], \"Probe\", \"speed\")")).contains("E0004"));
    assert!(message_of(&in_step("get(12345, \"Probe\", \"n\")")).contains("E0002"));
    assert!(message_of(&in_step("input.get(\"fly\")")).contains("no input action is named \"fly\""));
    assert!(message_of(&in_step("math.random(3, 1)")).contains("needs whole numbers with m <= n"));
    assert!(message_of(&in_step("send(\"hit\", nil, {})")).contains("but was given a table"));

    let mut host = ScriptHost::new();
    let early = host.load("early", "local n = 1\nspawn(\"Probe\")").unwrap_err();
    assert_eq!((early.code(), early.line()), ("E0302", Some(2)));
    assert!(early.to_string().contains("Move this call into `function step(dt)`"), "{early}");
    for call in ["math.random()", "find(\"probe\")", "input.get(\"fly\")"] {
        let early = host.load("early", call).unwrap_err();
        assert!(early.to_string().contains("Move this call into `function step(dt)`"), "{call}: {early}");
    }
}

#[test]
fn scripts_cannot_reach_files_the_clock_or_unseeded_random() {
    let (world, probe, e) = run_once(
        r#"
        function step(dt)
            local reachable = {}
            for _, name in { "os", "io", "debug", "package", "loadstring", "collectgarbage", "gcinfo" } do
                if getfenv()[name] ~= nil then
                    table.insert(reachable, name)
                end
            end
            if require ~= library then table.insert(reachable, "require") end -- `library` by Luau's name
            if math.randomseed ~= nil then
                table.insert(reachable, "math.randomseed")
            end
            local patched = pcall(function()
                math.random = function() return 4 end
            end)
            set(each("Probe")[1], "Probe", "text", table.concat(reachable, ","))
            set(each("Probe")[1], "Probe", "flag", patched)
        end
        "#,
    );
    assert_eq!(world.get(e, probe, "text"), Ok(Value::Str(String::new())), "nothing unsafe is reachable");
    assert_eq!(world.get(e, probe, "flag"), Ok(Value::Bool(false)), "the libraries are read-only");
}

#[test]
fn each_script_has_its_own_globals_and_state_and_they_step_in_load_order() {
    let (mut world, probe, e) = probe();
    let mut host = ScriptHost::new();
    let writer = |text: &str| {
        format!(
            r#"
            secret = "{text}"
            state.name = "{text}"
            function step(dt)
                local e = each("Probe")[1]
                set(e, "Probe", "text", get(e, "Probe", "text") .. state.name .. secret)
            end
            "#
        )
    };
    host.load("a", &writer("a")).unwrap();
    host.load("b", &writer("b")).unwrap();
    host.load("no_step", "local unused = 1").unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.get(e, probe, "text"), Ok(Value::Str("aabb".into())));
}

#[test]
fn entities_are_numbers_that_stay_valid_across_steps_and_go_stale_on_despawn() {
    let (mut world, probe, e) = probe();
    let mut host = ScriptHost::new();
    host.load(
        "test",
        r#"
        function step(dt)
            local probe = each("Probe")[1]
            if not state.child then
                state.child = spawn("Probe")
                set(state.child, "Probe", "text", "child")
                set(probe, "Probe", "flag", type(state.child) == "number" and state.child ~= probe)
            elseif not state.gone then
                set(probe, "Probe", "text", get(state.child, "Probe", "text"))
                state.gone = despawn(state.child)
            else
                local reused = spawn("Probe")
                set(probe, "Probe", "flag", despawn(state.child) or reused == state.child)
                set(probe, "Probe", "count", #each("Probe"))
            end
        end
        "#,
    )
    .unwrap();

    step(&mut host, &mut world).unwrap();
    assert_eq!(world.len(probe), 2);
    assert_eq!(world.get(e, probe, "flag"), Ok(Value::Bool(true)));

    step(&mut host, &mut world).unwrap();
    assert_eq!(world.get(e, probe, "text"), Ok(Value::Str("child".into())), "the handle outlived its step");
    assert_eq!(world.len(probe), 1);

    step(&mut host, &mut world).unwrap();
    assert_eq!(
        world.get(e, probe, "flag"),
        Ok(Value::Bool(false)),
        "a stale number never names the new entity"
    );
    assert_eq!(world.get(e, probe, "count"), Ok(Value::I32(2)));
}

#[test]
fn has_says_whether_an_entity_has_a_component_and_is_false_for_one_that_is_gone() {
    let (mut world, probe, e) = probe();
    world.declare(Schema::new("Other")).unwrap();
    let mut host = ScriptHost::new();
    host.load(
        "test",
        r#"
        function step(dt)
            local probe = each("Probe")[1]
            local child = spawn("Other")
            local seen = { has(probe, "Probe"), has(probe, "Other"), has(child, "Other"), has(child, "Probe") }
            despawn(child)
            seen[5], seen[6] = has(child, "Other"), has(12345, "Probe")
            local text = ""
            for _, yes in ipairs(seen) do text ..= if yes then "y" else "n" end
            set(probe, "Probe", "text", text)
        end
        "#,
    )
    .unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.get(e, probe, "text"), Ok(Value::Str("ynynnn".into())));

    // A component that is not declared is a spelling mistake, and said, not `false`.
    host.reload("test", "function step(dt) has(each(\"Probe\")[1], \"Prob\") end").unwrap();
    let error = step(&mut host, &mut world).unwrap_err().to_string();
    assert!(error.starts_with("E0302 test line 1: no component is named \"Prob\"."), "{error}");
}

#[test]
fn input_is_read_by_action_name_for_each_player() {
    let (mut world, probe, e) = probe();
    let mut map = InputMap::new();
    let (move_x, jump) = (map.declare("move_x"), map.declare("jump"));
    let mut frame = InputFrame::new(2, &map);
    frame.set(PlayerId(1), move_x, -0.5);
    frame.set(PlayerId(1), jump, 1.0);

    let mut host = ScriptHost::new();
    host.load(
        "test",
        r#"
        function step(dt)
            local e = each("Probe")[1]
            set(e, "Probe", "n", input.get("move_x", 1) + input.get("move_x") + dt)
            set(e, "Probe", "flag", input.held("jump", 1) and not input.held("jump"))
            assert(input.person(0) and not input.person(1), "a new frame has one person")
        end
        "#,
    )
    .unwrap();
    host.step(&mut world, &frame, &map, 0.25).unwrap();
    assert_eq!(world.get(e, probe, "n"), Ok(Value::F32(-0.25)));
    assert_eq!(world.get(e, probe, "flag"), Ok(Value::Bool(true)));
}

#[test]
fn scripts_send_and_read_world_events() {
    let (mut world, probe, e) = probe();
    let scored = world.declare_event("scored");
    world.send(scored, Some(e), Some(Value::I32(3)));
    world.send(scored, None, None);

    let mut host = ScriptHost::new();
    host.load(
        "test",
        r#"
        function step(dt)
            local total = 0
            for _, event in events("scored") do
                if event.entity then
                    total += get(event.entity, "Probe", "count") + event.value
                end
            end
            set(each("Probe")[1], "Probe", "count", #events("scored") * 10 + total + #events("unheard"))
            send("done", each("Probe")[1], "ok")
            send("tick")
        end
        "#,
    )
    .unwrap();
    step(&mut host, &mut world).unwrap();

    assert_eq!(world.get(e, probe, "count"), Ok(Value::I32(23)));
    let done = world.declare_event("done");
    let sent: Vec<_> =
        world.events()[2..].iter().map(|ev| (world.event_name(ev.id), ev.entity, &ev.value)).collect();
    assert_eq!(world.events()[2].id, done);
    assert_eq!(sent, [("done", Some(e), &Some(Value::Str("ok".into()))), ("tick", None, &None)]);
}

#[test]
fn seeded_random_repeats_and_stays_in_range() {
    let draw = |seed: u64| {
        let (mut world, probe, e) = probe();
        let mut host = ScriptHost::new();
        world.seed(seed);
        host.load(
            "test",
            r#"
            function step(dt)
                local ok = true
                for _ = 1, 200 do
                    local unit, die, range = math.random(), math.random(6), math.random(-2, 2)
                    ok = ok and unit >= 0 and unit < 1 and die >= 1 and die <= 6 and die % 1 == 0
                    ok = ok and range >= -2 and range <= 2
                end
                local e = each("Probe")[1]
                set(e, "Probe", "flag", ok)
                set(e, "Probe", "n", math.random())
            end
            "#,
        )
        .unwrap();
        step(&mut host, &mut world).unwrap();
        assert_eq!(world.get(e, probe, "flag"), Ok(Value::Bool(true)));
        world.get(e, probe, "n").unwrap()
    };
    assert_eq!(draw(1860), draw(1860));
    assert_ne!(draw(1860), draw(1861));
}

#[test]
fn a_slot_reused_past_what_a_number_holds_is_an_error_not_a_wrong_entity() {
    let (mut world, probe, _) = probe();
    for _ in 0..(1 << 21) {
        let e = world.spawn();
        world.despawn(e);
    }
    let worn = world.spawn();
    world.insert(worn, probe).unwrap();
    assert_eq!(worn.generation(), 1 << 21);

    let mut host = ScriptHost::new();
    host.load("test", "function step(dt)\n  each(\"Probe\")\nend").unwrap();
    let error = step(&mut host, &mut world).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0302", Some(2)));
    assert!(error.to_string().contains("was reused more than 2097152 times"), "{error}");
}

#[test]
fn a_script_that_never_ends_is_stopped_and_the_host_stays_usable() {
    let (mut world, probe, e) = probe();
    let mut host = ScriptHost::new();
    host.load(
        "good",
        "function step(dt) for _, e in each(\"Probe\") do set(e, \"Probe\", \"count\", 7) end end",
    )
    .unwrap();

    // At the top level, so the load is refused and the name stays free.
    let stuck = host.load("stuck", "while true do end").unwrap_err();
    assert_eq!((stuck.code(), stuck.script(), stuck.line()), ("E0305", "stuck", None));
    assert_eq!(
        stuck.to_string(),
        "E0305 stuck: the script did not finish within one step's budget of 1000000 loop turns and function calls, so it was stopped. Look for a loop that never ends, or spread the work over several steps."
    );

    // In a step, in every shape that might dodge it: a plain loop, a loop that swallows
    // errors, and endless recursion through `pcall`.
    let shapes = [
        "function step(dt) while true do end end",
        "function step(dt) while true do pcall(function() while true do end end) end end",
        "local function again() pcall(again) again() end\nfunction step(dt) again() end",
        "function step(dt) pcall(function() while true do end end) end",
    ];
    host.load("stuck", "").unwrap();
    for source in shapes {
        host.reload("stuck", source).unwrap();
        let error = step(&mut host, &mut world).unwrap_err();
        assert!(
            matches!(error, ScriptError::StepBudget { ref script, budget: 1_000_000 } if script == "stuck")
        );
        assert_eq!(world.get(e, probe, "count"), Ok(Value::I32(7)), "the script before it ran: {source}");
        host.reload("stuck", "").unwrap();
        step(&mut host, &mut world).expect("the host steps again once the script is fixed");
    }
}

#[test]
fn the_step_budget_is_per_script_per_step_and_real_work_fits_in_it() {
    let (mut world, probe, e) = probe();
    let mut host = ScriptHost::new();
    // 400,000 loop turns in each of three scripts: more than one budget in total.
    for name in ["a", "b", "c"] {
        let source = "function step(dt)\n local n = 0\n for i = 1, 400000 do n += 1 end\n for _, e in each(\"Probe\") do set(e, \"Probe\", \"count\", get(e, \"Probe\", \"count\") + 1) end\nend";
        host.load(name, source).unwrap();
    }
    for _ in 0..3 {
        step(&mut host, &mut world).unwrap();
    }
    assert_eq!(world.get(e, probe, "count"), Ok(Value::I32(9)));
}

#[test]
fn the_budget_stops_the_same_script_at_the_same_point_every_time() {
    let turns_before_stop = || {
        let (mut world, probe, e) = probe();
        let mut host = ScriptHost::new();
        let source = "function step(dt)\n local e = each(\"Probe\")[1]\n local n = 0\n while true do n += 1 set(e, \"Probe\", \"n\", n) end\nend";
        host.load("stuck", source).unwrap();
        assert_eq!(step(&mut host, &mut world).unwrap_err().code(), "E0305");
        world.get(e, probe, "n").unwrap()
    };
    let first = turns_before_stop();
    assert!(matches!(first, Value::F32(n) if n > 100_000.0), "{first:?}");
    assert_eq!(turns_before_stop(), first);
}

#[test]
fn a_script_that_allocates_without_bound_is_refused_and_the_host_stays_usable() {
    let (mut world, probe, e) = probe();
    let mut host = ScriptHost::new();
    // Doubles a string until the limit: few loop turns, so only the memory limit can stop it.
    host.load(
        "greedy",
        "function step(dt)\n local s = string.rep(\"x\", 1024)\n while true do s = s .. s end\nend",
    )
    .unwrap();
    let error = step(&mut host, &mut world).unwrap_err();
    assert_eq!((error.code(), error.script(), error.line()), ("E0306", "greedy", None));
    assert_eq!(
        error.to_string(),
        "E0306 greedy: the scripts asked for more than the 64 MiB of memory they may hold together, so the allocation was refused. Look for a table or string that grows every step."
    );
    assert_eq!(step(&mut host, &mut world).unwrap_err().code(), "E0306", "and again on the next step");

    // Many small allocations kept alive in `state` hit the same limit.
    host.reload(
        "greedy",
        "state.kept = {}\nfunction step(dt)\n while true do table.insert(state.kept, {1, 2, 3, 4}) end\nend",
    )
    .unwrap();
    let error = step(&mut host, &mut world).unwrap_err();
    assert!(matches!(error.code(), "E0305" | "E0306"), "{error}");

    // Letting go of the memory makes room again.
    host.reload("greedy", "state.kept = nil\nfunction step(dt) for _, e in each(\"Probe\") do set(e, \"Probe\", \"text\", string.rep(\"ok\", 3)) end end")
        .unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.get(e, probe, "text"), Ok(Value::Str("okokok".into())));
}

#[test]
fn world_errors_are_worded_for_a_script_author() {
    let message_of = |call: &str| {
        let (mut world, _, _) = probe();
        world.declare(Schema::new("Other")).unwrap();
        let mut host = ScriptHost::new();
        host.load("test", &format!("function step(dt)\n  {call}\nend")).unwrap();
        step(&mut host, &mut world).unwrap_err().to_string()
    };
    assert_eq!(
        message_of("get(12345, \"Probe\", \"n\")"),
        "E0302 test line 2: E0002: this entity no longer exists. It was despawned, or the number did not come from `each` or `spawn`. Forget an entity when you despawn it. See `frost reference despawn`."
    );
    assert_eq!(
        message_of("get(each(\"Probe\")[1], \"Other\", \"n\")"),
        "E0302 test line 2: E0003: the entity has no \"Other\" component. Ask first with `has(entity, \"Other\")`, or find entities that have it with `each(...)`. See `frost reference has`."
    );
    assert_eq!(
        message_of("get(each(\"Probe\")[1], \"Probe\", \"speed\")"),
        "E0302 test line 2: E0004: component \"Probe\" has no field \"speed\". Its fields: n, count, flag, text. See `frost reference get`."
    );
    for call in ["get(12345, \"Probe\", \"n\")", "get(each(\"Probe\")[1], \"Other\", \"n\")"] {
        assert!(!message_of(call).contains("World::"), "no Rust names reach a script author");
    }
}

/// The `state` a script left in the world, written the way a test wants to compare it.
fn kept(world: &World, script: &str) -> String {
    fn show(data: &frost_core::Data) -> String {
        match data {
            frost_core::Data::Bool(value) => value.to_string(),
            frost_core::Data::Number(value) => value.to_string(),
            frost_core::Data::Text(value) => format!("{value:?}"),
            frost_core::Data::Numbers(_) => format!("{:?}", data.text().unwrap_or_default()),
            frost_core::Data::Table(entries) => {
                let entries: Vec<String> = entries
                    .iter()
                    .map(|(key, value)| match key {
                        frost_core::DataKey::Number(key) => format!("[{key}]={}", show(value)),
                        frost_core::DataKey::Text(key) => format!("{key}={}", show(value)),
                    })
                    .collect();
                format!("{{{}}}", entries.join(","))
            }
        }
    }
    world.state(script).map_or("nothing".to_owned(), show)
}

#[test]
fn state_lives_in_the_world_so_the_checksum_covers_it_and_a_rollback_restores_it() {
    let (mut world, probe, e) = probe();
    let mut host = ScriptHost::new();
    host.load(
        "test",
        r#"
        state.steps = 0
        state.seen = { "first", last = { deep = true } }
        function step(dt)
            state.steps += 1
            state.seen[state.steps + 1] = state.steps * 0.5
            set(each("Probe")[1], "Probe", "count", state.steps)
        end
        "#,
    )
    .unwrap();
    assert_eq!(kept(&world, "test"), "nothing", "loading does not touch a world");
    host.keep(&mut world).unwrap();
    assert_eq!(kept(&world, "test"), "{seen={[1]=\"first\",last={deep=true}},steps=0}");

    step(&mut host, &mut world).unwrap();
    assert_eq!(kept(&world, "test"), "{seen={[1]=\"first\",[2]=0.5,last={deep=true}},steps=1}");
    let (snapshot, at_one) = (world.clone(), world.checksum());

    step(&mut host, &mut world).unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.get(e, probe, "count"), Ok(Value::I32(3)));
    let at_three = world.checksum();

    // Rolling back is assigning the snapshot: the script goes on from step 1, not from 3.
    world = snapshot;
    assert_eq!(world.checksum(), at_one);
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.get(e, probe, "count"), Ok(Value::I32(2)), "state.steps came back with the world");
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.checksum(), at_three, "the replayed steps end where the first run did");

    // Two worlds that differ only in what a script remembers are different worlds.
    let mut other = world.clone();
    other.set_state("test", frost_core::Data::empty());
    assert_ne!(other.checksum(), world.checksum());
}

#[test]
fn state_that_cannot_be_stored_is_an_error_that_says_where_it_is() {
    let refused = |put: &str| {
        let (mut world, _, _) = probe();
        let mut host = ScriptHost::new();
        host.load("test", &format!("state.ok = 1\nfunction step(dt)\n  {put}\nend")).unwrap();
        host.keep(&mut world).unwrap();
        let error = step(&mut host, &mut world).unwrap_err();
        assert_eq!((error.code(), error.script(), error.line()), ("E0307", "test", None), "{error}");
        assert_eq!(kept(&world, "test"), "{ok=1}", "the world keeps the last state that could be stored");
        error.to_string()
    };
    assert_eq!(
        refused("state.think = function() end"),
        "E0307 test: `state.think` is a function, so it cannot be kept. `state` is saved with the world, so it holds numbers, strings, true or false, and tables of those. Keep anything else in a `local`, and rebuild it from `state` when it is needed. See `frost reference state`."
    );
    assert!(refused("state.foes = { { ai = coroutine.create(print) } }")
        .starts_with("E0307 test: `state.foes[1].ai` is a thread"));
    assert!(refused("state.at = vector.create(1, 2, 3)").starts_with("E0307 test: `state.at` is a vector"));
    assert!(refused("state.bytes = buffer.create(4)").starts_with("E0307 test: `state.bytes` is a buffer"));
    assert!(refused("state.loop = {}\n  state.loop.again = state.loop")
        .contains("is nested more than 32 tables deep, or holds itself"));
    assert!(refused("state.tagged = setmetatable({}, {})")
        .starts_with("E0307 test: `state.tagged` has a metatable"));
    assert!(
        refused("state.map = { [true] = 1 }").starts_with("E0307 test: `state.map` has a boolean as a key")
    );
    assert!(refused("state.raw = \"\\xff\"")
        .starts_with("E0307 test: `state.raw` is a string but not UTF-8 text"));

    // The same at load time, through `keep`; and a fixed script goes on.
    let (mut world, probe, e) = probe();
    let mut host = ScriptHost::new();
    host.load(
        "test",
        "state.f = print\nfunction step(dt)\n  set(each(\"Probe\")[1], \"Probe\", \"count\", 5)\nend",
    )
    .unwrap();
    assert_eq!(host.keep(&mut world).unwrap_err().code(), "E0307");
    host.reload(
        "test",
        "state.f = nil\nfunction step(dt)\n  set(each(\"Probe\")[1], \"Probe\", \"count\", 5)\nend",
    )
    .unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.get(e, probe, "count"), Ok(Value::I32(5)));
    assert_eq!(kept(&world, "test"), "{}");
}

#[test]
fn a_reload_that_fails_puts_state_back() {
    let (mut world, _, _) = probe();
    let mut host = ScriptHost::new();
    host.load("test", "state.lives = 3\nfunction step(dt) end").unwrap();
    step(&mut host, &mut world).unwrap();
    host.reload("test", "state.lives = 99\nstate.extra = {}\nerror(\"not ready\")").unwrap_err();
    step(&mut host, &mut world).unwrap();
    assert_eq!(kept(&world, "test"), "{lives=3}");
}

#[test]
fn find_gives_the_entity_a_scene_named_or_nil() {
    let (mut world, probe, e) = probe();
    let gone = world.spawn();
    let mut host = ScriptHost::new();
    world.name(e, "probe").unwrap();
    world.name(gone, "gone").unwrap();
    world.despawn(gone);
    host.load(
        "test",
        r#"
        function step(dt)
            local found = find("probe")
            set(found, "Probe", "flag", found == each("Probe")[1])
            set(found, "Probe", "text", tostring(find("nobody")) .. " " .. tostring(find("gone")))
        end
        "#,
    )
    .unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.get(e, probe, "flag"), Ok(Value::Bool(true)));
    assert_eq!(world.get(e, probe, "text"), Ok(Value::Str("nil nil".into())));
}

#[test]
fn a_script_with_no_step_function_loads_with_a_warning() {
    let mut host = ScriptHost::new();
    host.load("rules.luau", "function step(dt) end").unwrap();
    assert_eq!(host.warnings(), [] as [String; 0]);
    host.load("typo.luau", "function Step(dt) end").unwrap();
    host.load("hidden.luau", "local function step(dt) end").unwrap();
    let warnings = host.warnings();
    assert_eq!(warnings.len(), 2);
    assert!(
        warnings[0].starts_with("W0308 typo.luau: the script defines no `step` function"),
        "{warnings:?}"
    );
    assert!(warnings[1].starts_with("W0308 hidden.luau: "));
    host.reload("typo.luau", "function step(dt) end").unwrap();
    assert_eq!(host.warnings().len(), 1, "a reload that adds `step` clears the warning");
}

#[test]
fn print_takes_any_values_and_does_not_fail() {
    // It writes to standard error; that the line is not on standard output is checked
    // where it matters, on `frost serve` (crates/frost_cli/tests/serve.rs).
    run_once("function step(dt)\n  print(\"at\", 1.5, true, nil, {})\n  print()\nend");
}

#[test]
fn a_library_is_run_for_each_script_that_takes_it_in_and_shares_nothing() {
    let mut host = ScriptHost::new();
    let mut world = World::new();
    let counter = world.declare(Schema::new("Counter").field("n", Value::I32(0))).unwrap();
    let entity = world.spawn();
    world.insert(entity, counter).unwrap();
    host.add_library("lib/math2.luau", "return { double = function(x) return x * 2 end }").unwrap();
    let kit = r#"
local math2 = library("lib/math2.luau")
local calls = 0
local kit = {}
function kit.bump(e, by)
    calls += 1
    set(e, "Counter", "n", get(e, "Counter", "n") + math2.double(by))
    return calls
end
return kit
"#;
    host.add_library("kit.luau", kit).unwrap();
    let user = r#"
local kit = library("kit.luau")
function step(dt)
    state.calls = kit.bump(each("Counter")[1], 1)
end
"#;
    host.load("a", user).unwrap();
    host.load("b", user).unwrap();
    let map = InputMap::new();
    for _ in 0..3 {
        host.step(&mut world, &InputFrame::new(1, &map), &map, 1.0 / 60.0).unwrap();
    }
    assert_eq!(world.get(entity, counter, "n"), Ok(Value::I32(12)), "two scripts, three steps, two each");
    // Each script counted its own calls: the library's local is not shared.
    let calls = |script: &str| format!("{:?}", world.state(script).unwrap());
    assert_eq!(calls("a"), calls("b"));
    assert!(calls("a").contains('3'), "{}", calls("a"));
}

#[test]
fn a_library_that_is_wrong_or_missing_says_which_and_where() {
    let mut host = ScriptHost::new();
    let broken = host.add_library("bad.luau", "return {\n  oops = ,\n}").unwrap_err();
    assert_eq!((broken.code(), broken.script(), broken.line()), ("E0301", "bad.luau", Some(2)));

    let missing = host.load("game", "local kit = library(\"kit.luau\")").unwrap_err();
    assert_eq!(
        missing.to_string(),
        "E0302 game line 1: there is no library named \"kit.luau\". The project's libraries: none. A library is a Luau file the project file lists under `libraries`, named by the path written there, or from the folder of the file that takes it in with `./` or `../`. See `frost reference library`."
    );

    host.add_library("kit.luau", "local kit = {}\nfunction kit.fail()\n  error(\"no\")\nend\nreturn kit")
        .unwrap();
    host.load("game", "local kit = library(\"kit.luau\")\nfunction step(dt) kit.fail() end").unwrap();
    let mut world = World::new();
    let map = InputMap::new();
    let failed = host.step(&mut world, &InputFrame::new(1, &map), &map, 0.1).unwrap_err();
    assert_eq!((failed.code(), failed.script()), ("E0302", "game"));
    assert!(failed.to_string().contains("kit.luau:3: no"), "{failed}");
    // No file is read: a path that is not a library is just a name that is not known.
    let outside = host.load("other", "library(\"/etc/passwd\")").unwrap_err();
    assert!(outside.to_string().contains("there is no library named \"/etc/passwd\""), "{outside}");
}

#[test]
fn spawn_takes_values_and_a_mistake_in_them_spawns_nothing() {
    let (mut world, probe, _) = probe();
    let tag = world.declare(Schema::new("Tag")).unwrap();
    let mut host = ScriptHost::new();
    host.load(
        "test",
        r#"
        function step(dt)
            state.made = spawn("Tag", { Probe = { n = 2.5, count = 7, flag = true, text = "made" } })
        end
        "#,
    )
    .unwrap();
    step(&mut host, &mut world).unwrap();
    let made = world.query(&[tag, probe]).next().expect("one entity with both components");
    let fields = ["n", "count", "flag", "text"].map(|field| world.get(made, probe, field).unwrap());
    assert_eq!(fields, [Value::F32(2.5), Value::I32(7), Value::Bool(true), Value::Str("made".into())]);

    // A wrong value, an unknown field and a wrong shape each say so, and leave nothing.
    let before = (world.len(probe), world.len(tag));
    for (call, says) in [
        (r#"spawn("Tag", { Probe = { count = 1.5 } })"#, "field \"Probe.count\" holds a whole number"),
        (r#"spawn("Tag", { Probe = { speed = 1 } })"#, "component \"Probe\" has no field \"speed\""),
        (r#"spawn({ Prob = {} })"#, "no component is named \"Prob\""),
        (r#"spawn("Tag", { Probe = 3 })"#, "`spawn` takes component names and tables of values"),
        (r#"spawn(4)"#, "`spawn` takes component names and tables of values"),
    ] {
        host.reload("test", &format!("function step(dt) {call} end")).unwrap();
        let error = step(&mut host, &mut world).unwrap_err().to_string();
        assert!(error.contains(says), "{call}: {error}");
        assert_eq!((world.len(probe), world.len(tag)), before, "{call} left an entity behind");
    }
}

#[test]
fn a_spawned_entity_can_be_named_and_found_and_a_taken_name_is_refused() {
    let (mut world, probe, _) = probe();
    let mut host = ScriptHost::new();
    host.load(
        "test",
        r#"
        function step(dt)
            if not find("boss") then
                local boss = spawn({ name = "boss", Probe = { count = 3 } })
                assert(find("boss") == boss)
            else
                spawn("Probe", { name = "boss" })
            end
        end
        "#,
    )
    .unwrap();
    step(&mut host, &mut world).unwrap();
    let boss = world.named("boss").expect("the name is in the world");
    assert_eq!(world.get(boss, probe, "count"), Ok(Value::I32(3)));
    let error = step(&mut host, &mut world).unwrap_err().to_string();
    assert!(error.contains("E0006: another entity is already named \"boss\"."), "{error}");
    assert_eq!(world.len(probe), 2, "and the second was not spawned");
    // Despawned, the name is free again.
    world.despawn(boss);
    step(&mut host, &mut world).unwrap();
    assert!(world.named("boss").is_some_and(|again| again != boss));
}

#[test]
fn on_restore_is_called_before_a_script_next_runs_after_the_game_was_put_back() {
    let (mut world, probe, e) = probe();
    let mut host = ScriptHost::new();
    // A cache of `state` in a local, rebuilt in on_restore; `restores` counts the calls.
    host.load(
        "cached",
        r#"
        local doubled = nil
        local restores = 0
        function on_restore()
            doubled = nil
            restores += 1
        end
        function step(dt)
            state.steps = (state.steps or 0) + 1
            doubled = doubled or { steps = state.steps }
            doubled.steps = state.steps * 2
            set(each("Probe")[1], "Probe", "count", restores * 1000 + doubled.steps)
        end
        "#,
    )
    .unwrap();
    step(&mut host, &mut world).unwrap();
    let snapshot = world.clone();
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.get(e, probe, "count"), Ok(Value::I32(4)), "no call while nothing was put back");

    // A rollback: the world assigned back, then the host told, as a session does.
    world = snapshot.clone();
    host.put_back(&world, "");
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.get(e, probe, "count"), Ok(Value::I32(1004)), "called once, before the step");
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.get(e, probe, "count"), Ok(Value::I32(1006)), "and only once");
    // A world put back that a host is not told of: the state it finds is not its own.
    world = snapshot;
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.get(e, probe, "count"), Ok(Value::I32(2004)));

    // A reload whose top level fails puts `state` back too: the old code's cache is rebuilt.
    host.reload("cached", "state.steps = 99\nerror(\"not ready\")").unwrap_err();
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.get(e, probe, "count"), Ok(Value::I32(3006)));
}

#[test]
fn keeps_things_says_which_kept_numbers_are_things_and_only_at_the_top_level() {
    let mut host = ScriptHost::new();
    host.load("kept", "keeps_things { \"bits.*.e\", \"hero\" }\nfunction step(dt) end\n").unwrap();
    assert_eq!(host.kinds("kept"), [("bits.*.e", "thing"), ("hero", "thing")]);
    assert_eq!(host.kinds("other"), [], "a script not loaded keeps none");
    // A reload says it again: what the new code says.
    host.reload("kept", "keeps_things { \"boss\" }\nfunction step(dt) end\n").unwrap();
    assert_eq!(host.kinds("kept"), [("boss", "thing")]);
    // Not a list of paths, or not at the top level: an error that says so.
    let mut other = ScriptHost::new();
    let bad = other.load("bad", "keeps_things { 3 }\n").unwrap_err().to_string();
    assert!(bad.contains("keeps_things"), "{bad}");
    let (mut world, _, _) = probe();
    let mut late = ScriptHost::new();
    late.load("late", "function step(dt) keeps_things { \"x\" } end\n").unwrap();
    let said = step(&mut late, &mut world).unwrap_err().to_string();
    assert!(said.contains("keeps_things") && said.contains("top level"), "{said}");
}
