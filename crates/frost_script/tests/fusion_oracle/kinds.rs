//! The audit of kinds (`kinds.txt`), which the must-refuse test runs once it has
//! every file's refusals: see [`audit`].
use super::{here, Walked};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// How many kinds of operation `kinds.txt` lists as open: findings, each compiled with no
/// fixture method that has it or refused with no file of the corpus. It only goes down.
const KINDS_OPEN: usize = 23;

/// The audit of kinds (`kinds.txt`): every kind of operation the C# compiler has
/// is listed once, as compiled with a method of an oracle fixture that has it, as refused
/// with a file of the must-refuse corpus refused at one, as never met in a script, or as
/// open; and each line is true of the walk as it is now. So a kind the compiler gains, or
/// one the walk comes to take, cannot pass with nothing said of it.
pub(super) fn audit(walked: &impl Walked, out: &Path, refused: &[String]) {
    let mut said = String::new();
    for fixture in [
        "all.cs",
        "calls.cs",
        "coroutines.cs",
        "jobs.cs",
        "flow.cs",
        "gaps.cs",
        "generic.cs",
        "heap.cs",
        "lib.cs",
        "lift.cs",
        "linq.cs",
        "more.cs",
        "reach.cs",
        "rules.cs",
        "sound.cs",
        "sound2.cs",
        "statics.cs",
        "step.cs",
        "table.cs",
        "text.cs",
        "virt.cs",
        "wide.cs",
    ] {
        let source = here().join(fixture).to_string_lossy().into_owned();
        said.push_str(&walked(&source, &out.join("kinds.ir"), &["--auto", "--kinds"]).1);
    }
    fn word(line: &str, at: usize) -> &str {
        line.split(' ').nth(at).unwrap()
    }
    let kinds: BTreeSet<&str> =
        said.lines().filter(|line| line.starts_with("kind ")).map(|line| word(line, 1)).collect();
    let met: BTreeSet<&str> = said.lines().filter(|line| line.starts_with("met ")).collect();
    let compiled: BTreeSet<&str> = met.iter().map(|line| word(line, 1)).collect();
    assert!(kinds.len() > 100 && compiled.len() > 50, "{said}");
    let (mut listed, mut open) = (BTreeSet::new(), 0);
    for line in include_str!("kinds.txt").lines().filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let mut words = line.splitn(3, ' ');
        let (kind, what, shown) = (words.next().unwrap(), words.next().unwrap(), words.next().unwrap());
        assert!(listed.insert(kind), "kinds.txt lists {kind} twice");
        assert!(
            kinds.contains(kind) || kind.starts_with("None/"),
            "the compiler has no kind of operation called {kind}"
        );
        match what {
            "compiled" => {
                assert!(met.contains(format!("met {kind} {shown}").as_str()), "no kind {kind} in {shown}")
            }
            "refused" => {
                let file = shown.strip_prefix("refuse/").unwrap();
                assert!(
                    refused.contains(&format!("refused {kind} {file}")),
                    "{file} is not refused at a {kind}"
                );
            }
            "never" => assert!(
                !refused.iter().any(|line| line.split(' ').nth(1) == Some(kind)),
                "{kind} is refused in the corpus"
            ),
            "open" => open += 1,
            _ => panic!("kinds.txt: {line}"),
        }
        // In exactly one list: what a fixture method that compiled has is compiled.
        assert!(
            what == "compiled" || !compiled.contains(kind),
            "{kind} is in a fixture method that compiled: name it"
        );
    }
    for kind in kinds.iter().chain(&compiled) {
        assert!(
            listed.contains(kind),
            "kinds.txt says nothing of {kind}, a kind of operation the compiler has"
        );
    }
    assert_eq!(open, KINDS_OPEN, "the open kinds of kinds.txt");
}

/// What the walk said of each of `files` (whether it finished, and its words), in their
/// order: each a .NET started for it, eight at a time, each writing a file of its own.
pub(super) fn each(walked: &(impl Walked + Sync), files: &[PathBuf], out: &Path) -> Vec<(bool, String)> {
    let (next, walks) = (AtomicUsize::new(0), Mutex::new(vec![None; files.len()]));
    std::thread::scope(|threads| {
        for _ in 0..8 {
            threads.spawn(|| loop {
                let at = next.fetch_add(1, Ordering::Relaxed);
                let Some(file) = files.get(at) else { break };
                let walk =
                    walked(file.to_str().unwrap(), &out.join(format!("refused-{at}.ir")), &["--kinds"]);
                walks.lock().unwrap()[at] = Some(walk);
            });
        }
    });
    walks.into_inner().unwrap().into_iter().map(Option::unwrap).collect()
}
