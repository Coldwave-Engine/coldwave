//! `has_key` and `has_node` look only at the lines that hold the word: held to a walk over
//! every line, which is what they did before.

use super::{has_key, has_node};

fn walked_key(text: &str, word: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim();
        let given = line.strip_prefix(word).is_some_and(|rest| rest.trim_start().starts_with('='));
        let table = line.strip_prefix('[').and_then(|rest| rest.split(']').next());
        given || table.is_some_and(|name| name.trim().rsplit('.').next().map(str::trim) == Some(word))
    })
}

fn walked_node(text: &str) -> bool {
    let rest =
        |line: &str| line.trim_start().strip_prefix("Node").map(|rest| rest.trim_start().starts_with('='));
    text.lines().any(|line| rest(line) == Some(true))
}

#[test]
fn a_key_is_found_on_the_lines_that_hold_its_word_as_on_every_line() {
    let texts = [
        "",
        "Node",
        "Node = {}",
        "  Node  = { x = 1 }\r\n",
        "[a]\r\nBody = { kind = \"static\" }\r\n",
        "[a.Body]\nx = 1\n",
        "[ a . Body ]\n",
        "[[a.Body]]\n",
        "[a.Bodyx]\nBodyx = 1\nx = \"Body = 1\"\n# Body = 1\n",
        "[a]\nNodes = {}\nNode.x = 1\nANode = {}\n",
        "[a.Node]\n",
        "\u{a0}Collider = {}\n",
        "x = 1\nCollider",
        "Collider =",
        "[a]\nT = { x = 1 }\n[b.Collider\n",
    ];
    for text in texts {
        for word in ["Body", "Collider", "Node", "a", "x"] {
            assert_eq!(has_key(text, word), walked_key(text, word), "{word} in {text:?}");
        }
        assert_eq!(has_node(text), walked_node(text), "{text:?}");
    }
}
