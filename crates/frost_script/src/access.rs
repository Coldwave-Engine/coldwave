//! Scalar and column access share conversions, lifetime checks and world writes. A
//! column is a detached Luau buffer, never a pointer into storage that a spawn can move.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use frost_core::{ComponentId, Entity, Handle, Value, World, WorldError};
use mlua::{Either, Lua, LuaString, MultiValue, Result, Table, Value as LuaValue, Variadic};
use std::io::Read as _;

use crate::api::{from_lua, number, to_lua, world_error, write, Context};

/// Counts native list work too: a large list cannot hide unbounded work in one call,
/// even inside `pcall`. Scalar calls retain exactly their existing budget accounting.
fn charge(spent: &Cell<u64>, count: usize) -> Result<()> {
    spent.set(spent.get().saturating_add(count as u64));
    if spent.get() > crate::host::STEP_BUDGET {
        return Err(mlua::Error::runtime("the step budget is spent"));
    }
    Ok(())
}

#[inline]
fn read(
    lua: &Lua,
    ctx: &Context,
    entity: Entity,
    part: ComponentId,
    field: &LuaString,
    known: Option<Handle>,
) -> Result<LuaValue> {
    let world = ctx.world()?;
    match known.and_then(|field| world.value(entity, field)) {
        Some(value) => to_lua(lua, value),
        None => to_lua(lua, world.get(entity, part, &field.to_str()?).map_err(world_error)?),
    }
}

#[inline(always)]
fn put(
    world: &mut World,
    entity: Entity,
    part: ComponentId,
    field: &LuaString,
    known: Option<Handle>,
    written: &LuaValue,
) -> Result<()> {
    // The common float write needs no read (or clone) just to learn its type.
    if let (Some(field), Some(value)) = (known, number(written)) {
        if world.put(entity, field, &Value::F32(value as f32)) {
            return Ok(());
        }
    }
    let value = known.and_then(|known| Some((known, from_lua(written, &world.value(entity, known)?)?)));
    match value {
        Some((known, value)) if world.put(entity, known, &value) => Ok(()),
        _ => write(world, entity, part, &field.to_str()?, written),
    }
}

/// A column names a numeric field even when its entity list is empty.
fn column(ctx: &Context, part: ComponentId, field: &LuaString, known: Option<Handle>) -> Result<Handle> {
    let schema = ctx.world()?.schema(part);
    let name = field.to_str()?;
    let known = known.ok_or_else(|| world_error(WorldError::unknown_field(schema, &name)))?;
    if !schema.fields().iter().any(|field| {
        field.name == *name
            && matches!(field.default, Value::F32(_) | Value::F64(_) | Value::I32(_) | Value::U32(_))
    }) {
        return Err(mlua::Error::runtime(
            "column access needs a numeric field; read or write text and booleans with a single entity",
        ));
    }
    Ok(known)
}

fn dense() -> mlua::Error {
    mlua::Error::runtime("column access needs dense lists without holes")
}

// Keep column transfer out of the scalar callback's body: the interpreter invokes
// that callback for every field of existing scripts, so its stack frame must stay small.
/// A numeric field of the things `each` just found, `found` in its order, as a buffer of
/// f64s: read from them, not from the list of numbers `each` made of them. Charged a turn
/// for each thing, and the last of them is the last thing touched.
#[inline(never)]
fn read_column(
    lua: &Lua,
    ctx: &Context,
    found: &[Entity],
    component: &LuaString,
    field: &LuaString,
    work: &Cell<u64>,
    arena: &RefCell<Vec<u8>>,
) -> Result<LuaValue> {
    let part = ctx.component(component)?;
    let known = ctx.names.borrow_mut().field(ctx.world()?, part, field);
    let known = column(ctx, part, field, known)?;
    charge(work, found.len())?;
    let mut bytes = arena.borrow_mut();
    bytes.clear();
    bytes.reserve(found.len() * 8);
    let result = found.iter().try_for_each(|entity| {
        let value = read(lua, ctx, *entity, part, field, Some(known))?;
        let value = number(&value).expect("column checked numeric field");
        bytes.extend_from_slice(&value.to_le_bytes());
        Ok(())
    });
    if let Some(last) = found.last() {
        ctx.last.set(Some(*last));
    }
    let result = result.and_then(|()| lua.create_buffer(&*bytes).map(LuaValue::Buffer));
    bytes.clear();
    result
}

#[inline(never)]
fn set_many(
    ctx: &mut Context,
    ids: &Table,
    component: &LuaString,
    field: &LuaString,
    written: &LuaValue,
    work: &Cell<u64>,
    arena: &RefCell<Vec<u8>>,
) -> Result<()> {
    let part = ctx.component(component)?;
    let known = ctx.names.borrow_mut().field(ctx.world()?, part, field);
    let known = column(ctx, part, field, known)?;
    let len = ids.raw_len();
    let LuaValue::Buffer(values) = written else {
        return Err(mlua::Error::runtime(
            "set with an entity list needs a buffer of f64 values, eight bytes per entity",
        ));
    };
    charge(work, len)?;
    if values.len() != len * 8 {
        return Err(mlua::Error::runtime(
            "set needs eight buffer bytes per entity; use buffer.writef64 at (i-1)*8",
        ));
    }
    let mut bytes = arena.borrow_mut();
    bytes.resize(len * 8, 0);
    values.clone().cursor().read_exact(&mut bytes).map_err(mlua::Error::external)?;
    let mut at = 0;
    let result = ids.for_each_value(|id| {
        let slice = bytes.get(at..at + 8).ok_or_else(dense)?;
        let value = f64::from_le_bytes(slice.try_into().expect("eight byte slice"));
        let entity = ctx.entity(id)?;
        put(ctx.world_mut()?, entity, part, field, Some(known), &LuaValue::Number(value))?;
        at += 8;
        Ok(())
    });
    bytes.clear();
    result?;
    if at != len * 8 {
        return Err(dense());
    }
    Ok(())
}

pub(crate) fn install(
    lua: &Lua,
    globals: &Table,
    context: &Rc<RefCell<Context>>,
    spent: &Rc<Cell<u64>>,
) -> Result<()> {
    // A reusable native arena. Each transfer copies one contiguous buffer; no raw
    // world pointer crosses to Luau. The work limit bounds its used space to eight MB.
    let bytes = Rc::new(RefCell::new(Vec::new()));
    let read_bytes = Rc::clone(&bytes);
    let ctx = Rc::clone(context);
    let work = Rc::clone(spent);
    // Reused selection arena; no per-row objects and no per-call selection allocation
    // after the largest query has warmed it. Strings are released after a successful call.
    let selections = RefCell::new(Vec::new());
    let found = RefCell::new(Vec::new());
    let each = lua.create_function(move |lua, names: Variadic<Either<LuaString, Table>>| {
        let _timed = crate::api::timed(lua, "each");
        let mut ctx = ctx.borrow_mut();
        let mut parts = Vec::new();
        let mut selected = None;
        for (at, name) in names.iter().enumerate() {
            match name {
                Either::Left(name) => parts.push(ctx.component(name)?),
                Either::Right(fields) if at + 1 == names.len() => selected = Some(fields),
                _ => {
                    return Err(mlua::Error::runtime(
                        "each takes component names, then an optional list of numeric Component.field names",
                    ))
                }
            }
        }
        let mut selections = selections.borrow_mut();
        selections.clear();
        if let Some(fields) = selected {
            charge(&work, fields.raw_len())?;
            fields.for_each_value::<LuaString>(|path| {
                let path = path.to_str()?;
                let (part, field) = path.split_once('.').ok_or_else(|| {
                    mlua::Error::runtime("each fields are numeric Component.field names, like Transform.x")
                })?;
                let (part, field) = (lua.create_string(part)?, lua.create_string(field)?);
                let id = ctx.component(&part)?;
                let known = ctx.names.borrow_mut().field(ctx.world()?, id, &field);
                column(&ctx, id, &field, known)?;
                if !parts.contains(&id) {
                    parts.push(id);
                }
                selections.push((part, field));
                Ok(())
            })?;
            if selections.len() != fields.raw_len() {
                return Err(dense());
            }
        }
        let ids = ctx.each(lua, &parts)?;
        let mut result = MultiValue::with_capacity(1 + selections.len());
        result.push_back(LuaValue::Table(ids));
        // The columns are read from the things the query found, in its order, as `ids`
        // lists them: the list is not read back.
        let mut found = found.borrow_mut();
        found.clear();
        if !selections.is_empty() {
            found.extend(ctx.world()?.query(&parts));
        }
        for (part, field) in selections.iter() {
            result.push_back(read_column(lua, &ctx, &found, part, field, &work, &read_bytes)?);
        }
        selections.clear();
        Ok(result)
    })?;
    globals.raw_set("each", each)?;
    let ctx = Rc::clone(context);
    let work = Rc::clone(spent);
    let set =
        lua.create_function(
            move |lua,
                  (entities, component, field, written): (
                Either<f64, Table>,
                LuaString,
                LuaString,
                LuaValue,
            )| {
                let mut ctx = ctx.borrow_mut();
                ctx.sign(lua);
                let entity = match entities {
                    Either::Left(entity) => ctx.entity(entity)?,
                    Either::Right(ids) => {
                        return set_many(&mut ctx, &ids, &component, &field, &written, &work, &bytes)
                    }
                };
                let part = ctx.component(&component)?;
                let known = ctx.names.borrow_mut().field(ctx.world()?, part, &field);
                put(ctx.world_mut()?, entity, part, &field, known, &written)
            },
        )?;
    globals.raw_set("set", set)
}
