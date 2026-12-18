//! `physics.raycast(x, y, dx, dy, distance, mask?, ignore?)`: a ray from a point along a
//! direction for a distance, as most engines ask it, answered as `physics.linecast` from
//! the point to where the ray ends. In 3D `x, y, z, dx, dy, dz, distance`. The point and
//! the direction may be Luau vectors: `physics.raycast(origin, direction, 100)`.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Function, Result, Value as LuaValue, Variadic};

use crate::api::{number, Context};

pub(crate) fn cast(
    ctx: &Rc<RefCell<Context>>,
    linecast: &Function,
    given: Variadic<LuaValue>,
) -> Result<LuaValue> {
    let three = {
        let ctx = ctx.borrow();
        let world = ctx.world()?;
        world.component("Transform").and_then(|transform| world.field(transform, "z")).is_some()
    };
    let axes = if three { 3 } else { 2 };
    // Vectors given: spread into numbers.
    let mut numbers: Vec<LuaValue> = Vec::new();
    for value in given.iter() {
        match value {
            LuaValue::Vector(v) => numbers
                .extend([v.x(), v.y(), v.z()].into_iter().take(axes).map(|n| LuaValue::Number(f64::from(n)))),
            other => numbers.push(other.clone()),
        }
    }
    let form = if three {
        "x, y, z, dx, dy, dz, distance, mask?, ignore?"
    } else {
        "x, y, dx, dy, distance, mask?, ignore?"
    };
    let read = |at: usize| -> Result<f64> {
        numbers.get(at).and_then(number).filter(|n| n.is_finite()).ok_or_else(|| {
            mlua::Error::runtime(format!("`physics.raycast` takes `physics.raycast({form})`: a point, a direction and how far, each a number. `physics.linecast` takes two points."))
        })
    };
    let from: Vec<f64> = (0..axes).map(read).collect::<Result<_>>()?;
    let way: Vec<f64> = (axes..2 * axes).map(read).collect::<Result<_>>()?;
    let distance = read(2 * axes)?;
    let long = way.iter().map(|n| n * n).sum::<f64>().sqrt();
    if long == 0.0 || distance < 0.0 {
        return Err(mlua::Error::runtime(
            "`physics.raycast` needs a direction that is not 0 and a distance from 0 up.",
        ));
    }
    let mut args: Vec<LuaValue> = from.iter().map(|n| LuaValue::Number(*n)).collect();
    args.extend((0..axes).map(|axis| LuaValue::Number(from[axis] + way[axis] / long * distance)));
    args.extend(numbers.into_iter().skip(2 * axes + 1));
    linecast.call::<LuaValue>(Variadic::from_iter(args))
}
