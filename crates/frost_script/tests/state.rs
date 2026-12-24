//! A script's `state` through rollbacks: what is shared between two moments and what is
//! written where it differs must not be seen by a script or by the world.

use frost_core::{Data, DataKey, Entries, InputFrame, InputMap, World};
use frost_script::ScriptHost;

fn step(host: &mut ScriptHost, world: &mut World) {
    let map = InputMap::new();
    host.step(world, &InputFrame::new(1, &map), &map, 0.5).unwrap();
}

/// A host that ran `script`'s first step, and the world after it.
fn begun(script: &str) -> (ScriptHost, World) {
    let (mut host, mut world) = (ScriptHost::new(), World::new());
    host.load("test", script).unwrap();
    step(&mut host, &mut world);
    (host, world)
}

fn put_back(host: &mut ScriptHost, world: &mut World, to: &World) {
    world.clone_from(to);
    host.put_back(world, "");
}

fn entries(world: &World) -> &Entries {
    let Some(Data::Table(entries)) = world.state("test") else { panic!("no state") };
    entries
}

/// A value in `state` by its path, `a.n`.
fn at<'a>(world: &'a World, path: &str) -> Option<&'a Data> {
    let (mut entries, mut found) = (entries(world), None);
    for name in path.split('.') {
        found =
            entries.iter().find(|(key, _)| matches!(key, DataKey::Text(key) if key == name)).map(|(_, v)| v);
        match found {
            Some(Data::Table(inside)) => entries = inside,
            _ => continue,
        }
    }
    found
}

fn number(world: &World, path: &str) -> Option<f64> {
    match at(world, path) {
        Some(Data::Number(number)) => Some(*number),
        _ => None,
    }
}

#[test]
fn what_a_step_leaves_alone_is_the_memory_it_was() {
    let (mut host, mut world) = begun(
        "state = state\nfunction step()\n  state.n = (state.n or 0) + 1\n  state.still = state.still or { a = { 1, 2 }, b = 'x' }\n  state.moves = state.moves or { deep = { 5 }, x = 0 }\n  state.moves.x += 1\nend",
    );
    let shared = |one: &World, other: &World, path: &str| match (at(one, path), at(other, path)) {
        (Some(Data::Table(one)), Some(Data::Table(other))) => one.shared_with(other),
        other => panic!("{path}: {other:?}"),
    };
    for _ in 0..3 {
        let before = world.clone();
        step(&mut host, &mut world);
        assert!(shared(&before, &world, "still") && shared(&before, &world, "moves.deep"));
        assert!(!shared(&before, &world, "moves"), "it changed");
        // And after a rollback, which reads the tables in the order they are walked in still.
        put_back(&mut host, &mut world, &before);
        step(&mut host, &mut world);
        assert!(shared(&before, &world, "still") && shared(&before, &world, "moves.deep"));
    }
}

/// A `local` keyed by a table of `state` finds nothing once the game was put back: its
/// tables are new ones. A machine that guessed wrong would else go on from what the guess
/// left there.
#[test]
fn a_cache_keyed_by_a_kept_table_is_lost_when_the_game_is_put_back() {
    let (mut host, mut world) = begun(
        "local first = {}\nfunction step()\n  state.n = (state.n or 0) + 1\n  state.box = state.box or { inner = {} }\n  for _, box in { state.box, state.box.inner } do\n    first[box] = first[box] or state.n\n  end\n  state.outer, state.inner = first[state.box], first[state.box.inner]\nend",
    );
    let kept = world.clone();
    step(&mut host, &mut world);
    step(&mut host, &mut world);
    assert_eq!((number(&world, "outer"), number(&world, "inner")), (Some(1.0), Some(1.0)));
    put_back(&mut host, &mut world, &kept);
    step(&mut host, &mut world);
    assert_eq!((number(&world, "outer"), number(&world, "inner")), (Some(2.0), Some(2.0)));
}

#[test]
fn two_names_for_one_table_are_one_until_the_game_is_put_back() {
    let (mut host, mut world) = begun(
        "function step()\n  if not state.a then\n    state.a = { n = 0 }\n    state.b = state.a\n  end\n  state.a.n += 1\nend",
    );
    let both = |world: &World| (number(world, "a.n"), number(world, "b.n"));
    let kept = world.clone();
    step(&mut host, &mut world);
    assert_eq!(both(&world), (Some(2.0), Some(2.0)));
    put_back(&mut host, &mut world, &kept);
    step(&mut host, &mut world);
    assert_eq!(both(&world), (Some(2.0), Some(1.0)), "stored once per path, they are two tables now");
}

#[test]
fn a_table_moved_or_made_again_in_a_step_is_kept_as_it_stands_after_it() {
    // Each step moves the table to the other name and writes to it there.
    let (mut host, mut world) = begun(
        "function step()\n  if not (state.a or state.b) then state.b = { n = 0, in_it = { 1 } } end\n  state.a, state.b = state.b, state.a\n  local it = state.a or state.b\n  it.n += 1\nend",
    );
    let first = world.clone();
    for turn in 2..6 {
        step(&mut host, &mut world);
        let (here, gone) = if turn % 2 == 0 { ("b", "a") } else { ("a", "b") };
        assert_eq!(number(&world, &format!("{here}.n")), Some(f64::from(turn)));
        assert!(at(&world, gone).is_none(), "{:?}", entries(&world));
    }
    let far = world.clone();
    put_back(&mut host, &mut world, &first);
    (0..4).for_each(|_| step(&mut host, &mut world));
    assert_eq!(world.checksum(), far.checksum());

    // Taken out and put in again: the same content, then other content, then another kind.
    let (mut host, mut world) = begun(
        "function step()\n  state.n = (state.n or 0) + 1\n  state.it = nil\n  if state.n == 4 then state.it = 'text' else state.it = { v = state.n // 2, w = {} } end\nend",
    );
    let mut said = Vec::new();
    for _ in 0..5 {
        step(&mut host, &mut world);
        said.push(format!("{:?}", at(&world, "it")));
    }
    let table = |v: u8| format!("Some(Table([(Text(\"v\"), Number({v}.0)), (Text(\"w\"), Table([]))]))");
    assert_eq!(said, [table(1), table(1), "Some(Text(\"text\"))".to_owned(), table(2), table(3)]);
}

/// Thousands of changes of every kind, with rollbacks between them, against a host made
/// new for every step, which reads its `state` whole from the world and stores it whole.
#[test]
fn any_changes_and_rollbacks_come_to_what_a_host_that_knows_nothing_comes_to() {
    let script = r#"
        -- A generator of its own, so the steps are the same in both hosts.
        local function pick(n)
            state.seed = (state.seed * 16807) % 2147483647
            return state.seed % n
        end
        local names = { "a", "b", "c", "it", "long name" }
        local function key()
            local at = pick(9)
            return if at < 5 then names[at + 1] elseif at < 8 then at - 4 else 2.5
        end
        local function value(deep)
            local kind = pick(if deep > 3 then 5 else 8)
            if kind == 0 then return pick(3) end
            if kind == 1 then return pick(2) == 0 end
            if kind == 2 then return "text " .. pick(2) end
            if kind == 3 then return 0 / 0 end
            if kind == 4 then return -0.0 end
            local made = {}
            for _ = 1, pick(5) do made[key()] = value(deep + 1) end
            return made
        end
        function step()
            state.seed = state.seed or 7
            state.root = state.root or {}
            for _ = 1, pick(6) do
                local at = state.root
                while pick(3) > 0 do
                    local down = at[key()]
                    if type(down) ~= "table" then break end
                    at = down
                end
                local kind = pick(4)
                if kind == 0 then
                    at[key()] = nil
                elseif kind == 1 then
                    local from, to = key(), key()
                    at[to], at[from] = at[from], nil
                else
                    at[key()] = value(0)
                end
            end
        end
    "#;
    let (mut host, mut world) = begun(script);
    let mut kept = vec![world.clone()];
    let (mut turn, mut most) = (1u64, 0);
    for _ in 0..4000 {
        turn = turn * 16807 % 2_147_483_647;
        if turn % 5 == 0 {
            let back = &kept[(turn / 5) as usize % kept.len()];
            put_back(&mut host, &mut world, back);
        }
        let mut alone = world.clone();
        let mut fresh = ScriptHost::new();
        fresh.load("test", script).unwrap();
        step(&mut fresh, &mut alone);
        step(&mut host, &mut world);
        assert_eq!(world.state("test"), alone.state("test"));
        assert_eq!(world.checksum(), alone.checksum());
        most = most.max(format!("{:?}", entries(&world)).len());
        kept.push(world.clone());
        if kept.len() > 8 {
            kept.remove(0);
        }
    }
    assert!(most > 1000, "the state was never large: {most}");
}
