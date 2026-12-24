//! `sound.play`, `sound.volume`, `sound.effects`, `sound.mono`, `music.play`, `music.stop`, `music.pause`,
//! `music.resume` and `music.volume`: what a script asks to be heard. The calls only write requests down; see "Sound" at the top of the crate.

use std::cell::RefCell;
use std::rc::Rc;

use frost_core::{PlayerId, SoundRequest};
use mlua::{Lua, LuaString, Result, Table, Value as LuaValue};

use crate::api::{number, Context};
use crate::rules::{heard, placed_in};

pub(crate) mod loops;

/// The most requests kept between two collections. A script that asks for more in one
/// step is told; nothing could be heard in such a pile.
const MOST: usize = 256;

/// Reads one optional number of the options table and holds it to a range. Left out,
/// it is the range's end, but for `vary`, which is then none.
fn option(call: &str, options: &Option<Table>, key: &str, range: (f64, f64)) -> Result<f32> {
    let unsaid = if key == "vary" { 0.0 } else { 1.0 };
    let Some(options) = options else { return Ok(unsaid) };
    let written: LuaValue = options.raw_get(key)?;
    if written.is_nil() {
        return Ok(unsaid);
    }
    level(call, key, number(&written), range)
}

fn level(call: &str, what: &str, given: Option<f64>, (least, most): (f64, f64)) -> Result<f32> {
    match given {
        Some(given) if (least..=most).contains(&given) => Ok(given as f32),
        Some(given) => Err(mlua::Error::runtime(format!(
            "`{call}` was given a {what} of {given}, but a {what} is a number from {least} to {most}."
        ))),
        None => Err(mlua::Error::runtime(format!(
            "`{call}` needs its {what} to be a number from {least} to {most}."
        ))),
    }
}

/// Only the keys a call knows may be in its options table, so a misspelt key is not
/// silently ignored.
pub(crate) fn only(call: &str, options: &Option<Table>, known: &[&str]) -> Result<()> {
    let Some(options) = options else { return Ok(()) };
    for pair in options.pairs::<LuaValue, LuaValue>() {
        let (key, _) = pair?;
        let key = key.to_string()?;
        if !known.contains(&key.as_str()) {
            return Err(mlua::Error::runtime(format!(
                "`{call}` does not know the option `{key}`. Its options are: {}.",
                known.join(", ")
            )));
        }
    }
    Ok(())
}

/// How long a fade takes: left out, no time at all.
fn seconds_of(call: &str, given: &LuaValue) -> Result<f32> {
    match given.is_nil() {
        true => Ok(0.0),
        false => level(call, "time in seconds", number(given), (0.0, 60.0)),
    }
}

/// Where `sound.play`'s options put a sound and how loud it is there: a pan from -1 (the
/// left) to 1 (the right) and a gain from 0 to 1 that multiplies its volume. Neither `at`
/// nor `x` written is the middle, whole. It is worked out once, here: the sound does not
/// follow what moves afterwards.
fn placed(context: &Context, options: &Option<Table>) -> Result<(f32, f32)> {
    let Some(options) = options else { return Ok((0.0, 1.0)) };
    let (at, x): (LuaValue, LuaValue) = (options.raw_get("at")?, options.raw_get("x")?);
    let own = (distance(options, "near")?, distance(options, "far")?);
    if at.is_nil() && x.is_nil() {
        return Ok((0.0, 1.0));
    }
    if !at.is_nil() && !x.is_nil() {
        return Err(mlua::Error::runtime("`sound.play` was given both `at` and `x`. Write one of them."));
    }
    let world = context.world()?;
    let x = match number(&x) {
        Some(x) if x.is_finite() => Some(x as f32),
        None if x.is_nil() => None,
        _ => return Err(mlua::Error::runtime("`sound.play` needs `x` to be a number.")),
    };
    let at = match x {
        Some(_) => None,
        None => Some(context.entity(
            number(&at).ok_or_else(|| mlua::Error::runtime("`sound.play` needs `at` to be an entity."))?,
        )?),
    };
    let hearing = heard(context.hearing, own).map_err(mlua::Error::runtime)?;
    placed_in(world, context.ear, context.size.0, hearing, at, x).map_err(mlua::Error::runtime)
}

/// A play's own `near` or `far`: a distance in metres, or None when it is not written.
fn distance(options: &Table, key: &str) -> Result<Option<f32>> {
    let written: LuaValue = options.raw_get(key)?;
    match (written.is_nil(), number(&written)) {
        (true, _) => Ok(None),
        (false, Some(metres)) if metres.is_finite() && metres >= 0.0 => Ok(Some(metres as f32)),
        _ => Err(mlua::Error::runtime(format!(
            "`sound.play` needs `{key}` to be a distance in metres: a number, 0 or more."
        ))),
    }
}

/// The one player who is to hear it, or feel it, or None when no `player` is written.
pub(crate) fn player_of(call: &str, context: &Context, options: &Option<Table>) -> Result<Option<PlayerId>> {
    let Some(options) = options else { return Ok(None) };
    match options.raw_get("player")? {
        LuaValue::Nil => Ok(None),
        written => match number(&written) {
            Some(player) => context.player(player).map(Some),
            None => Err(mlua::Error::runtime(format!(
                "`{call}` needs `player` to be the number of the one player it is for, counted from 0."
            ))),
        },
    }
}

/// Writes a request down for the host to take. `haptic.play` asks here too.
pub(crate) fn ask(context: &Rc<RefCell<Context>>, request: SoundRequest) -> Result<()> {
    let mut context = context.borrow_mut();
    if context.looks {
        // The game's own loops are in the copy of its `state` that a pilot reads.
        return Err(mlua::Error::runtime(crate::Pilot::refusal("sound")));
    }
    let sounds = &mut context.sounds;
    if sounds.len() >= MOST {
        return Err(mlua::Error::runtime(format!(
            "more than {MOST} sounds and haptics were asked for in one step. Play one when something happens, not on every step."
        )));
    }
    sounds.push(request);
    Ok(())
}

/// Installs the `sound` and `music` tables into `globals`.
pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let sound = lua.create_table()?;
    let ctx = Rc::clone(context);
    let play = lua.create_function(move |lua, (name, options): (LuaString, Option<Table>)| {
        only("sound.play", &options, &["volume", "pitch", "vary", "at", "x", "near", "far", "player"])?;
        let volume = option("sound.play", &options, "volume", (0.0, 1.0))?;
        let mut pitch = option("sound.play", &options, "pitch", (0.25, 4.0))?;
        let vary = option("sound.play", &options, "vary", (0.0, 1.0))?;
        // The game's own random source, so a replay draws the same pitch; and the
        // request carries the pitch that was drawn, so a record of it needs no source.
        if vary > 0.0 {
            let mut ctx = ctx.borrow_mut();
            ctx.sign(lua);
            let drawn = ctx.world_mut()?.drawing().next_f32();
            pitch = (pitch * (1.0 + vary * (2.0 * drawn - 1.0))).clamp(0.25, 4.0);
        }
        let (pan, gain) = placed(&ctx.borrow(), &options)?;
        let volume = volume * gain;
        let player = player_of("sound.play", &ctx.borrow(), &options)?;
        ask(&ctx, SoundRequest::Play { name: name.to_str()?.to_owned(), volume, pitch, pan, player })
    })?;
    sound.raw_set("play", play)?;
    let ctx = Rc::clone(context);
    let volume = lua.create_function(move |_, given: LuaValue| {
        ask(&ctx, SoundRequest::Volume(level("sound.volume", "volume", number(&given), (0.0, 1.0))?))
    })?;
    sound.raw_set("volume", volume)?;
    let ctx = Rc::clone(context);
    let effects = lua.create_function(move |_, given: LuaValue| {
        let volume = level("sound.effects", "volume", number(&given), (0.0, 1.0))?;
        ask(&ctx, SoundRequest::EffectsVolume(volume))
    })?;
    sound.raw_set("effects", effects)?;
    let ctx = Rc::clone(context);
    let mono = lua.create_function(move |_, on: LuaValue| {
        let LuaValue::Boolean(on) = on else {
            return Err(mlua::Error::runtime(
                "`sound.mono` needs true or false: true sums everything heard to one channel, false leaves left and right as they are mixed.",
            ));
        };
        ask(&ctx, SoundRequest::Mono(on))
    })?;
    sound.raw_set("mono", mono)?;
    loops::install(lua, &sound, context)?;
    globals.raw_set("sound", sound)?;

    let music = lua.create_table()?;
    let ctx = Rc::clone(context);
    let play = lua.create_function(move |_, (name, options): (LuaString, Option<Table>)| {
        only("music.play", &options, &["volume", "crossfade"])?;
        let volume = option("music.play", &options, "volume", (0.0, 1.0))?;
        let seconds = seconds_of(
            "music.play",
            &options.as_ref().map(|o| o.raw_get("crossfade")).transpose()?.unwrap_or(LuaValue::Nil),
        )?;
        let name = name.to_str()?.to_owned();
        ask(
            &ctx,
            if seconds == 0.0 {
                SoundRequest::Music { name, volume }
            } else {
                SoundRequest::Crossfade { name, volume, seconds }
            },
        )
    })?;
    music.raw_set("play", play)?;
    let ctx = Rc::clone(context);
    let stop = lua.create_function(move |_, seconds: LuaValue| {
        ask(&ctx, SoundRequest::StopMusic { seconds: seconds_of("music.stop", &seconds)? })
    })?;
    music.raw_set("stop", stop)?;
    let ctx = Rc::clone(context);
    let pause = lua.create_function(move |_, ()| ask(&ctx, SoundRequest::PauseMusic))?;
    music.raw_set("pause", pause)?;
    let ctx = Rc::clone(context);
    let resume = lua.create_function(move |_, ()| ask(&ctx, SoundRequest::ResumeMusic))?;
    music.raw_set("resume", resume)?;
    let ctx = Rc::clone(context);
    let volume = lua.create_function(move |_, (given, seconds): (LuaValue, LuaValue)| {
        let volume = level("music.volume", "volume", number(&given), (0.0, 1.0))?;
        let seconds = seconds_of("music.volume", &seconds)?;
        ask(&ctx, SoundRequest::MusicVolume { volume, seconds })
    })?;
    music.raw_set("volume", volume)?;
    globals.raw_set("music", music)
}
