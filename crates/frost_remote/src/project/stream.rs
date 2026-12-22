//! The `[stream]` table: a finite, explicitly listed grid of cells (no directory enumeration
//! differs between players), and the view ring's keys, which never change the game.
use super::{find, Item, Project, ProjectError, Reader};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Spec {
    pub(crate) folder: String,
    pub(crate) names: Vec<String>,
    pub(crate) grid: frost_core::Stream,
}

/// A game's view ring, as its `[stream]` table gives it (`ring.rs` is what reads it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Metres from the eye within which a picture is drawn as fine as the frame reads it:
    /// infinite for `"all"`.
    pub reach: f32,
    /// How many times the reach a picture keeps the levels it has.
    pub keep: f32,
    /// How many seconds along the eye's flight are asked for ahead of it.
    pub ahead: f32,
    /// The most bytes of decoded pictures waiting for the device, and of pictures on it:
    /// `u64::MAX` for `"all"`.
    pub memory: u64,
    pub device: u64,
    /// Whether the first frame waits for its whole view (`first = "whole"`), not its floors.
    pub whole_first: bool,
}

impl Default for View {
    fn default() -> Self {
        Self {
            reach: 600.0,
            keep: 1.25,
            ahead: 2.0,
            memory: 512 << 20,
            device: 768 << 20,
            whole_first: false,
        }
    }
}

/// The keys of the grid: with any of them, `folder`, `cells` and `size` are needed.
const GRID: [&str; 7] = ["folder", "cells", "size", "load", "drop", "followers", "budget"];

/// Bytes written as a whole number, or as text with a unit (`"512MiB"`, `"1.5 GiB"`,
/// `"64MB"`): None for anything else.
fn bytes(text: &str) -> Option<u64> {
    let text = text.trim();
    let digits = text.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(text.len());
    let unit = match text[digits..].trim() {
        "" | "B" => 1.0,
        "KiB" => 1024.0,
        "MiB" => 1024.0 * 1024.0,
        "GiB" => 1024.0 * 1024.0 * 1024.0,
        "KB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        _ => return None,
    };
    let number = text[..digits].parse::<f64>().ok()?;
    (number.is_finite() && number >= 0.0).then_some((number * unit) as u64)
}

impl Reader<'_> {
    /// The view ring's keys of the table `t`: None when it has none of them.
    fn view(&self, t: super::Table<'_, '_>) -> Result<Option<View>, ProjectError> {
        let mut view = View::default();
        let mut any = false;
        let bad = |path: &str, problem: &str, item: Item<'_, '_>| ProjectError::BadValue {
            path: path.to_owned(),
            problem: problem.to_owned(),
            line: self.line(item.span().start),
        };
        if let Some(item) = find(t, "reach") {
            any = true;
            view.reach = match item.get_ref().as_str() {
                Some("all") => f32::INFINITY,
                Some(_) => return Err(bad("stream.reach", "must be metres, 0 or more, or \"all\".", item)),
                None => self.number("stream.reach", item)?,
            };
            if view.reach.is_nan() || view.reach < 0.0 {
                return Err(bad("stream.reach", "must be metres, 0 or more, or \"all\".", item));
            }
        }
        for (name, slot, least) in [("keep", &mut view.keep, 1.0), ("ahead", &mut view.ahead, 0.0)] {
            if let Some(item) = find(t, name) {
                any = true;
                *slot = self.number(&format!("stream.{name}"), item)?;
                if !slot.is_finite() || *slot < least || *slot > 60.0 {
                    return Err(bad(
                        &format!("stream.{name}"),
                        &format!("must be from {least} to 60."),
                        item,
                    ));
                }
            }
        }
        for (name, slot) in [("memory", &mut view.memory), ("device", &mut view.device)] {
            if let Some(item) = find(t, name) {
                any = true;
                let path = format!("stream.{name}");
                let said = "must be bytes: a whole number, or text such as \"512MiB\" or \"all\".";
                *slot = match item.get_ref().as_str() {
                    Some("all") => u64::MAX,
                    Some(text) => bytes(text).ok_or_else(|| bad(&path, said, item))?,
                    None => self.whole(&path, item, 0, u64::MAX - 1, "bytes")?,
                };
            }
        }
        if let Some(item) = find(t, "first") {
            any = true;
            view.whole_first = match self.string("stream.first", item)?.as_str() {
                "floor" => false,
                "whole" => true,
                _ => return Err(bad("stream.first", "must be \"floor\" or \"whole\".", item)),
            };
        }
        Ok(any.then_some(view))
    }

    pub(super) fn stream(&self, item: Item<'_, '_>, project: &mut Project) -> Result<(), ProjectError> {
        let t = self.table("stream", item)?;
        self.only(t, "stream.", &super::keys::names(super::keys::STREAM))?;
        let bad = |problem: &str| ProjectError::Stream {
            problem: problem.into(),
            line: self.line(item.span().start),
        };
        project.view = self.view(t)?;
        // The view ring alone: no grid of cells.
        if project.view.is_some() && !GRID.iter().any(|name| find(t, name).is_some()) {
            return Ok(());
        }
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
