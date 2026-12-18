//! The `[tuning]` table of a project file: the numbers a game is tuned by.
//!
//! ```toml
//! [tuning]
//! gravity = 900
//! jump = { value = 280, min = 100, max = 500, step = 10 }
//! new_shadows = { value = 0, min = 0, max = 1, step = 1, about = "the soft sun shadows (1) or the hard ones" }
//! ```
//!
//! A script reads one as `tuning.jump`. A tool sets one without touching a file
//! (`tuning.set`, `frost run --set tuning.jump=300`), inside `min` and `max` when the
//! entry has them; `step` says how far apart the values worth trying are. A switch is an
//! entry of 0 and 1 with `about`: one line saying what it changes, which `frost check
//! --tuning` and `game.info` say beside it.

use super::{find, Item, ProjectError, Reader};

/// One number of `[tuning]` as the project file writes it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tunable {
    pub(crate) name: String,
    /// The value the project gives it.
    pub(crate) value: f64,
    /// The least and the most it may be set to, when the project says.
    pub(crate) min: Option<f64>,
    pub(crate) max: Option<f64>,
    /// How far apart the values worth trying are, when the project says.
    pub(crate) step: Option<f64>,
    /// One line saying what it changes, when the project says.
    pub(crate) about: Option<String>,
}

impl Reader<'_> {
    pub(super) fn tuning(&self, item: Item<'_, '_>) -> Result<Vec<Tunable>, ProjectError> {
        const EXPECTED: &str =
            "a number, or { value = 280, min = 100, max = 500, step = 10, about = \"what it changes\" }";
        let mut tuning = Vec::new();
        for (name, item) in self.table("tuning", item)? {
            let path = format!("tuning.{}", name.get_ref());
            let name = name.get_ref().to_string();
            let Some(entry) = item.get_ref().as_table() else {
                let value = self.real(&path, item).map_err(|_| self.wrong(&path, EXPECTED, item))?;
                tuning.push(Tunable { name, value, min: None, max: None, step: None, about: None });
                continue;
            };
            self.only(entry, &format!("{path}."), &super::keys::names(super::keys::TUNED))?;
            let part = |key: &str| {
                find(entry, key).map(|item| self.real(&format!("{path}.{key}"), item)).transpose()
            };
            let bad = |problem: String| ProjectError::BadValue {
                path: path.clone(),
                problem,
                line: self.line(item.span().start),
            };
            let value = part("value")?
                .ok_or_else(|| bad(format!("has no `value`. A tuning entry is {EXPECTED}.")))?;
            let (min, max, step) = (part("min")?, part("max")?, part("step")?);
            let inside = min.is_none_or(|min| min <= value) && max.is_none_or(|max| value <= max);
            if !inside || step.is_some_and(|step| step <= 0.0) {
                return Err(bad(
                    "has a range its value is not in: `min` is not above `value`, `max` is not below it, and a `step` is more than 0.".to_owned(),
                ));
            }
            let about =
                find(entry, "about").map(|item| self.string(&format!("{path}.about"), item)).transpose()?;
            tuning.push(Tunable { name, value, min, max, step, about });
        }
        Ok(tuning)
    }

    /// A number as scripts have them: 64 bits, finite.
    fn real(&self, path: &str, item: Item<'_, '_>) -> Result<f64, ProjectError> {
        let number = match item.get_ref() {
            toml::de::DeValue::Float(x) => x.as_str().parse::<f64>().ok(),
            toml::de::DeValue::Integer(x) => {
                i64::from_str_radix(x.as_str(), x.radix()).ok().map(|x| x as f64)
            }
            _ => None,
        };
        number.filter(|number| number.is_finite()).ok_or_else(|| self.wrong(path, "a number", item))
    }
}
