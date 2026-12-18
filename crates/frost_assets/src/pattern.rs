//! A file pattern, as a project file's lists of files take one (`models`, an atlas's
//! `pictures`): a path from the project file's folder whose last part may hold `*`,
//! which stands for any run of characters in one file's name, `/` never among them.
//! Nothing else is special: no `**`, no `?`, no braces, and no `*` in a folder's name.
//! A pattern matches against a list of the names that are there, so the same rule holds
//! where the files are a folder on a disk and where they are a list a web page fetched.

/// The names in `names` that `pattern` matches, in sorted order (by their bytes), each
/// once. A pattern with no `*` is a name of its own and must be among them. The error
/// says what is wrong with the pattern, or that it matched nothing, as the end of a
/// sentence about it.
pub fn matching<'a>(pattern: &str, names: impl IntoIterator<Item = &'a str>) -> Result<Vec<String>, String> {
    let (folder, file) = match pattern.rfind('/') {
        Some(at) => (&pattern[..=at], &pattern[at + 1..]),
        None => ("", pattern),
    };
    if pattern.contains("**") {
        return Err("it has `**`, which a pattern does not have: a `*` matches in one folder only".to_owned());
    }
    if folder.contains('*') {
        return Err("it has a `*` in a folder's name; only a file's name may have one".to_owned());
    }
    if let Some(other) = ['?', '[', '{'].into_iter().find(|special| pattern.contains(*special)) {
        return Err(format!("it has `{other}`, which a pattern does not have: only `*` stands for anything"));
    }
    if file.is_empty() {
        return Err("it names a folder, not files".to_owned());
    }
    let mut found: Vec<String> = names
        .into_iter()
        .filter_map(|name| {
            name.strip_prefix(folder).filter(|rest| !rest.contains('/')).map(|rest| (name, rest))
        })
        .filter(|(_, rest)| matches(file, rest))
        .map(|(name, _)| name.to_owned())
        .collect();
    found.sort();
    found.dedup();
    if found.is_empty() {
        return Err(if file.contains('*') {
            "it matches no file".to_owned()
        } else {
            "there is no such file".to_owned()
        });
    }
    Ok(found)
}

/// Whether a name with no folder (an atlas's frame) is what `pattern` says: its parts in
/// order, each `*` any run of characters, `/` among them too.
pub fn fits(pattern: &str, name: &str) -> bool {
    matches(pattern, name)
}

/// Names in the order a person counts them: a run of digits is compared as the number it
/// is (`run_9` before `run_10`), the rest by its bytes; names the same that way by their bytes.
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (mut left, mut right) = (a.as_bytes(), b.as_bytes());
    loop {
        match (left.first(), right.first()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let run = |text: &[u8]| text.iter().take_while(|c| c.is_ascii_digit()).count();
                let (one, two) = (run(left), run(right));
                let trim = |digits: &[u8]| {
                    let zeros = digits.iter().take_while(|c| **c == b'0').count();
                    digits[zeros..].to_vec()
                };
                let (x, y) = (trim(&left[..one]), trim(&right[..two]));
                let by = x.len().cmp(&y.len()).then_with(|| x.cmp(&y));
                if by != Ordering::Equal {
                    return by;
                }
                (left, right) = (&left[one..], &right[two..]);
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(y);
                }
                (left, right) = (&left[1..], &right[1..]);
            }
        }
    }
}

/// Whether `name` is `pattern`'s parts in order, each `*` any run of characters.
fn matches(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or("");
    let Some(mut rest) = name.strip_prefix(first) else { return false };
    let parts: Vec<&str> = parts.collect();
    let Some((last, middle)) = parts.split_last() else { return rest.is_empty() };
    for part in middle {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    rest.len() >= last.len() && rest.ends_with(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 7] = [
        "art/hero/run_1.png",
        "art/hero/run_0.png",
        "art/hero/idle.png",
        "art/hero/old/run_9.png",
        "art/crate.glb",
        "art/crate.gltf",
        "main.luau",
    ];

    #[test]
    fn a_star_is_any_run_of_a_file_s_name_in_one_folder_matched_in_sorted_order() {
        let found = |pattern: &str| matching(pattern, NAMES);
        assert_eq!(found("art/hero/run_*.png").unwrap(), ["art/hero/run_0.png", "art/hero/run_1.png"]);
        assert_eq!(found("art/hero/*").unwrap().len(), 3, "not the folder inside it");
        assert_eq!(found("art/*.gl*").unwrap(), ["art/crate.glb", "art/crate.gltf"]);
        assert_eq!(found("art/crate.glb").unwrap(), ["art/crate.glb"]);
        assert_eq!(found("*.luau").unwrap(), ["main.luau"]);
        assert_eq!(found("art/hero/*idle*").unwrap(), ["art/hero/idle.png"], "a star may be empty");
        assert_eq!(found("art/hero/run_*_*.png").unwrap_err(), "it matches no file");
    }

    #[test]
    fn what_a_pattern_cannot_say_is_refused() {
        let refused = |pattern: &str| matching(pattern, NAMES).unwrap_err();
        assert_eq!(
            refused("art/*/run_0.png"),
            "it has a `*` in a folder's name; only a file's name may have one"
        );
        assert!(refused("art/**").starts_with("it has `**`"));
        assert!(refused("art/hero/run_?.png").starts_with("it has `?`"));
        assert!(refused("art/{a,b}.png").starts_with("it has `{`"));
        assert_eq!(refused("art/"), "it names a folder, not files");
        assert_eq!(refused("art/ghost.glb"), "there is no such file");
        assert_eq!(refused("art/ghost*.glb"), "it matches no file");
    }

    #[test]
    fn names_are_counted_as_a_person_counts_them() {
        let mut names = vec!["run_10", "run_9", "run_1", "idle", "run_02", "run_2"];
        names.sort_by(|a, b| natural(a, b));
        assert_eq!(names, ["idle", "run_1", "run_02", "run_2", "run_9", "run_10"]);
        assert!(fits("run_*", "run_10") && !fits("run_*", "walk_1"));
    }

    #[test]
    fn parts_are_found_in_order_and_do_not_overlap() {
        assert!(matches("a*b*c", "a-b-c"));
        assert!(!matches("a*b*c", "a-c-b"));
        assert!(!matches("ab*ba", "aba"), "the two ends may not share a letter");
        assert!(matches("*", ""));
        assert!(matches("x", "x") && !matches("x", "xy"));
    }
}
