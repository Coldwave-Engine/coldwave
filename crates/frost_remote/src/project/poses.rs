//! The `[poses]` table of a project file: what a model's clip sends as it plays, as a 2D
//! clip's `events` do: `walk = { seconds = 1.0, events = [{ at = 0.25, name = "step" }] }`.
//! The clip's length and whether it goes round (`loop`, true unless said) are written
//! here, so a step needs no model to send them. An entry with `clips` is a blend of them:
//! `move = { by = "Gait.speed", clips = { idle = 0, walk = 1.4, run = 4 } }`.
//!
//! And the `[acts]` table: each set of acts' states, the clip or blend each plays, and the
//! transitions between them with their conditions (`frost_core::Acts`).

use frost_core::{Acts, Blend, Go, PoseEvents, State, When};

use super::{find, Item, ProjectError, Reader, Table};

/// The blends of `[poses]`, the acts of `[acts]`, the clips borrowed from another model
/// file (`[poses]` `from`) and the names a borrowed clip's joints have in the models that
/// play it (`[rigs]`), in name order.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Acting {
    pub(crate) blends: Vec<Blend>,
    pub(crate) acts: Vec<Acts>,
    /// Each borrowed clip and the model file it is borrowed from.
    pub(crate) borrowed: Vec<(String, String)>,
    /// Each model file clips are borrowed from, and its joints' names in the borrowers:
    /// pairs of its name and theirs.
    pub(crate) rigs: Vec<(String, Vec<(String, String)>)>,
}

impl Reader<'_> {
    fn bad(&self, path: &str, problem: &str, item: Item<'_, '_>) -> ProjectError {
        ProjectError::BadValue {
            path: path.to_owned(),
            problem: problem.to_owned(),
            line: self.line(item.span().start),
        }
    }

    /// `[poses]` and `[acts]` of the project's `root`.
    pub(super) fn poses(
        &self,
        root: Table<'_, '_>,
        sprites: &[&str],
    ) -> Result<(Vec<PoseEvents>, Acting), ProjectError> {
        let mut poses = Vec::new();
        let mut acting = Acting::default();
        let entries = match find(root, "poses") {
            Some(item) => self.table("poses", item)?.iter().collect(),
            None => Vec::new(),
        };
        for (name, item) in entries {
            let path = format!("poses.{}", name.get_ref());
            let clip = self.table(&path, item)?;
            self.only(clip, &format!("{path}."), &super::keys::names(super::keys::POSE))?;
            if find(clip, "clips").is_some() {
                acting.blends.push(self.blend(name.get_ref(), &path, clip, item)?);
                continue;
            }
            if let Some(by) = find(clip, "by").or_else(|| find(clip, "phase_by")) {
                return Err(self.bad(
                    &format!("{path}.by"),
                    "is what a blend's clips are placed by: give it `clips` too.",
                    by,
                ));
            }
            let Some(seconds) = find(clip, "seconds") else {
                return Err(self.bad(&path, "has no `seconds`: how long the model's clip lasts, as `seconds = 1.0` (assets.picture says it), or `clips` to blend clips.", item));
            };
            let seconds = self.number(&format!("{path}.seconds"), seconds)?;
            if !(seconds > 0.0 && seconds <= 3600.0) {
                return Err(self.bad(
                    &format!("{path}.seconds"),
                    "is how long the clip lasts: more than 0.",
                    find(clip, "seconds").unwrap_or(item),
                ));
            }
            let looped = match find(clip, "loop") {
                Some(item) => item
                    .get_ref()
                    .as_bool()
                    .ok_or_else(|| self.wrong(&format!("{path}.loop"), "true or false", item))?,
                None => true,
            };
            let speed = match find(clip, "speed") {
                Some(item) => {
                    let speed = self.number(&format!("{path}.speed"), item)?;
                    if !(speed.is_finite() && speed >= 0.0) {
                        return Err(self.bad(
                            &format!("{path}.speed"),
                            "is the metres a second over the ground the clip's feet stand still at: 0 or more.",
                            item,
                        ));
                    }
                    speed
                }
                None => 0.0,
            };
            let mut events = Vec::new();
            if let Some(item) = find(clip, "events") {
                let key = format!("{path}.events");
                let list =
                    item.get_ref().as_array().ok_or_else(|| self.wrong(&key, "a list of tables", item))?;
                for (at, item) in list.iter().enumerate() {
                    let key = format!("{key}[{at}]");
                    let event = self.table(&key, item)?;
                    self.only(event, &format!("{key}."), &super::keys::names(super::keys::POSE_EVENT))?;
                    let (Some(when), Some(named)) = (find(event, "at"), find(event, "name")) else {
                        return Err(self.bad(
                            &key,
                            "needs an `at` and a `name`: the event's name, and the moment of the clip it is sent at, in seconds.",
                            item,
                        ));
                    };
                    let when_number = self.number(&format!("{key}.at"), when)?;
                    if !(0.0..=seconds).contains(&when_number) {
                        return Err(self.bad(
                            &format!("{key}.at"),
                            "is a moment of the clip: from 0 to its `seconds`.",
                            when,
                        ));
                    }
                    events.push((when_number, self.string(&format!("{key}.name"), named)?));
                }
            }
            if let Some(from) = find(clip, "from") {
                let file = self.string(&format!("{path}.from"), from)?;
                if file.is_empty() {
                    return Err(self.bad(
                        &format!("{path}.from"),
                        "is the model file the clip is borrowed from: name one.",
                        from,
                    ));
                }
                acting.borrowed.push((name.get_ref().to_string(), file));
            }
            let root = match find(clip, "root") {
                Some(item) => self.string(&format!("{path}.root"), item)?,
                None => String::new(),
            };
            poses.push(PoseEvents { clip: name.get_ref().to_string(), seconds, looped, events, speed, root });
        }
        // A blend's clips play in step, each at the same part of its length: the step
        // needs every one's length, which `[poses]` says.
        for blend in &acting.blends {
            let item = find(root, "poses").expect("a blend is in [poses]");
            let moves =
                blend.clips.iter().any(|(clip, _)| poses.iter().any(|s| s.clip == *clip && s.speed > 0.0));
            if blend.phase_by.is_some() && !moves {
                return Err(self.bad(
                    &format!("poses.{}.phase_by", blend.name),
                    "goes round by the ground, over the stride of its clips: give the ones that go somewhere the `speed` they were made at, as `walk = { seconds = 1.0, speed = 1.4 }`.",
                    find(root, "poses").expect("a blend is in [poses]"),
                ));
            }
            for (clip, _) in &blend.clips {
                if !poses.iter().any(|said| said.clip == *clip) {
                    return Err(self.bad(
                        &format!("poses.{}.clips.{clip}", blend.name),
                        &format!("is a clip of the model with no `[poses] {clip} = {{ seconds = ... }}`: a blend plays its clips in step, so the step needs each one's length (assets.picture says it)."),
                        item,
                    ));
                }
            }
        }
        if let Some(item) = find(root, "rigs") {
            for (file, item) in self.table("rigs", item)? {
                let path = format!("rigs.{}", file.get_ref());
                let mut names = Vec::new();
                for (theirs, own) in self.table(&path, item)? {
                    names.push((
                        theirs.get_ref().to_string(),
                        self.string(&format!("{path}.{}", theirs.get_ref()), own)?,
                    ));
                }
                acting.rigs.push((file.get_ref().to_string(), names));
            }
        }
        if let Some(item) = find(root, "acts") {
            for (name, item) in self.table("acts", item)? {
                let path = format!("acts.{}", name.get_ref());
                let timed = (&poses[..], &acting.blends[..], sprites);
                acting.acts.push(self.acts(name.get_ref(), &path, item, timed)?);
            }
        }
        Ok((poses, acting))
    }

    /// One blend of `[poses]`: its clips at their points, and the fields they are placed by.
    fn blend(
        &self,
        name: &str,
        path: &str,
        table: Table<'_, '_>,
        item: Item<'_, '_>,
    ) -> Result<Blend, ProjectError> {
        for key in ["seconds", "loop", "events", "from", "speed", "root"] {
            if let Some(found) = find(table, key) {
                return Err(self.bad(
                    &format!("{path}.{key}"),
                    "is a clip's: a blend's clips each say theirs in `[poses]`.",
                    found,
                ));
            }
        }
        let mut by = Vec::new();
        if let Some(found) = find(table, "by") {
            let key = format!("{path}.by");
            let names = match found.get_ref().as_str() {
                Some(one) => vec![one.to_owned()],
                None => self.strings(&key, found)?,
            };
            for named in &names {
                let field =
                    named.split_once('.').filter(|(c, f)| !c.is_empty() && !f.is_empty() && !f.contains('.'));
                let Some((component, field)) = field else {
                    return Err(self.bad(
                        &key,
                        "names fields as `Comp.field`, one or two: `by = \"Gait.speed\"`.",
                        found,
                    ));
                };
                by.push((component.to_owned(), field.to_owned()));
            }
            if !(1..=2).contains(&by.len()) {
                return Err(self.bad(
                    &key,
                    "is one field or two: a blend is by one number or by two.",
                    found,
                ));
            }
        }
        let phase_by = match find(table, "phase_by") {
            Some(found) => {
                let key = format!("{path}.phase_by");
                let named = self.string(&key, found)?;
                let field =
                    named.split_once('.').filter(|(c, f)| !c.is_empty() && !f.is_empty() && !f.contains('.'));
                let Some((component, field)) = field else {
                    return Err(self.bad(
                        &key,
                        "names the field of metres a second the blend goes round by, as `Comp.field`: `phase_by = \"Gait.speed\"`.",
                        found,
                    ));
                };
                Some((component.to_owned(), field.to_owned()))
            }
            None => None,
        };
        let key = format!("{path}.clips");
        let clips_item = find(table, "clips").expect("a blend has clips");
        let mut clips: Vec<(String, [f32; 2])> = Vec::new();
        let mut numbers = None;
        for (clip, at) in self.table(&key, clips_item)? {
            let key = format!("{key}.{}", clip.get_ref());
            let point: Vec<f32> = match at.get_ref().as_array() {
                Some(list) => list
                    .iter()
                    .enumerate()
                    .map(|(i, n)| self.number(&format!("{key}[{i}]"), n))
                    .collect::<Result<_, _>>()?,
                None => vec![self.number(&key, at)?],
            };
            if !(1..=2).contains(&point.len()) || numbers.is_some_and(|n| n != point.len()) {
                return Err(self.bad(
                    &key,
                    "is where the clip is placed: one number, or two, as every clip of the blend is.",
                    at,
                ));
            }
            numbers = Some(point.len());
            let point = [point[0], point.get(1).copied().unwrap_or(0.0)];
            if clips.iter().any(|(_, other)| *other == point) {
                return Err(self.bad(
                    &key,
                    "is where another clip of the blend is: give each its own place.",
                    at,
                ));
            }
            clips.push((clip.get_ref().to_string(), point));
        }
        if clips.is_empty() {
            return Err(self.bad(
                &key,
                "names no clip: write `clips = { idle = 0, walk = 1.4 }`.",
                clips_item,
            ));
        }
        if !by.is_empty() && numbers != Some(by.len()) {
            return Err(self.bad(
                &format!("{path}.by"),
                "names as many fields as each clip's place has numbers.",
                find(table, "by").unwrap_or(item),
            ));
        }
        Ok(Blend { name: name.to_owned(), by, clips, phase_by })
    }

    /// One set of `[acts]`: its states, their transitions and where it starts.
    fn acts(
        &self,
        name: &str,
        path: &str,
        item: Item<'_, '_>,
        (poses, blends, sprites): (&[PoseEvents], &[Blend], &[&str]),
    ) -> Result<Acts, ProjectError> {
        let table = self.table(path, item)?;
        self.only(table, &format!("{path}."), &super::keys::names(super::keys::ACTS))?;
        let Some(states_item) = find(table, "states") else {
            return Err(self.bad(
                path,
                "has no `states`: write `states.stand = { clip = \"idle\" }`, one a state.",
                item,
            ));
        };
        let mut acts = Acts { name: name.to_owned(), ..Acts::default() };
        let mut written = Vec::new();
        for (state, item) in self.table(&format!("{path}.states"), states_item)? {
            let key = format!("{path}.states.{}", state.get_ref());
            let table = self.table(&key, item)?;
            self.only(table, &format!("{key}."), &super::keys::names(super::keys::STATE))?;
            let text = |field: &str| {
                find(table, field).map(|item| self.string(&format!("{key}.{field}"), item)).transpose()
            };
            let speed =
                find(table, "speed").map(|item| self.number(&format!("{key}.speed"), item)).transpose()?;
            if speed.is_some_and(|speed| speed < 0.0) {
                return Err(self.bad(
                    &format!("{key}.speed"),
                    "is how fast the state's clip plays: 0 or more.",
                    item,
                ));
            }
            let clip = text("clip")?.unwrap_or_else(|| state.get_ref().to_string());
            let go = match find(table, "go") {
                Some(item) => self.gos(&format!("{key}.go"), item)?,
                None => Vec::new(),
            };
            // A model's clip says its length in `[poses]`; a sprite's clip (`[clips]`, or an
            // Aseprite file's tag, `FILE/TAG`, made a clip as the file loads) knows its own.
            let timed = blends.iter().any(|b| b.name == clip)
                || poses.iter().any(|p| p.clip == clip)
                || sprites.contains(&clip.as_str())
                || clip.contains('/');
            if let Some((at, _)) = go.iter().enumerate().find(|(_, go)| go.when.contains(&When::Done)) {
                if !timed {
                    return Err(self.bad(
                        &format!("{key}.go[{at}].when"),
                        &format!("says `done`, which needs the clip's length: write `[poses] {clip} = {{ seconds = ... }}` for a model's clip, or declare it under `[clips]` for a sprite's."),
                        item,
                    ));
                }
            }
            let send = text("send")?.unwrap_or_default();
            written.push((key, item));
            acts.states.push(State {
                name: state.get_ref().to_string(),
                clip,
                speed: speed.unwrap_or(1.0),
                send,
                go,
            });
        }
        if let Some(found) = find(table, "any") {
            acts.any = self.gos(&format!("{path}.any"), found)?;
            if acts.any.iter().any(|go| go.when.contains(&When::Done)) {
                return Err(self.bad(
                    &format!("{path}.any"),
                    "says `done`, which is of the state left: write it in that state's `go`.",
                    found,
                ));
            }
        }
        let start = find(table, "start");
        acts.start = match start {
            Some(item) => self.string(&format!("{path}.start"), item)?,
            None => acts.states.first().map(|s| s.name.clone()).unwrap_or_default(),
        };
        if acts.state(&acts.start).is_none() {
            return Err(self.bad(
                &format!("{path}.start"),
                "names no state of these acts.",
                start.unwrap_or(item),
            ));
        }
        let own = acts.states.iter().zip(&written).flat_map(|(state, (key, item))| {
            state.go.iter().enumerate().map(move |(at, go)| (format!("{key}.go[{at}].to"), *item, go))
        });
        let any = acts.any.iter().enumerate().map(|(at, go)| (format!("{path}.any[{at}].to"), item, go));
        if let Some((key, item, go)) = own.chain(any).find(|(_, _, go)| acts.state(&go.to).is_none()) {
            return Err(self.bad(
                &key,
                &format!("goes to `{}`, which is no state of these acts.", go.to),
                item,
            ));
        }
        Ok(acts)
    }

    /// A list of transitions: `[{ to = "jump", when = "on jump", fade = 0.1 }]`.
    fn gos(&self, path: &str, item: Item<'_, '_>) -> Result<Vec<Go>, ProjectError> {
        let list = item.get_ref().as_array().ok_or_else(|| self.wrong(path, "a list of tables", item))?;
        let mut gos = Vec::new();
        for (at, item) in list.iter().enumerate() {
            let key = format!("{path}[{at}]");
            let go = self.table(&key, item)?;
            self.only(go, &format!("{key}."), &super::keys::names(super::keys::GO))?;
            let Some(to) = find(go, "to") else {
                return Err(self.bad(&key, "has no `to`: the state it goes to.", item));
            };
            let to = self.string(&format!("{key}.to"), to)?;
            let mut when = Vec::new();
            if let Some(found) = find(go, "when") {
                let written = match found.get_ref().as_str() {
                    Some(one) => vec![one.to_owned()],
                    None => self.strings(&format!("{key}.when"), found)?,
                };
                for text in written {
                    when.push(
                        When::parse(&text)
                            .map_err(|problem| self.bad(&format!("{key}.when"), &problem, found))?,
                    );
                }
            }
            let fade = find(go, "fade")
                .map(|item| self.number(&format!("{key}.fade"), item))
                .transpose()?
                .unwrap_or(0.0);
            if fade < 0.0 {
                return Err(self.bad(
                    &format!("{key}.fade"),
                    "is the seconds it fades over: 0 or more.",
                    item,
                ));
            }
            gos.push(Go { to, when, fade });
        }
        Ok(gos)
    }
}
