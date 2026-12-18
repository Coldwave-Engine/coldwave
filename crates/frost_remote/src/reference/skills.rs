//! Skills are another rendering of the reference, never a copy of its facts.
use super::{entries, examples, read, tokens, PAGES};

const CALL_EXAMPLES: &str = "\nFor runnable call forms, read [call examples](examples.md).\n";

const CORE_DESCRIPTION: &str = "Use when starting or changing any Coldwave game; project shape, edit, check, test, screenshots, and finding the right reference page or call.";

/// Each skill's relative file path and UTF-8 contents, in stable page order.
/// Large pages move fenced examples to a sibling file, linked at their original place.
pub fn skills() -> Vec<(String, String)> {
    let mut files = Vec::new();
    for (name, description) in std::iter::once(&("core", CORE_DESCRIPTION)).chain(PAGES) {
        let page = read(name).expect("every declared page can be read");
        let (mut body, mut examples) = separate(&page);
        // Prose-only pages still have examples in the per-call source.
        if tokens(&page) > 3000 && examples.is_empty() {
            examples = call_examples(name);
            if !examples.is_empty() {
                body += CALL_EXAMPLES;
            }
        }
        files.push((
            format!("frost-{name}/SKILL.md"),
            format!("---\nname: frost-{name}\ndescription: {description}\n---\n\n{body}"),
        ));
        if !examples.is_empty() {
            files.push((format!("frost-{name}/examples.md"), examples));
        }
    }
    files
}

fn call_examples(page: &str) -> String {
    let entries = entries();
    examples()
        .filter(|(call, _)| entries.iter().any(|e| e.page == page && e.names.iter().any(|n| n == call)))
        .map(|(call, code)| format!("## `{call}`\n\n```lua\n{code}\n```\n\n"))
        .collect()
}

fn separate(page: &str) -> (String, String) {
    if tokens(page) <= 3000 {
        return (page.to_owned(), String::new());
    }
    let mut body = String::new();
    let mut examples = String::new();
    let mut lines = page.split_inclusive('\n');
    let mut number = 0;
    while let Some(line) = lines.next() {
        if !line.starts_with("```") {
            body.push_str(line);
            continue;
        }
        number += 1;
        body += &format!("[Read example {number}](examples.md#example-{number}).\n");
        examples += &format!("## Example {number}\n\n{line}");
        for line in lines.by_ref() {
            examples.push_str(line);
            if line.trim_end() == "```" {
                break;
            }
        }
        examples.push('\n');
    }
    (body, examples)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skills_preserve_every_page_byte_and_descriptions_are_small() {
        let files = skills();
        assert_eq!(files, skills(), "deterministic bytes and order");
        let mut count = 0;
        for (path, skill) in &files {
            if !path.ends_with("/SKILL.md") {
                continue;
            }
            count += 1;
            let name = path.strip_prefix("frost-").unwrap().strip_suffix("/SKILL.md").unwrap();
            let (header, body) = skill.strip_prefix("---\n").unwrap().split_once("---\n\n").unwrap();
            let description = header.lines().nth(1).unwrap().strip_prefix("description: ").unwrap();
            assert!(description.starts_with("Use when "), "{path}");
            assert!(description.chars().count() <= 200, "{path}");
            assert!(!description.contains(['\n', '\r']));
            // Plain YAML scalars must not accidentally acquire structure.
            assert!(!description.contains(": "), "{path}");
            let mut restored = body.strip_suffix(CALL_EXAMPLES).unwrap_or(body).to_owned();
            if let Some((_, examples)) = files.iter().find(|(p, _)| *p == format!("frost-{name}/examples.md"))
            {
                if body.ends_with(CALL_EXAMPLES) {
                    assert_eq!(*examples, call_examples(name));
                    assert!(!examples.is_empty());
                }
                for (i, example) in examples.split("## Example ").skip(1).enumerate() {
                    let (_, code) = example.split_once("\n\n").unwrap();
                    let number = i + 1;
                    let link = format!("[Read example {number}](examples.md#example-{number}).\n");
                    assert!(restored.contains(&link));
                    restored = restored.replace(&link, code.strip_suffix('\n').unwrap());
                }
            }
            assert_eq!(restored, read(name).unwrap(), "{name}: no reference text lost or rewritten");
        }
        assert_eq!(count, PAGES.len() + 1);
    }
}
