//! The `[web]` table of a project file: what the page of a web export shows around the
//! game.

use super::{find, Item, Project, ProjectError, Reader};

/// What the page shows while the player downloads and starts: `[web] loader`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WebLoader {
    /// The engine's: its mark or the game's title over a line of progress (`"default"`).
    Engine,
    /// Nothing (`"none"`).
    None,
    /// The game's own piece of a page (`crate::loading`).
    Page {
        /// The file, by its path from the project's folder.
        file: String,
        /// The project file's line that names it.
        line: Option<usize>,
    },
}

/// What the page of a web export shows around the game: the project's `[web]` table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Web {
    /// What the page shows until the game's first picture.
    pub loader: WebLoader,
    /// The game's title: in the browser tab, and on the loader in place of the engine's
    /// mark. `None` when the project gives none.
    pub title: Option<String>,
    /// The page's colour as 0xRRGGBB: the frame's own background when the project gives
    /// none.
    pub background: u32,
    /// The colour of the loader's progress line, as 0xRRGGBB: also the page's controls'.
    pub accent: u32,
    /// Who pauses the game on its page (`pause`): the page, its clock stopped and its
    /// panel shown, or the game, which has a pause of its own.
    pub pause: frost_platform::Pause,
    /// What the page shows of its controls (`controls`): a corner's stack, a bar, or none.
    pub controls: frost_platform::Controls,
    /// The page's own script, by its path from the project's folder, and the project file's
    /// line that names it (`script`; `page_script.rs` reads it).
    pub script: Option<(String, Option<usize>)>,
}

impl Default for Web {
    /// The engine's loader, no title, the engine's dark page and ice line, the page's pause
    /// and its corner's controls.
    fn default() -> Self {
        Self {
            loader: WebLoader::Engine,
            title: None,
            background: 0x15171c,
            accent: 0xd3e5ee,
            pause: frost_platform::Pause::Page,
            controls: frost_platform::Controls::Stack,
            script: None,
        }
    }
}

impl Reader<'_> {
    /// Reads the `[web]` table into `project`.
    pub(super) fn web(&self, item: Item<'_, '_>, project: &mut Project) -> Result<(), ProjectError> {
        project.for_web = true;
        let web = self.table("web", item)?;
        self.only(web, "web.", &super::keys::names(super::keys::WEB))?;
        let colour =
            |key: &str, item| self.whole(&format!("web.{key}"), item, 0, 0xff_ffff, "a colour (0xRRGGBB)");
        if let Some(item) = find(web, "loader") {
            project.web.loader = match self.string("web.loader", item)?.as_str() {
                "default" => WebLoader::Engine,
                "none" => WebLoader::None,
                file if file.to_ascii_lowercase().ends_with(".html") => {
                    WebLoader::Page { file: file.to_owned(), line: self.line(item.span().start) }
                }
                other => {
                    return Err(ProjectError::BadValue {
                        path: "web.loader".to_owned(),
                        problem: format!("is \"{other}\", but must be \"default\", \"none\" or a file of the project's, like \"web/loading.html\"."),
                        line: self.line(item.span().start),
                    })
                }
            };
        }
        if let Some(item) = find(web, "title") {
            project.web.title = Some(self.string("web.title", item)?);
        }
        if let Some(item) = find(web, "background") {
            project.web.background = colour("background", item)? as u32;
        }
        if let Some(item) = find(web, "accent") {
            project.web.accent = colour("accent", item)? as u32;
        }
        let word = |key: &str, words: &[&str]| -> Result<Option<usize>, ProjectError> {
            let Some(item) = find(web, key) else { return Ok(None) };
            let said = self.string(&format!("web.{key}"), item)?;
            let at = words.iter().position(|word| *word == said);
            let quoted: Vec<String> = words.iter().map(|word| format!("\"{word}\"")).collect();
            let (last, rest) = quoted.split_last().expect("a key has words");
            at.map(Some).ok_or_else(|| ProjectError::BadValue {
                path: format!("web.{key}"),
                problem: format!("is \"{said}\", but must be {} or {last}.", rest.join(", ")),
                line: self.line(item.span().start),
            })
        };
        if let Some(at) = word("pause", &["page", "game"])? {
            project.web.pause = [frost_platform::Pause::Page, frost_platform::Pause::Game][at];
        }
        if let Some(at) = word("controls", &["stack", "bar", "none"])? {
            project.web.controls = [
                frost_platform::Controls::Stack,
                frost_platform::Controls::Bar,
                frost_platform::Controls::None,
            ][at];
        }
        if let Some(item) = find(web, "script") {
            let (file, line) = (self.string("web.script", item)?, self.line(item.span().start));
            if !file.ends_with(".js") {
                return Err(ProjectError::BadValue {
                    path: "web.script".to_owned(),
                    problem: format!("is \"{file}\", but must be a file of the project's, like \"page.js\"."),
                    line,
                });
            }
            project.web.script = Some((file, line));
        }
        Ok(())
    }
}
