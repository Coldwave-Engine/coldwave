//! `physics.ray`, `physics.cast` and `physics.overlap`: what a script asks about where
//! things are; `physics.ground`, `physics.mass`, `physics.wheels` and `physics.joint`: what it asks about
//! one entity; and
//! `physics.impulse` and `physics.force`: how it pushes a body. The host does not know
//! what answers: the game hands it a [`frost_core::Queries`]. `physics.pause` holds the
//! simulation by a flag kept in the world, which the physics reads. A push is a change to the
//! body's own `Body` fields, made here, so it is recorded like any other.

use std::cell::RefCell;
use std::rc::Rc;

use frost_core::{Data, Queries, Value, PHYSICS_PAUSED};
use mlua::{Lua, Result, Table, Value as LuaValue};

use crate::api::{number, Context};

/// Every layer.
const ALL: u32 = 0xffff;

fn finite(call: &str, what: &str, written: &LuaValue) -> Result<f32> {
    match number(written) {
        Some(given) if given.is_finite() => Ok(given as f32),
        _ => Err(mlua::Error::runtime(format!("`{call}` needs {what} to be a number."))),
    }
}

/// The layers a question looks at: left out, all sixteen.
fn layers(call: &str, written: &LuaValue) -> Result<u32> {
    match (written, number(written)) {
        (LuaValue::Nil, _) => Ok(ALL),
        (_, Some(given)) if given.fract() == 0.0 && (0.0..=f64::from(ALL)).contains(&given) => {
            Ok(given as u32)
        }
        _ => Err(mlua::Error::runtime(format!(
            "`{call}` needs its mask to be a whole number from 0 to {ALL}: one bit for each layer to look at, layer 1 being 1, layer 2 being 2, layer 3 being 4. Leave it out to look at every layer."
        ))),
    }
}

fn asked(context: &Rc<RefCell<Context>>, call: &str) -> Result<Rc<dyn Queries>> {
    context.borrow().queries.clone().ok_or_else(|| {
        mlua::Error::runtime(format!("`{call}` needs physics, and this game has none: no scene of it gives an entity a physics component and its project file has no `[physics]` table. Add `[physics]` to the project file (an empty table will do)."))
    })
}

type Six = (LuaValue, LuaValue, LuaValue, LuaValue, LuaValue, LuaValue, LuaValue, LuaValue);

/// Whether the game is 3D: its `Transform` has a `z`. Then `physics.ray` takes x, y and
/// z at each end.
fn spatial(ctx: &Rc<RefCell<Context>>) -> bool {
    let ctx = ctx.borrow();
    let Ok(world) = ctx.world() else { return false };
    world.component("Transform").and_then(|transform| world.field(transform, "z")).is_some()
}

/// A 3D question given fewer numbers than a 3D game's form takes: most likely 2D's form.
fn counted(call: &str, given: usize, least: usize, form: &str) -> Result<()> {
    match given < least {
        true => Err(mlua::Error::runtime(format!(
            "`{call}` in a 3D game takes `{call}({form})`: {given} were given, which is 2D's form or less."
        ))),
        false => Ok(()),
    }
}

/// A 3D cast's or overlap's arguments with a shape word first (`"sphere"`, `"capsule"`,
/// `"box"`): the shape, and the arguments as the box's form takes them, a sphere's `w`
/// standing for its `h` and `d` too and a capsule's for its `d`. Without a word, a box.
fn shaped(
    call: &str,
    given: mlua::Variadic<LuaValue>,
    spatial: bool,
) -> Result<(frost_core::Probe3d, Vec<LuaValue>)> {
    let mut given: Vec<LuaValue> = given.into_iter().collect();
    let Some(LuaValue::String(word)) = given.first() else {
        return Ok((frost_core::Probe3d::Box, given));
    };
    let word = word.to_string_lossy();
    let Some(shape) = frost_core::Probe3d::named(&word) else {
        return Err(mlua::Error::runtime(format!(
            "`{call}` takes a shape first, \"box\", \"sphere\" or \"capsule\", or none for a box: \"{word}\" is none of them."
        )));
    };
    if !spatial {
        return Err(mlua::Error::runtime(format!(
            "`{call}` takes a shape only in a 3D game: in 2D it asks about a box, `{call}(x, y, w, h, ...)`."
        )));
    }
    given.remove(0);
    // w is the fourth number: the sizes the shape does not take are copies of it.
    let w = given.get(3).cloned().unwrap_or(LuaValue::Nil);
    match shape {
        frost_core::Probe3d::Sphere => {
            given.insert(4.min(given.len()), w.clone());
            given.insert(5.min(given.len()), w);
        }
        frost_core::Probe3d::Capsule => given.insert(5.min(given.len()), w),
        frost_core::Probe3d::Box => {}
    }
    Ok((shape, given))
}

/// The form of a 3D cast or overlap with each shape, for an error: `after` is what follows
/// the sizes.
fn forms(call: &str, after: &str) -> String {
    format!(
        "x, y, z, w, h, d, {after})` for a box, `{call}(\"sphere\", x, y, z, w, {after})` or `{call}(\"capsule\", x, y, z, w, h, {after}"
    )
}

/// What a ray met in a 3D game, as a script reads it: as [`met`], with `z` and `nz`.
fn met3d(lua: &Lua, ctx: &Rc<RefCell<Context>>, hit: Option<frost_core::RayHit3d>) -> Result<LuaValue> {
    let mut ctx = ctx.borrow_mut();
    let Some(hit) = hit.filter(|hit| ctx.world().is_ok_and(|world| world.is_alive(hit.entity))) else {
        return Ok(LuaValue::Nil);
    };
    let row = lua.create_table()?;
    row.raw_set("entity", ctx.number(hit.entity)?)?;
    for (name, value) in ["x", "y", "z"].into_iter().zip(hit.at) {
        row.raw_set(name, value)?;
    }
    for (name, value) in ["nx", "ny", "nz"].into_iter().zip(hit.normal) {
        row.raw_set(name, value)?;
    }
    row.raw_set("fraction", hit.fraction)?;
    Ok(LuaValue::Table(row))
}

/// The entity a question passes over: left out, none.
fn ignored(ctx: &Rc<RefCell<Context>>, call: &str, written: &LuaValue) -> Result<Option<frost_core::Entity>> {
    match (written, number(written)) {
        (LuaValue::Nil, _) => Ok(None),
        (_, Some(given)) => Ok(Some(ctx.borrow().entity(given)?)),
        _ => Err(mlua::Error::runtime(format!(
            "`{call}` needs the entity to ignore to be an entity: the one that asks, as a rule. Leave it out to ignore none."
        ))),
    }
}

/// What a ray or a cast met, as a script reads it; nil when it met nothing, or what it
/// met is gone. The answer is of the world as the step began; what a script has
/// removed since is not handed out.
fn met(lua: &Lua, ctx: &Rc<RefCell<Context>>, hit: Option<frost_core::RayHit>) -> Result<LuaValue> {
    let mut ctx = ctx.borrow_mut();
    let Some(hit) = hit.filter(|hit| ctx.world().is_ok_and(|world| world.is_alive(hit.entity))) else {
        return Ok(LuaValue::Nil);
    };
    let row = lua.create_table()?;
    row.raw_set("entity", ctx.number(hit.entity)?)?;
    row.raw_set("x", hit.x)?;
    row.raw_set("y", hit.y)?;
    row.raw_set("nx", hit.nx)?;
    row.raw_set("ny", hit.ny)?;
    row.raw_set("fraction", hit.fraction)?;
    Ok(LuaValue::Table(row))
}

type Push = (LuaValue, LuaValue, LuaValue, LuaValue, LuaValue);

/// 2D's five arguments of a push, from what a call was given.
fn flat(given: &mlua::Variadic<LuaValue>) -> Push {
    let arg = |at: usize| given.get(at).cloned().unwrap_or(LuaValue::Nil);
    (arg(0), arg(1), arg(2), arg(3), arg(4))
}

/// Pushes an entity's body: `times` is 1 for an impulse and the step's length for a
/// force. False when the entity has no dynamic body the physics knows.
fn push(ctx: &Rc<RefCell<Context>>, call: &str, (entity, x, y, px, py): Push, times: f32) -> Result<bool> {
    let entity = match number(&entity) {
        Some(written) => ctx.borrow().entity(written)?,
        None => return Err(mlua::Error::runtime(format!("`{call}` needs an entity first."))),
    };
    let push = (finite(call, "x", &x)? * times, finite(call, "y", &y)? * times);
    let at = match (&px, &py) {
        (LuaValue::Nil, LuaValue::Nil) => None,
        _ => Some((finite(call, "px", &px)?, finite(call, "py", &py)?)),
    };
    let Some(mass) = asked(ctx, call)?.mass(entity) else { return Ok(false) };
    let mut ctx = ctx.borrow_mut();
    let world = ctx.world_mut()?;
    let Some(body) = world.component("Body").filter(|body| world.has(entity, *body)) else {
        return Ok(false);
    };
    let mut add = |field: &str, by: f32| {
        if let Ok(Value::F32(now)) = world.get(entity, body, field) {
            let _ = world.set(entity, body, field, Value::F32(now + by));
        }
    };
    add("vx", push.0 / mass.mass);
    add("vy", push.1 / mass.mass);
    if let (Some(at), true) = (at, mass.turning > 0.0) {
        let turn = (at.0 - mass.x) * push.1 - (at.1 - mass.y) * push.0;
        add("spin", (turn / mass.turning).to_degrees());
    }
    Ok(true)
}

/// Pushes an entity's body in a 3D game, as [`push`] in 2D: `given` is the entity, the push
/// x, y, z and, when it is made off the middle, the point px, py, pz. Its velocity changes
/// by the push over its mass; made at a point, its turning speed by its inverse inertia
/// times the arm crossed with the push (right-handed: a push up at a point to the right of
/// the middle turns it anticlockwise about z as the viewer sees it).
fn push3d(
    ctx: &Rc<RefCell<Context>>,
    call: &str,
    given: &mlua::Variadic<LuaValue>,
    times: f32,
) -> Result<bool> {
    counted(call, given.len(), 4, "entity, x, y, z, px?, py?, pz?")?;
    let arg = |at: usize| given.get(at).cloned().unwrap_or(LuaValue::Nil);
    let entity = match number(&arg(0)) {
        Some(written) => ctx.borrow().entity(written)?,
        None => return Err(mlua::Error::runtime(format!("`{call}` needs an entity first."))),
    };
    let side = |at: usize, name: &str| finite(call, name, &arg(at));
    // The push is the number given times `times`, worked in 64 bits and rounded once: a
    // force of x kept up is bit for bit an impulse of `x * dt` each step, as a script
    // works that product.
    let pushed = |at: usize, name: &str| -> Result<f32> {
        side(at, name)?;
        Ok((number(&arg(at)).unwrap_or(0.0) * f64::from(times)) as f32)
    };
    let push = [pushed(1, "x")?, pushed(2, "y")?, pushed(3, "z")?];
    let at = match (arg(4), arg(5), arg(6)) {
        (LuaValue::Nil, LuaValue::Nil, LuaValue::Nil) => None,
        _ => Some([side(4, "px")?, side(5, "py")?, side(6, "pz")?]),
    };
    let Some(mass) = asked(ctx, call)?.mass3d(entity) else { return Ok(false) };
    let mut ctx = ctx.borrow_mut();
    let world = ctx.world_mut()?;
    let Some(body) = world.component("Body").filter(|body| world.has(entity, *body)) else {
        return Ok(false);
    };
    let mut add = |field: &str, by: f32| {
        if let Ok(Value::F32(now)) = world.get(entity, body, field) {
            let _ = world.set(entity, body, field, Value::F32(now + by));
        }
    };
    for (field, part) in ["vx", "vy", "vz"].into_iter().zip(push) {
        add(field, part / mass.mass);
    }
    if let Some(at) = at {
        let arm = [at[0] - mass.at[0], at[1] - mass.at[1], at[2] - mass.at[2]];
        let turn = [
            arm[1] * push[2] - arm[2] * push[1],
            arm[2] * push[0] - arm[0] * push[2],
            arm[0] * push[1] - arm[1] * push[0],
        ];
        let row = |at: usize| {
            mass.turning[at * 3] * turn[0]
                + mass.turning[at * 3 + 1] * turn[1]
                + mass.turning[at * 3 + 2] * turn[2]
        };
        for (at, field) in ["spin_x", "spin_y", "spin_z"].into_iter().enumerate() {
            add(field, row(at).to_degrees());
        }
    }
    Ok(true)
}

/// Installs the `physics` table into `globals`.
/// `physics.joint`: a 3D game's joint as the last step left it (`Queries::joint3d`), or nil.
/// Only in a build with 3D physics.
#[cfg(feature = "physics3d")]
fn joint(lua: &Lua, context: &Rc<RefCell<Context>>, physics: &Table) -> Result<()> {
    let ctx = Rc::clone(context);
    let joint = lua.create_function(move |lua, entity: LuaValue| {
        let call = "physics.joint";
        let Some(written) = number(&entity) else {
            return Err(mlua::Error::runtime(format!("`{call}` needs an entity: one with a `Joint`.")));
        };
        if !spatial(&ctx) {
            return Err(mlua::Error::runtime(format!(
                "`{call}` is a 3D game's: a 2D game's joints are read from their bodies' `Transform`s."
            )));
        }
        let held = ctx.borrow().entity(written)?;
        let Some(found) = asked(&ctx, call)?.joint3d(held) else { return Ok(LuaValue::Nil) };
        let row = lua.create_table()?;
        row.raw_set("kind", found.kind)?;
        row.raw_set("at", found.at)?;
        row.raw_set("rate", found.rate)?;
        row.raw_set("effort", found.effort)?;
        row.raw_set("limit", found.limit)?;
        for (name, value) in ["fx", "fy", "fz"].into_iter().zip(found.force) {
            row.raw_set(name, value)?;
        }
        Ok(LuaValue::Table(row))
    })?;
    physics.raw_set("joint", joint)?;
    Ok(())
}

pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let physics = lua.create_table()?;
    let ctx = Rc::clone(context);
    let linecast = lua.create_function(move |lua, (x1, y1, a, b, c, d, e, f): Six| {
        let call = "physics.linecast";
        let _timed = crate::api::timed(lua, call);
        if spatial(&ctx) {
            let (z1, x2, y2, z2, mask, ignore) = (a, b, c, d, e, f);
            let from = [finite(call, "x1", &x1)?, finite(call, "y1", &y1)?, finite(call, "z1", &z1)?];
            let to = [finite(call, "x2", &x2)?, finite(call, "y2", &y2)?, finite(call, "z2", &z2)?];
            let ignore = ignored(&ctx, call, &ignore)?;
            let hit = asked(&ctx, call)?.ray3d(from, to, layers(call, &mask)?, ignore);
            return met3d(lua, &ctx, hit);
        }
        let (x2, y2, mask, ignore) = (a, b, c, d);
        let from = (finite(call, "x1", &x1)?, finite(call, "y1", &y1)?);
        let to = (finite(call, "x2", &x2)?, finite(call, "y2", &y2)?);
        let ignore = ignored(&ctx, call, &ignore)?;
        let hit = asked(&ctx, call)?.ray(from, to, layers(call, &mask)?, ignore);
        met(lua, &ctx, hit)
    })?;
    // `physics.ray` was this call's name: it still works, and says the new one (W0314).
    let ctx = Rc::clone(context);
    let line = linecast.clone();
    let ray = lua.create_function(move |lua, given: mlua::Variadic<LuaValue>| {
        crate::renamed::said(lua, &mut ctx.borrow_mut(), "physics.ray", "physics.linecast");
        line.call::<LuaValue>(given)
    })?;
    physics.raw_set("ray", ray)?;
    let ctx = Rc::clone(context);
    let line = linecast.clone();
    let raycast = lua.create_function(move |_, given: mlua::Variadic<LuaValue>| {
        crate::raycast::cast(&ctx, &line, given)
    })?;
    physics.raw_set("raycast", raycast)?;
    physics.raw_set("linecast", linecast)?;
    let ctx = Rc::clone(context);
    let cast = lua.create_function(move |lua, given: mlua::Variadic<LuaValue>| {
        let call = "physics.cast";
        let _timed = crate::api::timed(lua, call);
        let (shape, given) = shaped(call, given, spatial(&ctx))?;
        let arg = |at: usize| given.get(at).cloned().unwrap_or(LuaValue::Nil);
        if spatial(&ctx) {
            counted(call, given.len(), 9, &forms(call, "dx, dy, dz, mask?, ignore?"))?;
            let side = |at: usize, name: &str| finite(call, name, &arg(at));
            let centre = [side(0, "x")?, side(1, "y")?, side(2, "z")?];
            let size = [side(3, "w")?, side(4, "h")?, side(5, "d")?];
            let along = [side(6, "dx")?, side(7, "dy")?, side(8, "dz")?];
            let ignore = ignored(&ctx, call, &arg(10))?;
            let hit = asked(&ctx, call)?.cast3d(shape, centre, size, along, layers(call, &arg(9))?, ignore);
            return met3d(lua, &ctx, hit);
        }
        let (x, y, w, h, dx, dy, mask, ignore) =
            (arg(0), arg(1), arg(2), arg(3), arg(4), arg(5), arg(6), arg(7));
        let centre = (finite(call, "x", &x)?, finite(call, "y", &y)?);
        let size = (finite(call, "w", &w)?, finite(call, "h", &h)?);
        let along = (finite(call, "dx", &dx)?, finite(call, "dy", &dy)?);
        let ignore = ignored(&ctx, call, &ignore)?;
        let hit = asked(&ctx, call)?.cast(centre, size, along, layers(call, &mask)?, ignore);
        met(lua, &ctx, hit)
    })?;
    physics.raw_set("cast", cast)?;
    let ctx = Rc::clone(context);
    let overlap = lua.create_function(move |lua, given: mlua::Variadic<LuaValue>| {
        let call = "physics.overlap";
        let _timed = crate::api::timed(lua, call);
        let (shape, given) = shaped(call, given, spatial(&ctx))?;
        let arg = |at: usize| given.get(at).cloned().unwrap_or(LuaValue::Nil);
        let found = match spatial(&ctx) {
            true => {
                counted(call, given.len(), 6, &forms(call, "mask?, ignore?"))?;
                let side = |at: usize, name: &str| finite(call, name, &arg(at));
                let centre = [side(0, "x")?, side(1, "y")?, side(2, "z")?];
                let size = [side(3, "w")?, side(4, "h")?, side(5, "d")?];
                let ignore = ignored(&ctx, call, &arg(7))?;
                asked(&ctx, call)?.overlap3d(shape, centre, size, layers(call, &arg(6))?, ignore)
            }
            false => {
                let centre = (finite(call, "x", &arg(0))?, finite(call, "y", &arg(1))?);
                let size = (finite(call, "w", &arg(2))?, finite(call, "h", &arg(3))?);
                let ignore = ignored(&ctx, call, &arg(5))?;
                asked(&ctx, call)?.overlap(centre, size, layers(call, &arg(4))?, ignore)
            }
        };
        let mut ctx = ctx.borrow_mut();
        let list = lua.create_table()?;
        for entity in found {
            if ctx.world()?.is_alive(entity) {
                list.raw_push(ctx.number(entity)?)?;
            }
        }
        Ok(list)
    })?;
    physics.raw_set("overlap", overlap)?;
    let ctx = Rc::clone(context);
    let ground = lua.create_function(move |_, entity: LuaValue| {
        let call = "physics.ground";
        let Some(written) = number(&entity) else {
            return Err(mlua::Error::runtime(format!("`{call}` needs an entity.")));
        };
        let mover = ctx.borrow().entity(written)?;
        let found = asked(&ctx, call)?.ground(mover);
        let mut ctx = ctx.borrow_mut();
        match found.filter(|ground| ctx.world().is_ok_and(|world| world.is_alive(*ground))) {
            Some(ground) => Ok(LuaValue::Number(ctx.number(ground)?)),
            None => Ok(LuaValue::Nil),
        }
    })?;
    physics.raw_set("ground", ground)?;
    let ctx = Rc::clone(context);
    let mass = lua.create_function(move |_, entity: LuaValue| {
        let call = "physics.mass";
        let Some(written) = number(&entity) else {
            return Err(mlua::Error::runtime(format!("`{call}` needs an entity.")));
        };
        let entity = ctx.borrow().entity(written)?;
        if spatial(&ctx) {
            return Ok(asked(&ctx, call)?.mass3d(entity).map(|mass| mass.mass));
        }
        Ok(asked(&ctx, call)?.mass(entity).map(|mass| mass.mass))
    })?;
    physics.raw_set("mass", mass)?;
    let ctx = Rc::clone(context);
    let wheels = lua.create_function(move |lua, entity: LuaValue| {
        let call = "physics.wheels";
        let Some(written) = number(&entity) else {
            return Err(mlua::Error::runtime(format!("`{call}` needs an entity: one with a `Vehicle`.")));
        };
        if !spatial(&ctx) {
            return Err(mlua::Error::runtime(format!(
                "`{call}` is a 3D game's, where a `Vehicle` keeps its wheels: in a 2D game each wheel is an entity of its own, held by a `Joint` of kind \"wheel\", so read its `Transform`."
            )));
        }
        let car = ctx.borrow().entity(written)?;
        let Some(found) = asked(&ctx, call)?.wheels3d(car) else { return Ok(LuaValue::Nil) };
        let list = lua.create_table()?;
        for wheel in found {
            let row = lua.create_table()?;
            for (name, value) in ["x", "y", "z"].into_iter().zip(wheel.at) {
                row.raw_set(name, value)?;
            }
            for (name, value) in ["qx", "qy", "qz", "qw"].into_iter().zip(wheel.turn) {
                row.raw_set(name, value)?;
            }
            row.raw_set("touching", wheel.touching)?;
            list.raw_push(row)?;
        }
        Ok(LuaValue::Table(list))
    })?;
    physics.raw_set("wheels", wheels)?;
    #[cfg(feature = "physics3d")]
    joint(lua, context, &physics)?;
    let ctx = Rc::clone(context);
    let impulse = lua.create_function(move |lua, given: mlua::Variadic<LuaValue>| {
        ctx.borrow_mut().sign(lua);
        if spatial(&ctx) {
            return push3d(&ctx, "physics.impulse", &given, 1.0);
        }
        push(&ctx, "physics.impulse", flat(&given), 1.0)
    })?;
    physics.raw_set("impulse", impulse)?;
    let ctx = Rc::clone(context);
    let force = lua.create_function(move |lua, given: mlua::Variadic<LuaValue>| {
        ctx.borrow_mut().sign(lua);
        // The fixed step's length, as in 2D.
        let seconds = ctx.borrow().seconds;
        if spatial(&ctx) {
            return push3d(&ctx, "physics.force", &given, seconds);
        }
        push(&ctx, "physics.force", flat(&given), seconds)
    })?;
    physics.raw_set("force", force)?;
    let ctx = Rc::clone(context);
    let pause = lua.create_function(move |_, on: LuaValue| {
        let LuaValue::Boolean(on) = on else {
            return Err(mlua::Error::runtime(
                "`physics.pause` needs true or false: true holds the simulation, false lets it go on.",
            ));
        };
        let mut ctx = ctx.borrow_mut();
        let world = ctx.world_mut()?;
        // Nothing is kept for a game that never paused: its checksum is as it was.
        if on || world.state(PHYSICS_PAUSED).is_some() {
            world.set_state(PHYSICS_PAUSED, Data::Bool(on));
        }
        Ok(())
    })?;
    physics.raw_set("pause", pause)?;
    let ctx = Rc::clone(context);
    let paused = lua.create_function(move |_, ()| {
        Ok(ctx.borrow().world()?.state(PHYSICS_PAUSED) == Some(&Data::Bool(true)))
    })?;
    physics.raw_set("paused", paused)?;
    globals.raw_set("physics", physics)
}
