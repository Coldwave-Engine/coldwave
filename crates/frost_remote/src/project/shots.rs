//! The `shots` list of a project file: the frames a game is judged by, each a name and the
//! step it is taken after, with `overlay = "physics"` for the colliders drawn over it and
//! `player` for whose picture it is.

use super::{find, input::MOST_PLAYERS, keys, Item, ProjectError, Reader, Shot};

impl Reader<'_> {
    pub(super) fn shots(&self, item: Item<'_, '_>) -> Result<Vec<Shot>, ProjectError> {
        let list = item.get_ref().as_array().ok_or_else(|| self.wrong("shots", "a list of tables", item))?;
        let mut shots: Vec<Shot> = Vec::new();
        for (at, item) in list.iter().enumerate() {
            let path = format!("shots[{at}]");
            let shot = self.table(&path, item)?;
            self.only(shot, &format!("{path}."), &keys::names(keys::SHOT))?;
            let bad = |problem: &str, item: Item<'_, '_>| ProjectError::BadValue {
                path: format!("{path}.name"),
                problem: problem.to_owned(),
                line: self.line(item.span().start),
            };
            let named = find(shot, "name")
                .ok_or_else(|| bad("is missing: a shot has a `name` and a `step`.", item))?;
            let name = self.string(&format!("{path}.name"), named)?;
            let plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_';
            if name.is_empty() || !name.bytes().all(plain) {
                return Err(bad(
                    "names the shot's picture file, so it is letters, digits, `-` and `_` only.",
                    named,
                ));
            }
            if shots.iter().any(|shot| shot.name == name) {
                return Err(bad("is the name of an earlier shot. Give each shot its own.", named));
            }
            let step = find(shot, "step")
                .ok_or_else(|| bad("has no `step` beside it: the step the shot is taken after.", named))?;
            let step = self.whole(&format!("{path}.step"), step, 0, u64::from(u32::MAX), "a step")?;
            let overlay = match find(shot, "overlay") {
                None => false,
                Some(item) => match self.string(&format!("{path}.overlay"), item)?.as_str() {
                    "physics" => true,
                    other => {
                        return Err(ProjectError::BadValue {
                            path: format!("{path}.overlay"),
                            problem: format!("is \"{other}\". The one overlay is \"physics\": the colliders, joints and contacts drawn over the frame. Leave the key out for the frame alone."),
                            line: self.line(item.span().start),
                        })
                    }
                },
            };
            let player = find(shot, "player").map_or(Ok(0), |item| {
                self.whole(&format!("{path}.player"), item, 0, MOST_PLAYERS - 1, "a player")
            })?;
            shots.push(Shot { name, step, overlay, player: player as u8 });
        }
        shots.sort_by_key(|shot| shot.step);
        Ok(shots)
    }
}
