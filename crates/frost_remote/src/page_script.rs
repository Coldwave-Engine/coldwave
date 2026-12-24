//! The script of the game's web page (`[web] script = "page.js"`): a JavaScript module a web
//! export copies among the game's files, with every module it imports from the project, and
//! links once after the engine's own. Read by the export and by `frost check`, never by a
//! game that plays.

use std::path::{Component, Path};

use crate::source::Source;
use crate::{RemoteError, Session};

impl Session {
    /// The script of the game's web page and what it imports from the project, each its path
    /// from the project's folder and its text, the script first; empty when the project names
    /// none. Refuses one that is not there or is outside the project (`E0616`).
    pub fn page_script(&self) -> Result<Vec<(String, String)>, RemoteError> {
        files(self.path(), self.web().script.as_ref(), self.source())
    }
}

/// [`Session::page_script`] for the project file at `path`, whose files are in `source`, and
/// the script it names with the line that names it.
pub(crate) fn files(
    path: &Path,
    script: Option<&(String, Option<usize>)>,
    source: &Source,
) -> Result<Vec<(String, String)>, RemoteError> {
    let folder = path.parent().unwrap_or(Path::new(""));
    let mut read: Vec<(String, String)> = Vec::new();
    // Each file still to read: its name, and the file and line that name it.
    let mut named: Vec<_> = script
        .map(|(file, line)| (String::new(), file.clone(), path.to_owned(), *line))
        .into_iter()
        .collect();
    while let Some((from, file, by, line)) = named.pop() {
        let refused = |problem| RemoteError::PageFile { code: "E0616", path: by.clone(), line, problem };
        let name = inside(&from, &file).ok_or_else(|| {
            refused(format!(
                "\"{file}\" is not in the project's folder, and the game's web page takes only what is. Copy the file into the project and name it by its path there."
            ))
        })?;
        if read.iter().any(|(known, _)| *known == name) {
            continue;
        }
        let text = source.read(&folder.join(&name)).map_err(|_| {
            refused(format!(
                "the game's web page needs \"{file}\", and there is no such file, or it is not text. Write the file, or take this line out."
            ))
        })?;
        let by = folder.join(&name);
        let imports = imported(&text).into_iter().rev();
        named.extend(imports.map(|(line, file)| (name.clone(), file, by.clone(), Some(line))));
        read.push((name, text));
    }
    Ok(read)
}

/// The file `named` in the file `from`, by its path from the project's folder, `/` between
/// the parts; None for one outside it.
fn inside(from: &str, named: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in Path::new(named).components() {
        match part {
            Component::Normal(name) => parts.push(name.to_str()?),
            Component::CurDir => {}
            Component::ParentDir => drop(parts.pop()?),
            _ => return None,
        }
    }
    Some(parts.join("/"))
}

/// The files a module's text imports by a path from itself (`"./hud.js"`, `"../net.js"`), each
/// with its line: the quoted text after `from`, `import` or `import(`, outside comments and
/// other texts. An import of an address is the browser's to fetch.
fn imported(text: &str) -> Vec<(usize, String)> {
    let (bytes, mut found) = (text.as_bytes(), Vec::new());
    let (mut at, mut line, mut word) = (0, 1, "");
    let ident = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$') || !byte.is_ascii();
    while at < bytes.len() {
        let rest = &bytes[at..];
        let long = match rest[0] {
            b'/' if rest.starts_with(b"//") => rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len()),
            b'/' if rest.starts_with(b"/*") => text[at + 2..].find("*/").map_or(rest.len(), |end| end + 4),
            quote @ (b'"' | b'\'') => {
                let mut end = 1;
                while rest.get(end).is_some_and(|b| *b != quote && *b != b'\n') {
                    end += if rest[end] == b'\\' { 2 } else { 1 };
                }
                let named = text.get(at + 1..at + end).filter(|_| matches!(word, "from" | "import"));
                let named = named.filter(|named| named.starts_with("./") || named.starts_with("../"));
                found.extend(named.map(|named| (line, named.to_owned())));
                word = "";
                // A text ends on its line, so an apostrophe in an expression hides no more.
                end + usize::from(rest.get(end) == Some(&quote))
            }
            byte if ident(byte) => {
                let long = rest.iter().position(|b| !ident(*b)).unwrap_or(rest.len());
                word = if at > 0 && bytes[at - 1] == b'.' { "" } else { &text[at..at + long] };
                long
            }
            byte => {
                if !byte.is_ascii_whitespace() && !(byte == b'(' && word == "import") {
                    word = "";
                }
                1
            }
        };
        let long = long.min(rest.len());
        line += rest[..long].iter().filter(|byte| **byte == b'\n').count();
        at += long;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(script: &str, texts: &[(&str, &str)]) -> Result<Vec<String>, RemoteError> {
        let texts = texts.iter().map(|(name, text)| ((*name).to_owned(), (*text).to_owned()));
        let source = Source::memory(Path::new("game.toml"), texts);
        let script = (script.to_owned(), Some(7));
        let files = files(Path::new("game.toml"), Some(&script), &source)?;
        Ok(files.into_iter().map(|(name, _)| name).collect())
    }

    #[test]
    fn a_page_s_script_brings_what_it_imports_each_file_once() {
        let page = "import { shop } from './shop/page.js'\nimport \"./web/hud.js\"\nconst later = () => import('./web/end.js')\n";
        let hud = "export * from '../shop/page.js' // and import './nothing.js'\n/* from './no.js'\n*/ const it = 'from', said = \"import './no.js'\"\nArray.from('./no.js'); it.import('./no.js')\nimport 'https://cdn.example.com/x.js'\n";
        let shop = "const why = /'/ \nimport * as page from\n  '../page.js'\n";
        let files = [("page.js", page), ("web/hud.js", hud), ("web/end.js", ""), ("shop/page.js", shop)];
        assert_eq!(of("page.js", &files).unwrap(), ["page.js", "shop/page.js", "web/hud.js", "web/end.js"]);
        let none = Source::memory(Path::new("game.toml"), [(String::new(), "")]);
        assert!(super::files(Path::new("game.toml"), None, &none).unwrap().is_empty());
    }

    #[test]
    fn a_page_s_script_that_cannot_come_along_is_said_where_it_is_named() {
        let page = [("web/page.js", "\n\nimport './hud.js'\n"), ("out.js", "import '../x.js'")];
        for (script, begins, said) in [
            ("pgae.js", "E0616: game.toml line 7: ", "needs \"pgae.js\", and there is no such file"),
            ("../page.js", "E0616: game.toml line 7: ", "is not in the project's folder"),
            ("/page.js", "E0616: game.toml line 7: ", "is not in the project's folder"),
            ("web/page.js", "E0616: web/page.js line 3: ", "needs \"./hud.js\", and there is no such file"),
            ("out.js", "E0616: out.js line 1: ", "\"../x.js\" is not in the project's folder"),
        ] {
            let error = of(script, &page).unwrap_err();
            assert_eq!(error.code(), "E0616");
            let text = error.to_string();
            assert!(text.starts_with(begins) && text.contains(said), "{text}");
        }
    }
}
