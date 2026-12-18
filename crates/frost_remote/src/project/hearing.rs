//! The `[sound]` table of a project file: in a 3D game, how far a sound played at a thing
//! is heard. Whole within `near` metres of the camera that sees, nothing past `far`, and
//! evenly between; a play's own `near` and `far` win over these. And `limit`, in any
//! game: what the sum of everything heard is held under by the mixer's limiter.

use super::{find, Item, Project, ProjectError, Reader};

pub(crate) use frost_core::HEARING;

impl Reader<'_> {
    /// Reads the `[sound]` table into `project`.
    pub(super) fn hearing(&self, item: Item<'_, '_>, project: &mut Project) -> Result<(), ProjectError> {
        let sound = self.table("sound", item)?;
        self.only(sound, "sound.", &super::keys::names(super::keys::SOUND))?;
        let (mut near, mut far) = HEARING;
        let mut line = 0;
        for (key, value) in [("near", &mut near), ("far", &mut far)] {
            if let Some(item) = find(sound, key) {
                *value = self.number(&format!("sound.{key}"), item)?;
                line = self.line(item.span().start).unwrap_or(0);
                if !(value.is_finite() && *value >= 0.0) {
                    return Err(ProjectError::BadValue {
                        path: format!("sound.{key}"),
                        problem: format!("is {value}, but it is a distance in metres: 0 or more."),
                        line: Some(line),
                    });
                }
            }
        }
        if far <= near {
            return Err(ProjectError::BadValue {
                path: "sound.far".to_owned(),
                problem: format!(
                    "is {far} and `near` is {near}: a sound is heard whole within `near` and fades to nothing at `far`, so `far` is the larger."
                ),
                line: Some(line),
            });
        }
        project.hearing = (near, far);
        if let Some(item) = find(sound, "limit") {
            let limit = self.number("sound.limit", item)?;
            if !(limit > 0.0 && limit <= 1.0) {
                return Err(ProjectError::BadValue {
                    path: "sound.limit".to_owned(),
                    problem: format!(
                        "is {limit}, but it is a part of full scale, over 0 and at most 1: 0.8 leaves a little room under what a machine can play. Leave it out for no limiter."
                    ),
                    line: self.line(item.span().start),
                });
            }
            // Read and refused alike in every program; kept by one that has sound.
            #[cfg(feature = "audio")]
            {
                project.limit = limit;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::HEARING;

    #[test]
    fn a_game_says_how_far_its_sounds_are_heard_or_has_two_and_thirty_metres() {
        let heard = |text: &str| {
            parse(&format!("scene = \"a.toml\"\n{text}")).map(|project| project.unwrap().hearing)
        };
        assert_eq!(heard(""), Ok(HEARING));
        assert_eq!(heard("[sound]\nnear = 1\nfar = 12\n"), Ok((1.0, 12.0)));
        assert_eq!(heard("[sound]\nfar = 50\n"), Ok((2.0, 50.0)));
        let wrong = heard("[sound]\nnear = 9\nfar = 3\n").unwrap_err();
        assert!(wrong.to_string().contains("sound.far"), "{wrong}");
        assert!(heard("[sound]\nloud = 1\n").is_err(), "an unknown key is refused by name");
        // And what everything heard is held under: none unless the game says.
        #[cfg(feature = "audio")]
        {
            let limit = |text: &str| parse(&format!("scene = \"a.toml\"\n{text}")).unwrap().unwrap().limit;
            assert_eq!((limit(""), limit("[sound]\nlimit = 0.8\n")), (0.0, 0.8));
        }
        for wrong in ["0", "1.5", "-0.5"] {
            let said = heard(&format!("[sound]\nlimit = {wrong}\n")).unwrap_err().to_string();
            assert!(said.contains("sound.limit"), "{said}");
        }
    }
}
