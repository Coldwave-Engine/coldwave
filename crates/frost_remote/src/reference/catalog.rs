//! One catalogue of bundled skills for discovery, installation and publication.
use std::collections::BTreeMap;

/// One skill and all of its files, with paths relative to the installation folder.
#[derive(Debug, Clone)]
pub struct Skill {
    /// Stable folder name, also the frontmatter name.
    pub name: String,
    /// Short frontmatter description.
    pub description: String,
    /// Every file, including SKILL.md and its companions.
    pub files: BTreeMap<String, String>,
}

/// Engine revision that produced the bundled instructions.
pub fn skill_version() -> usize {
    include_str!("../../../../CHANGES.md").lines().filter(|line| line.starts_with("- **")).count()
}

/// The selected family, sorted by name. No file system or network access.
pub fn skill_catalog(port: bool) -> Vec<Skill> {
    static REFERENCE: std::sync::OnceLock<Vec<Skill>> = std::sync::OnceLock::new();
    static PORT: std::sync::OnceLock<Vec<Skill>> = std::sync::OnceLock::new();
    let cache = if port { &PORT } else { &REFERENCE };
    cache.get_or_init(|| collect(port)).clone()
}

fn collect(port: bool) -> Vec<Skill> {
    let files: BTreeMap<_, _> =
        if port { super::port_skills() } else { super::skills().into_iter().collect() };
    files
        .iter()
        .filter_map(|(path, text)| {
            let name = path.strip_suffix("/SKILL.md")?;
            let description =
                text.lines().find_map(|line| line.strip_prefix("description: ")).unwrap_or_default();
            Some(Skill {
                name: name.into(),
                description: description.into(),
                files: files
                    .iter()
                    .filter(|(p, _)| p.starts_with(&format!("{name}/")))
                    .map(|(p, t)| (p.clone(), t.clone()))
                    .collect(),
            })
        })
        .collect()
}

/// Ranked matches across both families: all words must match a name, description or
/// Markdown heading. Exact names rank first, then name, description and heading hits;
/// ties are lexical. Empty queries return nothing.
pub fn skill_search(query: &str) -> Vec<Skill> {
    let query = query.trim().to_lowercase();
    let words: Vec<_> = query.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut ranked: Vec<_> = skill_catalog(false)
        .into_iter()
        .chain(skill_catalog(true))
        .filter_map(|skill| {
            let name = skill.name.to_lowercase();
            let description = skill.description.to_lowercase();
            let headings = skill
                .files
                .iter()
                .filter(|(path, _)| path.ends_with(".md"))
                .map(|(_, text)| headings(text))
                .collect::<Vec<_>>()
                .join("\n")
                .to_lowercase();
            let mut score = if name == query { 10000 } else { 0 };
            for word in &words {
                score += if name.contains(word) {
                    100
                } else if description.contains(word) {
                    10
                } else if headings.contains(word) {
                    1
                } else {
                    return None;
                };
            }
            Some((score, skill))
        })
        .collect();
    ranked.sort_by(|(a, x), (b, y)| b.cmp(a).then(x.name.cmp(&y.name)));
    ranked.into_iter().map(|(_, skill)| skill).collect()
}

fn headings(text: &str) -> String {
    let mut fence = None;
    let mut found = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        if line.starts_with("```") || line.starts_with("~~~") {
            let marker = &line[..3];
            if fence == Some(marker) {
                fence = None;
            } else if fence.is_none() {
                fence = Some(marker);
            }
            continue;
        }
        if fence.is_some() {
            continue;
        }
        let title = line.trim_start_matches('#');
        if (1..=6).contains(&(line.len() - title.len())) && title.starts_with(' ') {
            found.push(title.trim());
        }
    }
    found.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_leave_out_fenced_code_and_plain_body() {
        assert_eq!(headings("# One\nbody\n```python\n# comment\n```\n## Two\n"), "One\nTwo");
        let hits = skill_search("physics");
        assert_eq!(hits[0].name, "frost-physics");
        assert!(skill_search(" Command NAMES ").iter().any(|s| s.name == "frost-protocol"));
    }
}
