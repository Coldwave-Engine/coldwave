//! Blame: why a value is what it is. The world keeps who wrote each field while a
//! session asks it to (`blame.on`); this module says who the engine's own writers are and
//! turns what the world kept into an answer a person can read: a file and a line.

use frost_core::Writer;
#[cfg(feature = "protocol")]
use frost_core::{Change, Entity, WriterKind};

use crate::schedule::Stage;

/// The engine's systems that write to the world, by the first number of their writer.
#[cfg(feature = "protocol")]
const SYSTEMS: [&str; 4] = ["", "ui", "physics", "animation"];

/// Who writes during a stage of the step. A script says so itself, line by line, and
/// the scene loader does while a scene starts; the rest of the time it is the engine.
pub(crate) fn of_stage(stage: Stage) -> Writer {
    let system = match stage {
        Stage::Ui | Stage::Layout => 1,
        Stage::Physics => 2,
        Stage::Animation => 3,
        Stage::Input | Stage::Stream | Stage::Scripts | Stage::Events => return Writer::default(),
    };
    Writer { kind: frost_core::WriterKind::System, a: system, b: 0 }
}

#[cfg(feature = "protocol")]
mod asked {
    use frost_platform::slashed;
    use serde_json::{json, Map, Value};

    use super::{Change, Entity, Writer, WriterKind, SYSTEMS};
    use crate::catalogue::{Args, Trust};
    use crate::commands::{component, entity, field_value, id, MAX_STEPS};
    use crate::error::RemoteError;
    use crate::session::Session;

    /// Who a client is to the world: the trust its connection was granted, and the hand
    /// it said it is (0 when it said nothing).
    pub(crate) fn client(granted: Trust, hand: u32) -> Writer {
        Writer { kind: WriterKind::Client, a: granted as u32, b: hand }
    }

    /// A file as an answer names it: from the project's folder, with `/` between parts.
    fn beside(session: &Session, file: &std::path::Path) -> String {
        let folder = session.path().parent().unwrap_or(std::path::Path::new(""));
        slashed(file.strip_prefix(folder).unwrap_or(file))
    }

    /// The name of the function that starts on a line of a script, when it has one.
    fn function_on(source: &str, line: u32) -> Option<String> {
        let text = source.lines().nth(line.checked_sub(1)? as usize)?;
        let after = text.split("function").nth(1)?.trim_start();
        let named = |letter: char| letter.is_alphanumeric() || "_.:".contains(letter);
        let name: String = after.chars().take_while(|letter| named(*letter)).collect();
        (!name.is_empty()).then_some(name)
    }

    /// A writer as an answer gives it: its kind, and what that kind has to say.
    fn written(session: &Session, writer: Writer) -> Map<String, Value> {
        let mut said = Map::new();
        let mut say = |key: &str, value: Value| said.insert(key.to_owned(), value);
        match writer.kind {
            WriterKind::Engine => say("kind", json!("engine")),
            WriterKind::Scene => {
                say("kind", json!("scene"));
                let file = session.game.scene_files.get(writer.a as usize);
                say("file", json!(file.map(|file| beside(session, file))));
                say("line", json!(writer.b))
            }
            WriterKind::Script => {
                say("kind", json!("script"));
                // The function whose line wrote, then those that called it.
                let folder = session.path().parent().unwrap_or(std::path::Path::new(""));
                let mut frames = session.game.scripts.written_by(writer).into_iter().map(|frame| {
                    // The code as it was loaded for the run that wrote; the file only
                    // where that was not seen.
                    let source = match &frame.code {
                        Some(code) => Some(code.to_string()),
                        None => session.source().read(&folder.join(&frame.chunk)).ok(),
                    };
                    let function = source.and_then(|source| function_on(&source, frame.defined));
                    json!({"file": frame.chunk, "line": frame.line, "function": function, "text": frame.text()})
                });
                let Some(Value::Object(wrote)) = frames.next() else { return said };
                let callers: Vec<Value> = frames.collect();
                said.extend(wrote);
                said.insert("callers".to_owned(), json!(callers))
            }
            WriterKind::System => {
                say("kind", json!("system"));
                say("system", json!(SYSTEMS.get((writer.a & 0xff) as usize).copied().unwrap_or_default()));
                // Physics names what a mover stood on when it placed it: null when that
                // entity is gone, although another may have its slot now.
                let same = |ground: &Entity| ground.generation() & 0x00ff_ffff == writer.a >> 8;
                writer.b.checked_sub(1).and_then(|slot| {
                    let ground = session.world().entity_at(slot).filter(same);
                    say("on", json!(ground.map(id)))
                })
            }
            WriterKind::Client => {
                say("kind", json!("client"));
                let trust = [Trust::Read, Trust::Write, Trust::Trusted].get(writer.a as usize);
                say("trust", json!(trust.map(|trust| trust.name())));
                // Which hand: who it said it is, and whether an agent.
                let (who, agent) = session.hands.who(writer.b).unwrap_or(("a client", false));
                say("hand", json!(writer.b));
                say("who", json!(who));
                say("agent", json!(agent))
            }
        };
        said
    }

    /// A run of writes as an answer gives it.
    fn run(session: &Session, change: &Change) -> Value {
        let mut said = written(session, change.writer);
        said.insert("first".to_owned(), json!(change.first));
        said.insert("last".to_owned(), json!(change.last));
        said.insert("writes".to_owned(), json!(change.writes));
        said.insert("old".to_owned(), field_value(&change.old));
        said.insert("new".to_owned(), field_value(&change.new));
        Value::Object(said)
    }

    /// Refuses a question while nothing is kept.
    fn kept(session: &Session) -> Result<Option<u64>, RemoteError> {
        match session.world().tracking() {
            true => Ok(session.game.tracked_since),
            false => Err(RemoteError::BlameOff),
        }
    }

    /// Who wrote a field last, from its runs. A field nobody wrote has its default, if
    /// the whole game was watched.
    fn last(session: &Session, runs: &[Change], since: Option<u64>) -> Value {
        match runs.len().checked_sub(1) {
            Some(at) => run_after(session, runs, at),
            None if since.is_none() => json!({"kind": "default"}),
            None => json!({"kind": "unknown"}),
        }
    }

    /// The writer already kept for a field; never replays to obtain one.
    pub(crate) fn field_writer(
        session: &Session,
        entity: Entity,
        component: frost_core::ComponentId,
        field: &str,
    ) -> Value {
        if !session.world().tracking() {
            return Value::Null;
        }
        match session.world().blame(entity, component, field) {
            Ok(runs) => last(session, &runs, session.game.tracked_since),
            Err(_) => Value::Null,
        }
    }

    impl Session {
        /// While blame is on: who drew from the random source in the step that came to
        /// `step`, in the order they drew, each as `blame.value` names a writer (a script
        /// by its file and line). Empty when nobody drew in that step, or blame is off.
        /// What a test of a change says when only the random source differs.
        pub fn drawn_at(&self, step: u64) -> Vec<Value> {
            let Some((at, draws)) = self.world().draws() else { return Vec::new() };
            match u64::from(at) == step {
                true => draws.iter().map(|writer| Value::Object(written(self, *writer))).collect(),
                false => Vec::new(),
            }
        }

        /// Who made the entity `id` (as commands name one, `e3.0`) and in which step, as
        /// `blame.entity` says it, while blame is on and that was seen.
        pub fn maker_of(&self, id: &str) -> Option<Value> {
            made(self, crate::commands::entity(self, id).ok()?)
        }
    }

    /// Who made an entity, and in which step, when that was seen.
    fn made(session: &Session, entity: Entity) -> Option<Value> {
        session.world().maker(entity).map(|(step, writer)| {
            let mut said = written(session, writer);
            said.insert("step".to_owned(), json!(step));
            Value::Object(said)
        })
    }

    pub(crate) fn blame_on(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
        let on = match args.get("on") {
            None => true,
            Some(Value::Bool(on)) => *on,
            Some(other) => {
                let problem = format!("`on` is {other}, and it is true or false.");
                return Err(RemoteError::BadParams { command: "blame.on".to_owned(), problem });
            }
        };
        let starting = on && !session.world().tracking();
        if session.blame != on {
            // Keyframes carry their writers or do not, as the game did when they were kept.
            session.frames.drop_all();
        }
        session.blame = on;
        if starting && !session.game.strayed && session.snapshots().0 == 0 {
            // The game so far is its recording and nothing else, so it can be played
            // again to here with every write kept from the first. Not while snapshots
            // are kept: loading the game again would forget them.
            let step = session.steps();
            session.reset()?;
            session.seek(step)?;
        } else if starting {
            session.game.tracked_since = Some(session.steps());
        }
        session.game.world.track(on);
        // A write made before the next step is of the step the game stands at, as it would
        // be had writes been kept from the first.
        let step = session.steps() as u32;
        session.game.world.writing_step(step);
        let (fields, runs) = session.world().tracked();
        let (since, whole) = match (on, session.game.tracked_since) {
            (false, _) => (None, false),
            (true, since) => (Some(since.unwrap_or(0)), since.is_none()),
        };
        Ok(json!({
            "step": session.steps(),
            "on": on,
            "since": since,
            "whole": whole,
            "fields": fields,
            "runs": runs,
        }))
    }

    /// A run of writes of a field with the step the value before it was written in: the
    /// last write of the run before, when that run is kept.
    fn run_after(session: &Session, runs: &[Change], at: usize) -> Value {
        let mut said = run(session, &runs[at]);
        let before = at.checked_sub(1).map(|before| runs[before].last);
        said["old_step"] = json!(before);
        said
    }

    pub(crate) fn blame_value(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
        let Some(asked) = args.get("step") else { return value_now(session, args) };
        let step =
            asked.as_u64().filter(|step| *step <= MAX_STEPS).ok_or_else(|| RemoteError::BadParams {
                command: "blame.value".to_owned(),
                problem: format!("\"step\" is {asked}, but must be from 0 to {MAX_STEPS}."),
            })?;
        if step == session.steps() && session.world().tracking() {
            // The game as it stands, whatever moved it there.
            let mut answer = value_now(session, args)?;
            answer["played_from"] = Value::Null;
            answer["recording"] = json!(false);
            return Ok(answer);
        }
        session.running("blame.value")?;
        // From the moment kept at or before the step, which carries its writers while
        // blame is on; else the recording from its files, every write kept from the first.
        let kept = match session.blame {
            true => session.aside_from_keyframe(step, true, |session| played_to(session, step, args)),
            false => None,
        };
        let (from, answer) = match kept {
            Some((from, answer)) => (from, answer?),
            None => {
                let mut aside = session.aside(true)?;
                let answer = crate::keyframes::quietly(|| -> Result<Value, RemoteError> {
                    while aside.steps() < step {
                        aside.step_recorded()?;
                    }
                    value_now(&mut aside, args)
                })?;
                (0, answer)
            }
        };
        let mut answer = answer;
        answer["played_from"] = json!(from);
        answer["recording"] = json!(true);
        Ok(answer)
    }

    /// Plays the game on its recording to `step`, as nobody's run, and answers there.
    fn played_to(session: &mut Session, step: u64, args: &Args) -> Result<Value, RemoteError> {
        while session.game.time.steps() < step {
            session.game.step(true, frost_profile::Run::Aside)?;
            session.game.sounds.asked.clear();
        }
        value_now(session, args)
    }

    /// `blame.value` of the game as it stands.
    fn value_now(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
        let entity = entity(session, args.text("entity"))?;
        let (component_name, field) = (args.text("component"), args.text("field"));
        let component = component(session.world(), component_name)?;
        let value = session.world().get(entity, component, field).map_err(RemoteError::World)?;
        let since = kept(session)?;
        let runs = session.world().blame(entity, component, field).map_err(RemoteError::World)?;
        let wanted = args.get("history").and_then(Value::as_u64).unwrap_or(0) as usize;
        let history: Vec<Value> =
            (0..runs.len()).rev().take(wanted).map(|at| run_after(session, &runs, at)).collect();
        let writer = last(session, &runs, since);
        Ok(json!({
            "step": session.steps(),
            "entity": id(entity),
            "component": component_name,
            "field": field,
            "value": field_value(&value),
            "since": since.unwrap_or(0),
            "writer": writer,
            "history": history,
        }))
    }

    pub(crate) fn blame_entity(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
        let entity: Entity = entity(session, args.text("entity"))?;
        let since = kept(session)?;
        let made = made(session, entity);
        Ok(json!({
            "step": session.steps(),
            "entity": id(entity),
            "name": session.world().name_of(entity),
            "since": since.unwrap_or(0),
            "made": made,
        }))
    }

    pub(crate) fn blame_gone(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
        let name = args.text("name");
        let since = kept(session)?;
        let world = session.world();
        let alive = world.named(name).is_some();
        let gone = world.last_gone(name).cloned();
        // In words: what went, when, and by whose hand or which scene change.
        let said = gone.as_ref().map(|gone| {
            let by = written(session, gone.writer);
            let at = |by: &Map<String, Value>| match (by.get("file").and_then(Value::as_str), by.get("line"))
            {
                (Some(file), Some(line)) => format!("{file}:{line}"),
                _ => match by.get("kind").and_then(Value::as_str) {
                    Some("client") => {
                        format!("the client {}", by.get("who").and_then(Value::as_str).unwrap_or("a client"))
                    }
                    Some(kind) => format!("the {kind}"),
                    None => "the engine".to_owned(),
                },
            };
            match &gone.scenes {
                Some((from, to)) => {
                    format!("{name} went with {from} at step {}, when {} loaded {to}", gone.step, at(&by))
                }
                None => format!("{name} was despawned at step {} by {}", gone.step, at(&by)),
            }
        });
        let gone = gone.map(|gone| {
            let mut said = written(session, gone.writer);
            said.insert("step".to_owned(), json!(gone.step));
            said.insert("entity".to_owned(), json!(id(gone.entity)));
            let scenes = gone.scenes.map(|(from, to)| json!({"from": from, "to": to}));
            said.insert("scenes".to_owned(), scenes.unwrap_or(Value::Null));
            Value::Object(said)
        });
        Ok(json!({
            "step": session.steps(),
            "name": name,
            "since": since.unwrap_or(0),
            "alive": alive,
            "gone": gone,
            "said": said,
        }))
    }

    pub(crate) fn blame_pixel(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
        let since = kept(session)?;
        let (pixel, drawn) = crate::commands::drawn_at(session, "blame.pixel", args)?;
        let world = session.world();
        let mut hits = Vec::new();
        for drawn in &drawn {
            // What puts it where it is: its place, and its layer among the rest.
            let mut placed = Vec::new();
            for (name, field) in [("Transform", "x"), ("Transform", "y"), (drawn.kind, "layer")] {
                let Some(component) = world.component(name) else { continue };
                let Ok(value) = world.get(drawn.entity, component, field) else { continue };
                let runs = world.blame(drawn.entity, component, field).map_err(RemoteError::World)?;
                placed.push(json!({
                    "component": name,
                    "field": field,
                    "value": field_value(&value),
                    "writer": last(session, &runs, since),
                }));
            }
            // Under a placed parent, the parents' places put it there too.
            let transform = world.component("Transform");
            let (chain, _) = world.parents(drawn.entity);
            for up in chain.into_iter().filter(|up| transform.is_some_and(|t| world.has(*up, t))) {
                let Some(transform) = transform else { break };
                for field in ["x", "y"] {
                    let Ok(value) = world.get(up, transform, field) else { continue };
                    let runs = world.blame(up, transform, field).map_err(RemoteError::World)?;
                    placed.push(json!({
                        "component": "Transform",
                        "field": field,
                        "value": field_value(&value),
                        "writer": last(session, &runs, since),
                        "of": world.name_of(up),
                    }));
                }
            }
            // What frame.at says of it, and who is behind it.
            let mut hit = crate::commands::hit(session, drawn);
            hit["made"] = json!(made(session, drawn.entity));
            hit["placed"] = json!(placed);
            hits.push(hit);
        }
        // In a 3D game, the thing drawn there among them: what frame.at's `drawn` says, who
        // made it, and what puts it there and draws it so.
        let solid = crate::commands::solid::drawn(session, pixel)?;
        if let Some(entity) =
            solid["entity"].as_str().and_then(|id| crate::commands::entity(session, id).ok())
        {
            let world = session.world();
            let mut placed = Vec::new();
            for (name, field) in [
                ("Transform", "x"),
                ("Transform", "y"),
                ("Transform", "z"),
                ("Mesh", "file"),
                (frost_core::POSE, "clip"),
            ] {
                let Some(component) = world.component(name).filter(|component| world.has(entity, *component))
                else {
                    continue;
                };
                let Ok(value) = world.get(entity, component, field) else { continue };
                let runs = world.blame(entity, component, field).map_err(RemoteError::World)?;
                placed.push(json!({
                    "component": name,
                    "field": field,
                    "value": field_value(&value),
                    "writer": last(session, &runs, since),
                }));
            }
            let steps = &session.game.painter.compiled().steps;
            let pass = steps
                .iter()
                .find(|step| step.work == frost_gfx::graph::Work::Meshes)
                .map(|step| step.name.clone());
            let hit = json!({
                "entity": solid["entity"],
                "name": solid["name"],
                "kind": "Mesh",
                "pass": pass,
                "drawn": solid,
                "made": made(session, entity),
                "placed": placed,
            });
            hits = crate::commands::solid::among(session, hits, vec![hit]);
        }
        // The passes of the picture the pixel is of: the frame's, or a view's.
        let view = crate::commands::asked_view(session, "blame.pixel", args)?;
        let frame = session.game.painter.picture(session.world(), view).size;
        let passes = crate::commands::through(session.game.painter.compiled(), frame, pixel);
        Ok(json!({
            "step": session.steps(),
            "x": pixel.0,
            "y": pixel.1,
            "since": since.unwrap_or(0),
            "hits": hits,
            "passes": passes,
        }))
    }
}

#[cfg(feature = "protocol")]
pub(crate) use asked::{blame_entity, blame_gone, blame_on, blame_pixel, blame_value, client, field_writer};
