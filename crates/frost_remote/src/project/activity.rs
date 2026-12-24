//! What the system said to a run (`activity`), recorded beside the keys, saves and frame size.

use super::{find, Item, ProjectError, Reader};
use crate::activity::Said;

impl Reader<'_> {
    pub(super) fn activity(
        &self,
        path: &str,
        item: Item<'_, '_>,
    ) -> Result<crate::activity::Changes, ProjectError> {
        let expected = "a list like [{ step = 10, event = \"away\" }, { step = 20, event = \"back\" }, { step = 30, event = \"reshaped\", safe = [62, 0, 0, 21] }]";
        let list = item.get_ref().as_array().ok_or_else(|| self.wrong(path, expected, item))?;
        let mut changes = Vec::new();
        for (index, item) in list.iter().enumerate() {
            let path = format!("{path}[{index}]");
            let row = self.table(&path, item)?;
            self.only(row, &format!("{path}."), &super::keys::names(super::keys::ACTIVITY))?;
            let missing = || self.wrong(&path, expected, item);
            let step = find(row, "step").ok_or_else(missing)?;
            let step = self.whole(
                &format!("{path}.step"),
                step,
                1,
                i64::MAX as u64,
                "the step that reads the event",
            )?;
            if changes.last().is_some_and(|(last, _)| *last > step) {
                return Err(ProjectError::BadValue {
                    path,
                    problem: "is before the previous activity event. Write events in step order (several may share a step).".into(),
                    line: self.line(item.span().start),
                });
            }
            let event = find(row, "event").ok_or_else(missing)?;
            let safe = find(row, "safe");
            let player = find(row, "player");
            let name = self.string(&format!("{path}.event"), event)?;
            let page = name == "page";
            let pad = matches!(name.as_str(), "pad_came" | "pad_gone");
            if let Some(player) = player.filter(|_| !pad && !page) {
                let only = "left out: only \"pad_came\", \"pad_gone\" and \"page\" are about a player";
                return Err(self.wrong(&format!("{path}.player"), only, player));
            }
            let (word, value) = (find(row, "name"), find(row, "said"));
            if let Some(word) = word.or(value).filter(|_| !page) {
                let only = "left out: only \"page\" says something";
                return Err(self.wrong(&format!("{path}.name"), only, word));
            }
            let said = match (name.as_str(), safe) {
                ("pad_came" | "pad_gone", None) => {
                    let player = player.ok_or_else(missing)?;
                    let about = "the player whose pad it is, from 0";
                    let player = self.whole(&format!("{path}.player"), player, 0, 15, about)?;
                    Said::Pad { player: player as u8, came: name == "pad_came" }
                }
                ("page", None) => {
                    let about = "the player whose page said it, from 0";
                    let player = player.map_or(Ok(0), |player| {
                        self.whole(&format!("{path}.player"), player, 0, 15, about)
                    })?;
                    let word = word.ok_or_else(|| {
                        self.wrong(&path, "a row with the `name` of what the page said, and `said`", item)
                    })?;
                    let unfit = |unfit: crate::saves::Unfit| ProjectError::BadValue {
                        path: unfit.path,
                        problem: unfit.problem,
                        line: self.line(item.span().start),
                    };
                    let said = value.map_or(Ok(frost_core::Data::empty()), |value| {
                        crate::saves::data(value.get_ref(), self.text, &format!("{path}.said")).map_err(unfit)
                    })?;
                    let name = self.string(&format!("{path}.name"), word)?;
                    Said::Page(frost_core::PageWord { player: player as u8, name, said })
                }
                ("away", None) => Said::Away,
                ("back", None) => Said::Back,
                ("memory", None) => Said::Memory,
                ("reshaped", Some(safe)) => Said::Safe(self.insets(&format!("{path}.safe"), safe)?),
                ("reshaped", None) => return Err(missing()),
                ("away" | "back" | "memory" | "pad_came" | "pad_gone" | "page", Some(safe)) => {
                    return Err(self.wrong(
                        &format!("{path}.safe"),
                        "left out: only \"reshaped\" has insets",
                        safe,
                    ))
                }
                _ => {
                    let words = "\"away\", \"back\", \"reshaped\", \"memory\", \"pad_came\", \"pad_gone\" or \"page\"";
                    return Err(self.wrong(&format!("{path}.event"), words, event));
                }
            };
            changes.push((step, said));
        }
        Ok(changes)
    }
}
