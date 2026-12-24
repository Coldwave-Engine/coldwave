//! A loading page of the game's own (`[web] loader = "web/loading.html"`): the piece of HTML
//! a web export puts in its page in place of the engine's loader, until the game's first
//! picture. Read by the export and by `frost check`, never by a game that plays.

use std::path::Path;

use crate::project::WebLoader;
use crate::source::Source;
use crate::{RemoteError, Session};

impl Session {
    /// The text of the loading page the project names, and None when it names none. Refuses
    /// one that cannot be read or is no piece of a page (`E0615`).
    pub fn loading_page(&self) -> Result<Option<String>, RemoteError> {
        page(self.path(), &self.web().loader, self.source())
    }
}

/// [`Session::loading_page`] for the project file at `path`, whose files are in `source`.
pub(crate) fn page(path: &Path, loader: &WebLoader, source: &Source) -> Result<Option<String>, RemoteError> {
    let WebLoader::Page { file, line } = loader else { return Ok(None) };
    let refused = |problem: String| RemoteError::PageFile {
        code: "E0615",
        path: path.to_owned(),
        line: *line,
        problem,
    };
    let inside = |part| matches!(part, std::path::Component::Normal(_) | std::path::Component::CurDir);
    if !Path::new(file).components().all(inside) {
        return Err(refused(format!(
            "`web.loader` names \"{file}\", which is not in the project's folder. Name a file by its path from this one, like \"web/loading.html\"."
        )));
    }
    let text = source.read(&path.parent().unwrap_or(Path::new("")).join(file)).map_err(|_| {
        refused(format!(
            "`web.loader` names \"{file}\", and there is no such file, or it is not text. Write the loading page there (`frost reference export` shows a small one), or write `loader = \"default\"`."
        ))
    })?;
    let lower = text.to_ascii_lowercase();
    match ["<!doctype", "<html", "<head", "<body"].iter().find(|tag| lower.contains(*tag)) {
        None => Ok(Some(text)),
        Some(tag) => Err(refused(format!(
            "the loading page \"{file}\" has `{tag}`: it is put inside the game's page, so write only what stands in its body, with its style in a `<style>`, and take `{tag}` out."
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loading_page_is_read_and_one_that_cannot_be_is_said_at_its_line() {
        let files = Source::memory(
            Path::new("game.toml"),
            [("web/loading.html", "<p>soon</p>"), ("whole.html", "<!DOCTYPE html><p>soon</p>")]
                .map(|(name, text)| (name.to_owned(), text)),
        );
        let of = |file: &str| {
            let loader = WebLoader::Page { file: file.to_owned(), line: Some(7) };
            page(Path::new("game.toml"), &loader, &files)
        };
        assert_eq!(of("web/loading.html").unwrap().as_deref(), Some("<p>soon</p>"));
        assert_eq!(page(Path::new("game.toml"), &WebLoader::Engine, &files).unwrap(), None);
        for (file, said) in [
            ("web/lodaing.html", "there is no such file"),
            ("../loading.html", "not in the project's folder"),
            ("/loading.html", "not in the project's folder"),
            ("whole.html", "has `<!doctype`"),
        ] {
            let error = of(file).unwrap_err();
            assert_eq!((error.code(), error.line()), ("E0615", Some(7)));
            let text = error.to_string();
            assert!(text.starts_with("E0615: game.toml line 7: ") && text.contains(said), "{text}");
        }
    }
}
