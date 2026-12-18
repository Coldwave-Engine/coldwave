//! The `[ui]` table of a project file: the actions that drive the game's interface, and
//! the colours its nodes take as they are used.

use super::{find, Item, ProjectError, Reader};

/// The interface's actions and theme as the project file writes them. An action that
/// is not given is empty; a colour that is not given is `None`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct UiSpec {
    pub(crate) fit: u32,
    pub(crate) x: String,
    pub(crate) y: String,
    pub(crate) accept: String,
    pub(crate) back: String,
    pub(crate) press: String,
    /// The node that takes the focus when nothing has it, by its name.
    pub(crate) start: String,
    /// The theme's colours: normal, focus, pressed, off, locked.
    pub(crate) theme: [Option<i32>; 5],
}

impl Reader<'_> {
    pub(super) fn ui(&self, item: Item<'_, '_>, actions: &[String]) -> Result<UiSpec, ProjectError> {
        let table = self.table("ui", item)?;
        self.only(table, "ui.", &super::keys::names(super::keys::UI))?;
        let action = |name: &str| -> Result<String, ProjectError> {
            let Some(found) = find(table, name) else { return Ok(String::new()) };
            let path = format!("ui.{name}");
            let action = self.string(&path, found)?;
            let problem =
                format!("is \"{action}\", which is not an action. List it in `actions` under `[input]`.");
            let unknown = ProjectError::BadValue { path, problem, line: self.line(found.span().start) };
            actions.contains(&action).then_some(action).ok_or(unknown)
        };
        let mut theme = [None; 5];
        if let Some(item) = find(table, "theme") {
            let colours = self.table("ui.theme", item)?;
            let names = super::keys::names(super::keys::THEME);
            self.only(colours, "ui.theme.", &names)?;
            for (at, name) in names.iter().enumerate() {
                if let Some(item) = find(colours, name) {
                    let path = format!("ui.theme.{name}");
                    theme[at] = Some(self.whole(&path, item, 0, 0xff_ffff, "a colour (0xRRGGBB)")? as i32);
                }
            }
        }
        let fit = match find(table, "fit") {
            Some(item) => self.whole("ui.fit", item, 1, 16384, "a design height from 1 to 16384")? as u32,
            None => 0,
        };
        Ok(UiSpec {
            fit,
            x: action("x")?,
            y: action("y")?,
            accept: action("accept")?,
            back: action("back")?,
            press: action("press")?,
            start: match find(table, "start") {
                Some(item) => self.string("ui.start", item)?,
                None => String::new(),
            },
            theme,
        })
    }
}
