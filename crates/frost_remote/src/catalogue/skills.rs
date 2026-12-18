//! Bounded skill discovery and lossless file pagination over every protocol transport.
use super::*;

pub(super) const SEARCH: Command = Command {
    name: "skills.search",
    summary: "Use to find bundled skills by words in names, descriptions and section headings.",
    about: "Searches reference and port skills without installing. Every query word must match; exact names rank first, then names, descriptions, headings, with lexical ties. Empty queries return no matches. At most limit matches (default 5, 1 to 10), further capped to keep the answer under 4 KB. total counts all matches; refine query to see others.",
    trust: Trust::Read, read_only: true,
    params: &[field("query", Kind::Text, "Words to find."), optional("limit", Kind::Integer, "Maximum matches, 1 to 10; default 5.")],
    result: &[field("matches", Kind::Records, "Ranked {name, description} rows."), field("total", Kind::Integer, "Total matching skills before the answer limit.")],
    run: search,
};
pub(super) const GET: Command = Command {
    name: "skills.get",
    summary: "Use to read one bundled skill and its companion files in pages under 4 KB.",
    about: "Reads reference or port skills without installing. page is zero-based (default 0); pages is the total. Pages traverse SKILL.md first, then companion files lexically; each returns file and text. Concatenate text for each file to recover its exact UTF-8 bytes. No text is discarded. Unknown names or pages are bad parameters; use skills.search to find names.",
    trust: Trust::Read, read_only: true,
    params: &[field("name", Kind::Text, "Exact skill name."), optional("page", Kind::Integer, "Zero-based page, default 0.")],
    result: &[field("name", Kind::Text, "Skill name."), field("page", Kind::Integer, "This page."), field("pages", Kind::Integer, "Total pages."), field("file", Kind::Text, "Installation-relative file path."), field("text", Kind::Text, "Exact portion of that file.")],
    run: get,
};
fn bad(command: &str, problem: &str) -> RemoteError {
    RemoteError::BadParams { command: command.into(), problem: problem.into() }
}
fn search(_: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let limit = args
        .get("limit")
        .map_or(Some(5), Value::as_u64)
        .filter(|n| (1..=10).contains(n))
        .ok_or_else(|| bad("skills.search", "limit must be 1 to 10."))?;
    let skills = crate::reference::skill_search(args.text("query"));
    let mut answer = json!({"matches": [], "total": skills.len()});
    for skill in skills.into_iter().take(limit as usize) {
        answer["matches"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": skill.name, "description": skill.description}));
        // Reserve room for MCP's text-block encoding and the JSON-RPC envelope.
        if serde_json::to_string(&answer).unwrap().len() > 1500 {
            answer["matches"].as_array_mut().unwrap().pop();
            break;
        }
    }
    Ok(answer)
}
fn get(_: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let name = args.text("name");
    let skill = crate::reference::skill_catalog(false)
        .into_iter()
        .chain(crate::reference::skill_catalog(true))
        .find(|s| s.name == name)
        .ok_or_else(|| bad("skills.get", "Unknown skill; use skills.search to find its name."))?;
    let page = args
        .get("page")
        .map_or(Some(0), Value::as_u64)
        .ok_or_else(|| bad("skills.get", "page must be a nonnegative integer."))?;
    let mut files: Vec<_> = skill.files.into_iter().collect();
    files.sort_by_key(|(path, _)| (!path.ends_with("/SKILL.md"), path.clone()));
    let mut pages = Vec::new();
    for (file, text) in &files {
        let mut start = 0;
        let mut size = 0;
        for (at, ch) in text.char_indices() {
            let cost = serde_json::to_string(&ch.to_string()).unwrap().len() - 2;
            if size + cost > 1200 {
                pages.push((file, &text[start..at]));
                start = at;
                size = 0;
            }
            size += cost;
        }
        pages.push((file, &text[start..]));
    }
    let (file, text) = usize::try_from(page)
        .ok()
        .and_then(|n| pages.get(n))
        .ok_or_else(|| bad("skills.get", "Page out of range; read page 0 for the page count."))?;
    Ok(json!({"name": name, "page": page, "pages": pages.len(), "file": file, "text": text}))
}
