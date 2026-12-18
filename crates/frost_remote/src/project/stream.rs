//! A finite, explicitly listed grid: no directory enumeration differs between players.
use super::{find, Item, Project, ProjectError, Reader};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Spec {
    pub(crate) folder: String,
    pub(crate) names: Vec<String>,
    pub(crate) grid: frost_core::Stream,
}

impl Reader<'_> {
    pub(super) fn stream(&self, item: Item<'_, '_>, project: &mut Project) -> Result<(), ProjectError> {
        let t = self.table("stream", item)?;
        self.only(t, "stream.", &super::keys::names(super::keys::STREAM))?;
        let bad = |problem: &str| ProjectError::Stream {
            problem: problem.into(),
            line: self.line(item.span().start),
        };
        let required = |name: &str| {
            find(t, name)
                .ok_or_else(|| bad(&format!("[stream] needs `{name}`; declare the grid and its cell files")))
        };
        let folder = self.string("stream.folder", required("folder")?)?;
        let names = self.strings("stream.cells", required("cells")?)?;
        let size = self.number("stream.size", required("size")?)? as f64;
        let radius = |name, default| {
            find(t, name)
                .map(|i| self.whole(&format!("stream.{name}"), i, 0, 1024, "a radius in cells"))
                .unwrap_or(Ok(default))
        };
        let load = radius("load", 1)? as u32;
        let drop = radius("drop", 2)? as u32;
        let budget = find(t, "budget")
            .map(|i| self.whole("stream.budget", i, 1, 1_000_000, "an enter budget"))
            .unwrap_or(Ok(256))? as usize;
        let followers = find(t, "followers")
            .map(|i| self.strings("stream.followers", i))
            .transpose()?
            .unwrap_or_default();
        if size <= 0.0 || drop < load || names.is_empty() {
            return Err(bad("[stream] needs size > 0, drop >= load and at least one cell"));
        }
        if !std::path::Path::new(&folder).components().all(|c| matches!(c, std::path::Component::Normal(_)))
            || folder.is_empty()
        {
            return Err(bad("stream.folder must be a relative folder inside the game, without `..`"));
        }
        let mut cells = Vec::new();
        for name in &names {
            let pair = name.strip_suffix(".toml").and_then(|s| s.split_once('_'));
            let at = pair.and_then(|(a, b)| Some([a.parse::<i32>().ok()?, b.parse::<i32>().ok()?]));
            let Some(at) = at else {
                return Err(bad(
                    "each stream.cells entry must be `X_Z.toml`, with signed integer coordinates (X_Y in 2D)",
                ));
            };
            if *name != format!("{}_{}.toml", at[0], at[1])
                || cells.iter().any(|c: &frost_core::Cell| c.at == at)
            {
                return Err(bad(
                    "cell coordinates must be unique and written canonically, for example `-1_0.toml`",
                ));
            }
            cells.push(frost_core::Cell { at, things: Vec::new() });
        }
        cells.sort_by_key(|c| c.at);
        project.stream = Some(Spec {
            folder,
            names,
            grid: frost_core::Stream { size, load, drop, followers, budget, cells },
        });
        Ok(())
    }
}
