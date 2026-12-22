//! Lossless Markdown blocks: all bytes belong to one block, including whitespace.
//! Fence state is carried when a project's long TOML example is split at blank lines.
use super::pages;

#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub page: &'static str,
    pub names: Vec<String>,
    pub text: String,
    pub fence: Option<String>,
}

pub(super) fn names(line: &str) -> Vec<String> {
    let Some(cell) = line.strip_prefix("| ").and_then(|s| s.split('|').next()) else { return vec![] };
    cell.split('`')
        .skip(1)
        .step_by(2)
        .map(|s| s.trim_start_matches("function ").split('(').next().unwrap_or(s).to_owned())
        .collect()
}

pub(super) fn split(text: &str) -> Vec<Entry> {
    let mut blocks = Vec::new();
    let mut start = 0;
    let mut offset = 0;
    let mut fence = None;
    let mut start_fence = None;
    let mut project = false;
    let mut blank = false;
    for line in text.split_inclusive('\n') {
        if fence.is_none() && line.starts_with("## The project file") {
            project = true;
        }
        let boundary = (blank && (fence.is_none() || project))
            || (fence.is_none()
                && (line.starts_with('#') || line.starts_with('|') || line.starts_with("- ")));
        if boundary && offset > start && !line.trim().is_empty() {
            blocks.push((&text[start..offset], start_fence.clone()));
            start = offset;
            start_fence.clone_from(&fence);
        }
        if let Some(language) = line.trim().strip_prefix("```") {
            if fence.is_none() {
                fence = Some(language.to_owned());
            } else {
                fence = None;
            }
        }
        blank = line.trim().is_empty();
        offset += line.len();
    }
    if start < text.len() {
        blocks.push((&text[start..], start_fence));
    }
    let mut section = "scripts";
    let mut title = "scripts".to_owned();
    blocks
        .into_iter()
        .map(|(text, fence)| {
            if fence.is_none() {
                if let Some(heading) = text.lines().next().and_then(|s| s.strip_prefix("## ")) {
                    section = match heading {
                        "Scripts" => "scripts",
                        "What is drawn" => "drawing",
                        "Animation" => "animation",
                        "Physics" => "physics",
                        "Interface" => "ui",
                        "The project file" => "project",
                        _ => section,
                    };
                    title = section.to_owned();
                } else if let Some(heading) = text.lines().next().and_then(|s| s.strip_prefix("### ")) {
                    title = heading.trim_matches('`').to_ascii_lowercase().replace(' ', "-");
                }
            }
            let first = text.lines().next().unwrap_or_default();
            let mut names = if fence.is_none() { names(first) } else { vec![] };
            let component = first.starts_with("| `") && first.split('|').count() >= 7;
            if component {
                let fields = first.split('|').nth(2).unwrap_or_default();
                let part = names.first().cloned().unwrap_or_default();
                let fields: Vec<_> = fields.split('`').skip(1).step_by(2).collect();
                if !fields.is_empty() {
                    names = fields.iter().map(|field| format!("{part}.{field}")).collect();
                }
            }
            let page = pages::owner(section, &title, &names, text);
            if names.is_empty() && !first.starts_with('|') {
                let aliases: &[&str] = match (section, title.as_str()) {
                    ("scripts", "sound") => &[
                        "sound.play",
                        "sound.loop",
                        "sound.volume",
                        "sound.effects",
                        "sound.mono",
                        "music.play",
                        "music.stop",
                        "music.pause",
                        "music.resume",
                        "music.volume",
                    ],
                    ("scripts", "haptics") => &["haptic.play", "haptic.on"],
                    ("scripts", "input") => &["input.get", "input.held"],
                    ("scripts", "scenes") => &["scene.load", "scene.name", "on_scene"],
                    ("scripts", "libraries") => &["library"],
                    ("scripts", "data-files") => &["data"],
                    ("scripts", "print") => &["print"],
                    ("scripts", "state") => &["on_restore"],
                    ("scripts", "saves") => &["save.get", "save.set", "save.delete", "save.slots"],
                    ("scripts", "the-language") => {
                        &["math.random", "math.pow", "math.roundeven", "bit32.mul"]
                    }
                    ("ui", _) if text.contains("`ui.focus(entity)`") => &["ui.focus", "ui.focused"],
                    _ => &[],
                };
                names.extend(aliases.iter().map(|s| (*s).to_owned()));
            }
            if names.is_empty() && !first.starts_with('|') && !text.trim().is_empty() {
                names.push(format!("{page}:{title}"));
            }
            if page == "physics" && !first.starts_with('|') {
                for (call, _) in super::examples().filter(|(call, _)| call.starts_with("physics.")) {
                    if text.contains(call) && !names.iter().any(|n| n == call) {
                        names.push(call.into());
                    }
                }
            }
            Entry { page, names, text: text.into(), fence }
        })
        .collect()
}

impl Entry {
    pub fn render(&self) -> String {
        let mut text = self.text.trim().to_owned();
        if self.fence.is_none() {
            if text.starts_with("| `") {
                let header = if text.lines().next().unwrap().split('|').count() >= 7 {
                    "| Component | Field | Type | Default | Meaning |\n| --- | --- | --- | --- | --- |\n"
                } else {
                    "| In a script | Does |\n| --- | --- |\n"
                };
                text = format!("{header}{text}");
            }
        } else {
            text = format!("```{}\n{text}", self.fence.as_deref().unwrap());
        }
        if text.lines().filter(|s| s.starts_with("```")).count() % 2 == 1 {
            text.push_str("\n```");
        }
        text + "\n\n"
    }
}
