//! Access costs are printed, never timing-gated. Run with `--nocapture --test-threads=1`.
use std::hint::black_box;
use std::time::Instant;

use frost_core::{InputFrame, InputMap, Schema, Value, World};
use frost_script::ScriptHost;

fn world() -> World {
    let mut world = World::new();
    let part = world.declare(Schema::new("Point").field("x", Value::F32(1.0))).unwrap();
    for _ in 0..5000 {
        let e = world.spawn();
        world.insert(e, part).unwrap();
    }
    world
}

fn measure(label: &str, mut run: impl FnMut()) {
    for _ in 0..5 {
        run();
    }
    let start = Instant::now();
    for _ in 0..40 {
        run();
    }
    println!("{label}: {:.3} ms/step (5000 entities)", start.elapsed().as_secs_f64() * 1000.0 / 40.0);
}

#[test]
fn access_costs() {
    for (label, body) in [
        ("Luau arithmetic", "local n = 0 for i=1,5000 do n += i end"),
        ("boundary frame.size", "for i=1,5000 do frame.size() end"),
        ("has unhanded ID/error path", "for i=1,5000 do has(0, 'Point') end"),
        ("has live IDs", "for _,e in each('Point') do has(e,'Point') end"),
        ("each snapshot", "local ids = each('Point')"),
        ("scalar read", "for _,e in each('Point') do local x = get(e,'Point','x') end"),
        ("scalar write", "for _,e in each('Point') do set(e,'Point','x',1) end"),
        ("column move", "local ids,xs=each('Point',{'Point.x'}) for i=1,#ids do local at=(i-1)*8 buffer.writef64(xs,at,buffer.readf64(xs,at)+1) end set(ids,'Point','x',xs)"),
        ("scalar move", "for _,e in each('Point') do set(e,'Point','x',get(e,'Point','x')+1) end"),
    ] {
        let mut world = world();
        let mut host = ScriptHost::new();
        host.load("access", &format!("function step(dt) {body} end")).unwrap();
        let map = InputMap::new();
        let frame = InputFrame::new(1, &map);
        measure(label, || host.step(&mut world, &frame, &map, 1.0/60.0).unwrap());
    }
    let mut world = world();
    let part = world.component("Point").unwrap();
    let field = world.field(part, "x").unwrap();
    let ids: Vec<_> = world.query(&[part]).collect();
    measure("Rust named read", || {
        for &e in &ids {
            black_box(world.get(e, part, "x").unwrap());
        }
    });
    measure("Rust handle read/value", || {
        for &e in &ids {
            black_box(world.value(e, field).unwrap());
        }
    });
    measure("Rust handle put/tracking off", || {
        for &e in &ids {
            assert!(world.put(e, field, &Value::F32(1.0)));
        }
    });
    measure("Rust column write/stamps", || {
        for x in world.column_f32_mut(part, "x").unwrap() {
            *x = black_box(1.0);
        }
    });
    measure("checksum", || {
        black_box(world.checksum());
    });
    world.track(true);
    measure("Rust handle put/tracking on", || {
        for &e in &ids {
            assert!(world.put(e, field, &Value::F32(1.0)));
        }
    });
}

#[test]
fn argument_conversion_costs() {
    use mlua::{Either, FromLua, Lua, LuaString, Table, Value as LuaValue};
    let lua = Lua::new();
    let scalar = lua.create_function(|_, (e, _c, _f): (f64, LuaString, LuaString)| Ok(e)).unwrap();
    let either = lua
        .create_function(|_, (e, _c, _f): (Either<f64, Table>, LuaString, LuaString)| match e {
            Either::Left(e) => Ok(e),
            Either::Right(_) => Ok(0.0),
        })
        .unwrap();
    let value = lua
        .create_function(|lua, (e, _c, _f): (LuaValue, LuaString, LuaString)| match e {
            LuaValue::Table(_) => Ok(0.0),
            e => f64::from_lua(e, lua),
        })
        .unwrap();
    for (label, f) in [("boundary f64", scalar), ("boundary Either", either), ("boundary Value", value)] {
        lua.globals().set("get", f).unwrap();
        let run = lua.load("for i=1,5000 do get(i,'Point','x') end").into_function().unwrap();
        measure(label, || run.call::<()>(()).unwrap());
    }
}
