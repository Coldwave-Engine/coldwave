//! The unchanged whole-reference generator and its token counter.

const OPENING: &str = "\
# Coldwave scripting reference

Everything a game's script can call, every component the engine draws or simulates, and every key of
the project file. A game is a project file, scenes and Luau scripts; `frost new NAME` makes one to start from.
This page is written by `frost reference` from the engine's own text: do not edit it.
";

/// Whether the page prints the row that says what each component is, above its fields.
/// The rows are the reference's own text either way: they are in the crates' tables, and
/// `world.components` and `--types` read them there. Off, they are left off this page,
/// preserving the legacy output; a component with no fields keeps its row, which is
/// all its table has of it.
const PARTS_SAID: bool = false;

/// The whole reference, in Markdown.
pub fn text() -> String {
    let page = page();
    if PARTS_SAID {
        page
    } else {
        unsaid(&page)
    }
}

fn page() -> String {
    let mut page = String::from(OPENING);
    page.push_str("\n## Scripts\n\n");
    page.push_str(&under(
        include_str!("../../../frost_script/reference.md")
            .trim_start_matches("# The script API\n")
            .trim_start(),
    ));
    page.push_str("\n## What is drawn\n\n");
    page.push_str(
        "An entity is drawn when it has a `Transform` and one or more of `Rect`, `Sprite`, `Text` and\n\
         `Tilemap`. These are the components the engine declares; a game declares its own in the\n\
         project file's `[components]` table, and scripts read and write both kinds the same way.\n\n",
    );
    page.push_str(&under(include_str!("../../../frost_render/reference.md")));
    page.push_str("\n## Animation\n\n");
    page.push_str(&under(
        include_str!("../../../frost_anim/reference.md").trim_start_matches("# Animation\n").trim_start(),
    ));
    page.push_str("\n## Physics\n\n");
    page.push_str(&under(
        include_str!("../../../frost_physics/reference.md").trim_start_matches("# Physics\n").trim_start(),
    ));
    page.push_str("\n## Interface\n\n");
    page.push_str(&under(
        include_str!("../../../frost_ui/reference.md").trim_start_matches("# Interface\n").trim_start(),
    ));
    page.push_str("\n## The project file\n\n");
    page.push_str(&under(crate::REFERENCE.trim_start_matches("# The project file\n").trim_start()));
    page
}

/// The cells of a table's row: `| Component | Field | Type | Default | Meaning |`. The
/// first four hold no `|`; the meaning may (`\\|`), so it is the rest of the line.
fn cells(line: &str) -> Option<Vec<&str>> {
    let cells: Vec<&str> = line.strip_prefix('|')?.splitn(5, '|').map(str::trim).collect();
    (cells.len() == 5).then_some(cells)
}

/// `page` without the rows that say what a component is, of the components whose fields
/// have rows.
fn unsaid(page: &str) -> String {
    let rows = || page.lines().filter_map(cells);
    let fielded: Vec<&str> = rows().filter(|cells| !cells[1].is_empty()).map(|cells| cells[0]).collect();
    let said = |line: &str| {
        cells(line).is_some_and(|cells| cells[1..4] == ["", "", ""] && fielded.contains(&cells[0]))
    };
    page.lines()
        .filter(|line| !said(line))
        .fold(String::with_capacity(page.len()), |out, line| out + line + "\n")
}

/// `text` with every heading two levels down, so that it sits under a heading of the
/// page. A `#` at the start of a line inside a code block is not a heading.
fn under(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 64);
    let mut code = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
        }
        if !code && line.starts_with("# ") {
            out.push_str("##");
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// About how many tokens a language model reads `text` as. No tokenizer is built in, so
/// this is a count that errs high for prose and code alike: a run of letters and digits
/// is one token for every four characters, rounded up, and every other character that is
/// not white space is one.
pub fn tokens(text: &str) -> usize {
    let (mut count, mut run) = (0, 0usize);
    for character in text.chars() {
        if character.is_alphanumeric() {
            run += 1;
            continue;
        }
        count += run.div_ceil(4) + usize::from(!character.is_whitespace());
        run = 0;
    }
    count + run.div_ceil(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_count_words_by_fours_and_every_mark() {
        assert_eq!(tokens(""), 0);
        assert_eq!(tokens("set"), 1);
        assert_eq!(tokens("despawn"), 2);
        assert_eq!(tokens("`set(entity, \"A\")`"), 1 + 1 + 1 + 2 + 1 + 1 + 1 + 1 + 1 + 1);
    }

    #[test]
    fn headings_go_under_the_page_s_and_code_is_left_alone() {
        let moved = under("# Top\ntext\n```toml\n# a comment\n##########\n```\n# Next\n");
        assert_eq!(moved, "### Top\ntext\n```toml\n# a comment\n##########\n```\n### Next\n");
        let page = text();
        assert!(page.starts_with("# Coldwave scripting reference\n"));
        for heading in [
            "\n## Scripts\n",
            "\n### `state`\n",
            "\n## What is drawn\n",
            "\n### Tilemaps\n",
            "\n## Physics\n",
            "\n### A character\n",
        ] {
            assert!(page.contains(heading), "{heading}");
        }
    }

    #[test]
    fn the_rows_that_say_what_a_component_is_are_left_off_the_page_but_not_one_alone() {
        let table = "| `Rect` | | | | Draws a rectangle |\n| `Rect` | `w` | number | 1 | Width |\n| `Screen` | | | | Keeps the entity in place |\nText\n";
        assert_eq!(
            unsaid(table),
            "| `Rect` | `w` | number | 1 | Width |\n| `Screen` | | | | Keeps the entity in place |\nText\n"
        );
        let printed = text();
        assert_eq!(printed.contains("| `Rotation` | | | |"), PARTS_SAID);
        assert!(printed.contains("| `Screen` | | | |"), "a component with no fields keeps its only row");
        // Everything else of the page is all there.
        assert_eq!(printed.lines().count() + if PARTS_SAID { 0 } else { 61 }, page().lines().count());
    }
}
