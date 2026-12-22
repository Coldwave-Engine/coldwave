//! The `[clips]` table of a project file: the animation clips a game's sprites play.

use toml::de::DeValue;

use super::{find, Item, ProjectError, Reader};

/// The words a clip's `order` is written in: first to last, last to first, there and back.
pub(crate) const ORDERS: [&str; 3] = ["forward", "reverse", "pingpong"];

/// One clip as the project file writes it: a run of equal frames on a picture, or frames
/// of an atlas by name.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ClipSpec {
    pub(crate) name: String,
    /// The picture, or empty for the sprite's own.
    pub(crate) image: String,
    /// A frame's width and height, in image pixels.
    pub(crate) frame: (i32, i32),
    /// The first frame's left and top, in image pixels.
    pub(crate) at: (i32, i32),
    pub(crate) count: u32,
    pub(crate) fps: f32,
    pub(crate) looped: bool,
    /// The frame an event is sent on, and its name.
    pub(crate) events: Vec<(u32, String)>,
    /// The event a clip that does not loop sends when it ends, or empty.
    pub(crate) end: String,
    /// The atlas frames it shows as written: names, patterns and ranges, each made into
    /// names when the atlas is loaded ([`frames_named`]). Empty for equal cells.
    pub(crate) frames: Vec<String>,
    /// Its order, by its place in [`ORDERS`].
    pub(crate) order: u8,
    /// The line it is written on, for an error about its frames.
    pub(crate) line: Option<usize>,
    /// A clip of keys: what it moves (`frost_anim`'s `keys.rs`). Empty for a clip of frames.
    pub(crate) keys: Vec<KeysSpec>,
}

/// The keys of one field of one bone, as a clip's `keys` writes them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct KeysSpec {
    pub(crate) bone: String,
    pub(crate) component: String,
    pub(crate) field: String,
    /// Each key's time, in seconds, and the field's value then: a number or a text.
    pub(crate) keys: Vec<(f32, frost_core::Value)>,
}

impl Reader<'_> {
    pub(super) fn clips(&self, item: Item<'_, '_>) -> Result<Vec<ClipSpec>, ProjectError> {
        let mut clips = Vec::new();
        for (name, item) in self.table("clips", item)? {
            let path = format!("clips.{}", name.get_ref());
            let clip = self.table(&path, item)?;
            self.only(clip, &format!("{path}."), &super::keys::names(super::keys::CLIP))?;
            let bad = |key: &str, problem: &str, item: Item<'_, '_>| ProjectError::BadValue {
                path: format!("{path}{key}"),
                problem: problem.to_owned(),
                line: self.line(item.span().start),
            };
            if let Some(keys) = find(clip, "keys") {
                clips.push(self.keyed(name.get_ref(), &path, clip, keys)?);
                continue;
            }
            let pair = |key: &str, low: u64| -> Result<Option<(i32, i32)>, ProjectError> {
                let Some(item) = find(clip, key) else { return Ok(None) };
                let key = format!("{path}.{key}");
                let sides = item.get_ref().as_array().filter(|sides| sides.len() == 2);
                let sides = sides.ok_or_else(|| self.wrong(&key, "a list of two whole numbers", item))?;
                let side = |at: usize| {
                    self.whole(&format!("{key}[{at}]"), &sides[at], low, 16384, "a number of image pixels")
                };
                Ok(Some((side(0)? as i32, side(1)? as i32)))
            };
            let text = |key: &str| match find(clip, key) {
                Some(item) => self.string(&format!("{path}.{key}"), item),
                None => Ok(String::new()),
            };
            let image = text("image")?;
            // Frames of an atlas, by name: a pattern, a range, or a list of names, patterns
            // and ranges.
            let frames = match find(clip, "frames") {
                None => Vec::new(),
                Some(item) => {
                    let key = format!("{path}.frames");
                    let frames = match item.get_ref() {
                        DeValue::String(_) => vec![self.string(&key, item)?],
                        DeValue::Array(_) => self.strings(&key, item)?,
                        _ => {
                            return Err(self.wrong(
                                &key,
                                "a frame's name, a pattern or a range, or a list of them",
                                item,
                            ))
                        }
                    };
                    if frames.is_empty() {
                        return Err(bad(
                            ".frames",
                            "is empty: name the atlas's frames the clip shows, as `frames = \"run_*\"`.",
                            item,
                        ));
                    }
                    // `is_atlas` is the rule; a program without Aseprite files keeps the
                    // test it always had, so its player is the one it was.
                    #[cfg(feature = "aseprite")]
                    let atlas = crate::parts::is_atlas(&image);
                    #[cfg(not(feature = "aseprite"))]
                    let atlas = image.to_ascii_lowercase().ends_with(".atlas.toml");
                    if !atlas {
                        return Err(bad(".frames", "names frames of an atlas, and the clip's `image` is no atlas: give it the `.atlas.toml` file, as `image = \"art/hero.atlas.toml\"`.", item));
                    }
                    if let Some(key) =
                        ["frame", "at", "count"].into_iter().find(|key| find(clip, key).is_some())
                    {
                        return Err(bad(&format!(".{key}"), "is for a clip of equal cells on a picture; a clip of an atlas's `frames` has none.", find(clip, key).unwrap_or(item)));
                    }
                    frames
                }
            };
            let frame = match frames.is_empty() {
                true => pair("frame", 1)?.ok_or_else(|| {
                    bad("", "has no `frame`: the width and height of one frame in image pixels, as `frame = [16, 16]`, or `frames`: frames of an atlas by name.", item)
                })?,
                false => (0, 0),
            };
            let count = match find(clip, "count") {
                Some(item) => {
                    self.whole(&format!("{path}.count"), item, 1, 4096, "a number of frames")? as u32
                }
                None => 1,
            };
            let order = match find(clip, "order") {
                None => 0,
                Some(item) => {
                    let said = self.string(&format!("{path}.order"), item)?;
                    ORDERS.iter().position(|word| *word == said).ok_or_else(|| {
                        bad(
                            ".order",
                            "is the order its frames are shown in: \"forward\", \"reverse\" or \"pingpong\".",
                            item,
                        )
                    })? as u8
                }
            };
            let fps = match find(clip, "fps").map(|item| (item, item.get_ref())) {
                None => 10.0,
                Some((_, DeValue::Float(fps))) => fps.as_str().parse().unwrap_or(0.0),
                Some((_, DeValue::Integer(fps))) => fps.as_str().parse().unwrap_or(0.0),
                Some((item, _)) => return Err(self.wrong(&format!("{path}.fps"), "a number", item)),
            };
            if !(fps > 0.0 && fps <= 240.0) {
                let item = find(clip, "fps").unwrap_or(item);
                return Err(bad(
                    ".fps",
                    "is how many frames show in a second: more than 0, and 240 at most.",
                    item,
                ));
            }
            let looped = match find(clip, "loop") {
                Some(item) => item
                    .get_ref()
                    .as_bool()
                    .ok_or_else(|| self.wrong(&format!("{path}.loop"), "true or false", item))?,
                None => true,
            };
            let mut events = Vec::new();
            if let Some(item) = find(clip, "events") {
                let key = format!("{path}.events");
                let list =
                    item.get_ref().as_array().ok_or_else(|| self.wrong(&key, "a list of tables", item))?;
                for (at, item) in list.iter().enumerate() {
                    let key = format!("{key}[{at}]");
                    let event = self.table(&key, item)?;
                    self.only(event, &format!("{key}."), &super::keys::names(super::keys::CLIP_EVENT))?;
                    let (Some(on), Some(named)) = (find(event, "frame"), find(event, "name")) else {
                        return Err(bad(
                            &format!(".events[{at}]"),
                            "needs a `frame` and a `name`: the event's name, and the frame it is sent on.",
                            item,
                        ));
                    };
                    // A clip of an atlas's frames is held to how many it has once they are named.
                    let most = if frames.is_empty() { u64::from(count) - 1 } else { 4095 };
                    let on = self.whole(
                        &format!("{key}.frame"),
                        on,
                        0,
                        most,
                        "a frame of this clip, counted from 0,",
                    )?;
                    events.push((on as u32, self.string(&format!("{key}.name"), named)?));
                }
            }
            let end = text("end")?;
            if looped && !end.is_empty() {
                let item = find(clip, "end").unwrap_or(item);
                return Err(bad(".end", "is sent when a clip ends, and this clip loops. Add `loop = false`, or send the event from a frame with `events`.", item));
            }
            clips.push(ClipSpec {
                name: name.get_ref().to_string(),
                image,
                frame,
                at: pair("at", 0)?.unwrap_or((0, 0)),
                count: if frames.is_empty() { count } else { 0 },
                fps,
                looped,
                events,
                end,
                frames,
                order,
                line: self.line(item.span().start),
                keys: Vec::new(),
            });
        }
        Ok(clips)
    }

    /// A clip of keys at `path`: its `keys`, each a bone's `field` (`"Rotation.angle"`) at
    /// the times `at` (from 0, growing) taking the values `to`; whether it loops and the
    /// event it sends at its end. It is one frame as long as its last key.
    fn keyed(
        &self,
        name: &str,
        path: &str,
        clip: super::Table<'_, '_>,
        item: Item<'_, '_>,
    ) -> Result<ClipSpec, ProjectError> {
        let bad = |key: String, problem: &str, item: Item<'_, '_>| ProjectError::BadValue {
            path: key,
            problem: problem.to_owned(),
            line: self.line(item.span().start),
        };
        let frames = ["image", "frame", "at", "count", "fps", "events", "frames", "order"];
        if let Some((key, item)) = frames.iter().find_map(|key| Some((key, find(clip, key)?))) {
            return Err(bad(
                format!("{path}.{key}"),
                "is for a clip of frames; a clip of `keys` moves bones, and is as long as its last key.",
                item,
            ));
        }
        let key = format!("{path}.keys");
        let list = item.get_ref().as_array().ok_or_else(|| self.wrong(&key, "a list of tables", item))?;
        let mut keys = Vec::new();
        for (at, item) in list.iter().enumerate() {
            let key = format!("{key}[{at}]");
            let table = self.table(&key, item)?;
            self.only(table, &format!("{key}."), &super::keys::names(super::keys::CLIP_KEYS))?;
            let needs = "needs a `bone`, a `field` (as \"Rotation.angle\"), the times `at` and the values `to`: `{ bone = \"arm\", field = \"Rotation.angle\", at = [0, 0.5, 1], to = [0, 40, 0] }`.";
            let [Some(bone), Some(field), Some(times), Some(values)] =
                ["bone", "field", "at", "to"].map(|name| find(table, name))
            else {
                return Err(bad(key, needs, item));
            };
            let field_key = format!("{key}.field");
            let written = self.string(&field_key, field)?;
            let Some((component, field)) = written.split_once('.') else {
                return Err(bad(
                    field_key,
                    "is a component and its field, as \"Rotation.angle\" or \"Transform.x\".",
                    field,
                ));
            };
            let numbers = |name: &str, item: Item<'_, '_>| -> Result<Vec<f32>, ProjectError> {
                let key = format!("{key}.{name}");
                let list =
                    item.get_ref().as_array().ok_or_else(|| self.wrong(&key, "a list of numbers", item))?;
                list.iter().enumerate().map(|(at, item)| self.number(&format!("{key}[{at}]"), item)).collect()
            };
            // The values: numbers, or texts (a slot's picture), all of one kind.
            let texts = values
                .get_ref()
                .as_array()
                .and_then(|list| list.first())
                .is_some_and(|first| first.get_ref().as_str().is_some());
            let values: Vec<frost_core::Value> = match texts {
                true => self
                    .strings(&format!("{key}.to"), values)?
                    .into_iter()
                    .map(frost_core::Value::Str)
                    .collect(),
                false => numbers("to", values)?.into_iter().map(frost_core::Value::F32).collect(),
            };
            let times = numbers("at", times)?;
            let growing = times.first() == Some(&0.0) && times.windows(2).all(|two| two[0] < two[1]);
            if !growing || times.len() != values.len() {
                return Err(bad(
                    key,
                    "has its keys' times in `at`, from 0 and growing, and as many values in `to`.",
                    item,
                ));
            }
            let bone = self.string(&format!("{key}.bone"), bone)?;
            let (component, field) = (component.to_owned(), field.to_owned());
            keys.push(KeysSpec { bone, component, field, keys: times.into_iter().zip(values).collect() });
        }
        let seconds = keys.iter().filter_map(|keys| keys.keys.last()).map(|(at, _)| *at).fold(0.0, f32::max);
        if seconds <= 0.0 {
            return Err(bad(
                key,
                "has no key past 0 seconds: a clip of keys lasts until its last key.",
                item,
            ));
        }
        let looped = match find(clip, "loop") {
            Some(item) => item
                .get_ref()
                .as_bool()
                .ok_or_else(|| self.wrong(&format!("{path}.loop"), "true or false", item))?,
            None => true,
        };
        let end = match find(clip, "end") {
            Some(item) if looped => {
                return Err(bad(
                    format!("{path}.end"),
                    "is sent when a clip ends, and this clip loops. Add `loop = false`.",
                    item,
                ))
            }
            Some(item) => self.string(&format!("{path}.end"), item)?,
            None => String::new(),
        };
        Ok(ClipSpec {
            name: name.to_owned(),
            image: String::new(),
            frame: (0, 0),
            at: (0, 0),
            count: 1,
            fps: 1.0 / seconds,
            looped,
            events: Vec::new(),
            end,
            frames: Vec::new(),
            order: 0,
            line: self.line(item.span().start),
            keys,
        })
    }
}

/// The names of an atlas's frames a clip's `frames` says, in its order, from `names` (the
/// atlas's frames): a name as it is; a pattern (`*` any run of a name) its matches, as a
/// person counts them (`run_9` before `run_10`); a range (`run_2..5`, or `run_5..2`
/// backwards) each name from the first to the last, the number's zeros kept as the first
/// has them. Or why it cannot, as the end of a sentence about the clip's `frames`.
pub(crate) fn frames_named(said: &[String], names: &[&str]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let known = |name: &str| -> Result<String, String> {
        match names.contains(&name) {
            true => Ok(name.to_owned()),
            false => {
                let mut near: Vec<(usize, &str)> =
                    names.iter().map(|known| (frost_core::meant::distance(name, known), *known)).collect();
                near.sort();
                let near: Vec<String> =
                    near.into_iter().take(3).map(|(_, known)| format!("\"{known}\"")).collect();
                Err(format!(
                    "names \"{name}\", which the atlas has not; the nearest it has: {}",
                    near.join(", ")
                ))
            }
        }
    };
    for entry in said {
        if let Some((first, last)) = entry.split_once("..") {
            let digits = first.len() - first.trim_end_matches(|c: char| c.is_ascii_digit()).len();
            let prefix = &first[..first.len() - digits];
            let last = last.strip_prefix(prefix).unwrap_or(last);
            let (Ok(from), Ok(to)) = (first[prefix.len()..].parse::<u32>(), last.parse::<u32>()) else {
                return Err(format!("has \"{entry}\", which is no range: a name that ends in a number, `..` and the last number, as \"run_2..5\""));
            };
            if from.abs_diff(to) >= 4096 {
                return Err(format!("has \"{entry}\", a range of more than 4096 frames"));
            }
            let numbers: Vec<u32> =
                if from <= to { (from..=to).collect() } else { (to..=from).rev().collect() };
            for number in numbers {
                out.push(known(&format!("{prefix}{number:0digits$}"))?);
            }
        } else if entry.contains('*') {
            let mut found: Vec<&str> =
                names.iter().copied().filter(|name| frost_assets::pattern::fits(entry, name)).collect();
            if found.is_empty() {
                return Err(format!("has the pattern \"{entry}\", which matches no frame of the atlas"));
            }
            found.sort_by(|a, b| frost_assets::pattern::natural(a, b));
            out.extend(found.into_iter().map(str::to_owned));
        } else {
            out.push(known(entry)?);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::frames_named;

    #[test]
    fn a_clip_names_frames_by_name_pattern_and_range() {
        let names = ["idle", "run_0", "run_1", "run_10", "run_2", "run_9", "walk_01", "walk_02", "walk_03"];
        let named =
            |said: &[&str]| frames_named(&said.iter().map(|s| s.to_string()).collect::<Vec<_>>(), &names);
        assert_eq!(
            named(&["run_*"]).unwrap(),
            ["run_0", "run_1", "run_2", "run_9", "run_10"],
            "as a person counts"
        );
        assert_eq!(named(&["walk_01..03"]).unwrap(), ["walk_01", "walk_02", "walk_03"], "zeros kept");
        assert_eq!(named(&["run_2..0"]).unwrap(), ["run_2", "run_1", "run_0"], "backwards");
        assert_eq!(named(&["run_0..run_2"]).unwrap(), ["run_0", "run_1", "run_2"], "the last named whole");
        assert_eq!(
            named(&["idle", "run_1", "idle"]).unwrap(),
            ["idle", "run_1", "idle"],
            "a name twice is shown twice"
        );
        assert!(named(&["jump_*"]).unwrap_err().contains("matches no frame"));
        assert_eq!(
            named(&["rnu_1"]).unwrap_err(),
            "names \"rnu_1\", which the atlas has not; the nearest it has: \"run_1\", \"run_0\", \"run_10\""
        );
        assert!(named(&["run_0..3"]).unwrap_err().contains("\"run_3\""), "a range through a name it has not");
        assert!(named(&["idle..3"]).unwrap_err().contains("no range"));
    }
}

#[cfg(test)]
mod keyed {
    use crate::project::parse;

    #[test]
    fn a_clip_of_keys_is_one_frame_as_long_as_its_last_key_and_says_what_it_lacks() {
        let with = |clip: &str| format!("scene = \"a\"\n[clips]\nwave = {clip}\n");
        let wave = "{ loop = false, end = \"waved\", keys = [{ bone = \"arm\", field = \"Rotation.angle\", at = [0, 0.5, 2], to = [0, 40, 0] }] }";
        let clips = parse(&with(wave)).unwrap().unwrap().clips;
        let clip = &clips[0];
        assert_eq!((clip.count, clip.fps, clip.looped, clip.end.as_str()), (1, 0.5, false, "waved"));
        let keys = &clip.keys[0];
        assert_eq!(
            (keys.bone.as_str(), keys.component.as_str(), keys.field.as_str()),
            ("arm", "Rotation", "angle")
        );
        let number = frost_core::Value::F32;
        assert_eq!(keys.keys, [(0.0, number(0.0)), (0.5, number(40.0)), (2.0, number(0.0))]);
        // A slot's picture: keys of text.
        let slot = "{ keys = [{ bone = \"hand\", field = \"Sprite.frame\", at = [0, 1], to = [\"open\", \"fist\"] }] }";
        let texts = &parse(&with(slot)).unwrap().unwrap().clips[0].keys[0].keys;
        assert_eq!(texts[1], (1.0, frost_core::Value::Str("fist".into())));
        let refused = |clip: &str| parse(&with(clip)).unwrap_err().to_string();
        let framed = refused("{ fps = 8, keys = [] }");
        assert!(framed.contains("clips.wave.fps") && framed.contains("clip of frames"), "{framed}");
        let late = refused(
            "{ keys = [{ bone = \"arm\", field = \"Rotation.angle\", at = [0.5, 1], to = [0, 1] }] }",
        );
        assert!(late.contains("from 0 and growing"), "{late}");
        let whole = refused("{ keys = [{ bone = \"arm\", field = \"angle\", at = [0, 1], to = [0, 1] }] }");
        assert!(whole.contains("clips.wave.keys[0].field"), "{whole}");
    }
}
