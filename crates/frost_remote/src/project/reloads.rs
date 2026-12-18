//! The script reloads a recording plays (`crate::reloaded`), recorded beside its input.

use super::{find, Item, ProjectError, Reader};
use crate::reloaded::Reload;

impl Reader<'_> {
    pub(super) fn reloads(&self, path: &str, item: Item<'_, '_>) -> Result<Vec<Reload>, ProjectError> {
        let expected =
            "a list like [{ step = 120, script = \"main.luau\", source = \"function step(dt) end\" }]";
        let list = item.get_ref().as_array().ok_or_else(|| self.wrong(path, expected, item))?;
        let mut reloads: Vec<Reload> = Vec::new();
        for (index, item) in list.iter().enumerate() {
            let path = format!("{path}[{index}]");
            let row = self.table(&path, item)?;
            self.only(row, &format!("{path}."), &super::keys::names(super::keys::RELOADS))?;
            let missing = || self.wrong(&path, expected, item);
            let step = find(row, "step").ok_or_else(missing)?;
            let about = "the steps run before the new code first runs";
            let step = self.whole(&format!("{path}.step"), step, 0, i64::MAX as u64, about)?;
            if reloads.last().is_some_and(|(last, ..)| *last > step) {
                return Err(ProjectError::BadValue {
                    path,
                    problem: "is before the previous reload. Write reloads in step order (several may share a step).".into(),
                    line: self.line(item.span().start),
                });
            }
            let script = self.string(&format!("{path}.script"), find(row, "script").ok_or_else(missing)?)?;
            let source = self.string(&format!("{path}.source"), find(row, "source").ok_or_else(missing)?)?;
            reloads.push((step, script, source));
        }
        Ok(reloads)
    }
}
