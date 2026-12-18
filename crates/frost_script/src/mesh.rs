//! `mesh.make` and `mesh.rewrite`: meshes a script builds, kept in the world by name
//! ([`frost_core::World::make_mesh`]), so a snapshot, a seek and the checksum hold them.
//! A `Mesh` whose `file` is the name draws one, and a `Collider` of shape "mesh" or
//! "hull" beside it collides with it.

use std::cell::RefCell;
use std::rc::Rc;

use frost_core::Built;
use mlua::{Lua, Result, Table, Value as LuaValue};

use crate::api::{number, Context};
use crate::rules::{spatial, FLAT};

/// The numbers of the list `key` of `parts`, read into `into` `width` at a time: none when
/// there is no such list. The error says which list and why.
fn numbers<const N: usize>(call: &str, key: &str, given: &LuaValue, into: &mut Vec<[f32; N]>) -> Result<()> {
    into.clear();
    let list = match given {
        LuaValue::Nil => return Ok(()),
        LuaValue::Table(list) => list,
        _ => return Err(mlua::Error::runtime(format!("`{call}` needs `{key}` to be a list of numbers."))),
    };
    let length = list.raw_len();
    if length % N != 0 {
        return Err(mlua::Error::runtime(format!(
            "`{call}` was given {length} numbers in `{key}`, which is not {N} a corner."
        )));
    }
    into.reserve(length / N);
    let mut one = [0.0_f32; N];
    for at in 0..length {
        let value: LuaValue = list.raw_get(at + 1)?;
        one[at % N] = match number(&value) {
            Some(n) => n as f32,
            None => {
                return Err(mlua::Error::runtime(format!(
                    "`{call}` needs every one of `{key}` to be a number, and number {} is not.",
                    at + 1
                )))
            }
        };
        if at % N == N - 1 {
            into.push(one);
        }
    }
    Ok(())
}

/// A mesh's triangles from a list of corners counted from 1, three a triangle.
fn triangles(call: &str, given: &LuaValue) -> Result<Vec<[u32; 3]>> {
    let mut read: Vec<[f32; 3]> = Vec::new();
    numbers(call, "triangles", given, &mut read)?;
    read.iter()
        .map(|three| {
            let corner = |n: f32| {
                if n.fract() == 0.0 && (1.0..=frost_core::MESH_CORNERS as f32).contains(&n) {
                    Ok(n as u32 - 1)
                } else {
                    Err(mlua::Error::runtime(format!(
                        "`{call}` needs each of `triangles` to be a corner's number, counted from 1, and {n} is not."
                    )))
                }
            };
            Ok([corner(three[0])?, corner(three[1])?, corner(three[2])?])
        })
        .collect()
}

/// A mesh's colours, `0xRRGGBB` each.
fn colors(call: &str, given: &LuaValue) -> Result<Vec<u32>> {
    let mut read: Vec<[f32; 1]> = Vec::new();
    numbers(call, "colors", given, &mut read)?;
    read.iter()
        .map(|[n]| match n.fract() == 0.0 && (0.0..=16_777_215.0).contains(n) {
            true => Ok(*n as u32),
            false => Err(mlua::Error::runtime(format!(
                "`{call}` needs each of `colors` to be a colour, 0xRRGGBB, and {n} is not."
            ))),
        })
        .collect()
}

/// The world, after the 3D check every call makes.
fn world<'a>(call: &str, ctx: &'a mut Context) -> Result<&'a mut frost_core::World> {
    let world = ctx.world_mut()?;
    match spatial(world) {
        true => Ok(world),
        false => Err(mlua::Error::runtime(format!("`{call}{FLAT}."))),
    }
}

/// The mesh's name, as a script gave it.
fn named(call: &str, given: &LuaValue) -> Result<String> {
    match given {
        LuaValue::String(name) => Ok(name.to_str()?.to_owned()),
        _ => Err(mlua::Error::runtime(format!(
            "`{call}` needs the mesh's name first: the text `Mesh.file` names it by."
        ))),
    }
}

/// Installs the `mesh` table into `globals`.
pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let mesh = lua.create_table()?;
    let ctx = Rc::clone(context);
    let make = lua.create_function(move |lua, (name, parts): (LuaValue, LuaValue)| {
        let call = "mesh.make";
        let _timed = crate::api::timed(lua, call);
        let name = named(call, &name)?;
        let LuaValue::Table(parts) = parts else {
            return Err(mlua::Error::runtime(format!(
                "`{call}` needs a table after the name: `{{ points = {{...}}, triangles = {{...}} }}`, with `normals`, `uvs` and `colors` if wanted."
            )));
        };
        for pair in parts.pairs::<LuaValue, LuaValue>() {
            let (key, _) = pair?;
            let known = matches!(&key, LuaValue::String(key) if matches!(key.as_bytes().as_ref(), b"points" | b"triangles" | b"normals" | b"uvs" | b"colors"));
            if !known {
                return Err(mlua::Error::runtime(format!(
                    "`{call}` takes `points`, `triangles`, `normals`, `uvs` and `colors`, and was given `{}`.",
                    key.to_string()?
                )));
            }
        }
        let mut built = Built::default();
        numbers(call, "points", &parts.raw_get("points")?, &mut built.points)?;
        numbers(call, "normals", &parts.raw_get("normals")?, &mut built.normals)?;
        numbers(call, "uvs", &parts.raw_get("uvs")?, &mut built.uvs)?;
        built.triangles = triangles(call, &parts.raw_get("triangles")?)?;
        built.colors = colors(call, &parts.raw_get("colors")?)?;
        let mut ctx = ctx.borrow_mut();
        world(call, &mut ctx)?.make_mesh(&name, built).map_err(mlua::Error::runtime)
    })?;
    mesh.raw_set("make", make)?;
    let ctx = Rc::clone(context);
    // Kept between calls, so a mesh rewritten every step asks for no memory.
    let scratch: RefCell<[Vec<[f32; 3]>; 2]> = RefCell::default();
    let rewrite = lua.create_function(move |lua, (name, points, normals): (LuaValue, LuaValue, LuaValue)| {
        let call = "mesh.rewrite";
        let _timed = crate::api::timed(lua, call);
        let name = named(call, &name)?;
        if !matches!(points, LuaValue::Table(_)) {
            return Err(mlua::Error::runtime(format!("`{call}` needs the corners' new places after the name: a list of numbers, three a corner.")));
        }
        let mut scratch = scratch.borrow_mut();
        let [read, turned] = &mut *scratch;
        numbers(call, "points", &points, read)?;
        numbers(call, "normals", &normals, turned)?;
        let mut ctx = ctx.borrow_mut();
        world(call, &mut ctx)?.rewrite_mesh(&name, read, turned).map_err(mlua::Error::runtime)
    })?;
    mesh.raw_set("rewrite", rewrite)?;
    globals.raw_set("mesh", mesh)
}
