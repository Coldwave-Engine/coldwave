//! A game's own unit tests, which `frost test` runs beside its recorded run: the xUnit
//! project in `tests/` beside the project file (`frost add tests` writes one), run by
//! `dotnet test` as any .NET project's are, with `FROST` naming this `frost`, which the
//! tests' `Game.Load` starts as `frost serve` (docs/guide/guides/csharp-testing.md).
//!
//! With C#, `frost` builds them with the engine's rule against the machine's clock and
//! chance (CW105, `Rules.Unreplayable.cs`), so a test that reads either is told what to
//! write instead, as a script is.
//!
//! What it comes to is said on the game's line (`4 C# tests passed`), and a game whose
//! tests fail, or do not build, fails: each failed test's name and message under the line.

use std::path::{Path, PathBuf};
use std::process::Command;

/// What a game's unit tests came to.
pub(crate) struct Ran {
    pub(crate) passed: usize,
    pub(crate) failed: usize,
    /// One line for each test that failed (its name, then its message), or for each error
    /// of a build that failed.
    pub(crate) failures: Vec<String>,
    /// The end of the game's line: `4 C# tests passed`, or what failed.
    pub(crate) said: String,
}

impl Ran {
    pub(crate) fn ok(&self) -> bool {
        self.failed == 0 && self.failures.is_empty()
    }

    /// What `--json` says of them.
    pub(crate) fn json(&self) -> serde_json::Value {
        serde_json::json!({"passed": self.passed, "failed": self.failed, "failures": self.failures})
    }
}

/// The game's test project: `tests/*.csproj` beside the project file.
pub(crate) fn project(game: &Path) -> Option<PathBuf> {
    let folder =
        game.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new(".")).join("tests");
    let mut found: Vec<PathBuf> = std::fs::read_dir(&folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|end| end == "csproj"))
        .collect();
    found.sort();
    found.into_iter().next()
}

/// Runs the tests of `project` with `dotnet test`.
pub(crate) fn run(project: &Path) -> Ran {
    let frost = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("frost"));
    let shown = frost_platform::slashed(project.parent().unwrap_or(project));
    let (dotnet, rules) = match tools() {
        Ok(tools) => tools,
        Err(error) => {
            let said = format!("the C# tests in {shown} were not run: {error}");
            return Ran { passed: 0, failed: 0, failures: vec![said.clone()], said };
        }
    };
    let mut command = Command::new(&dotnet);
    command.args(["test", "--nologo"]).arg(project);
    // The SDK the program is of, for what `dotnet test` starts in turn (the test host).
    if let Some(root) = dotnet.parent().filter(|root| !root.as_os_str().is_empty()) {
        command.env("DOTNET_ROOT", root);
    }
    // The engine's rule against the machine's clock and chance (CW105), for the tests' own
    // code: a test that reads either would pass on one run and fail on the next.
    if let Some(rules) = rules {
        command.arg(format!("-p:FrostRules={}", frost_platform::slashed(&rules)));
    }
    let done = command
        .env("FROST", &frost)
        .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
        .env("DOTNET_NOLOGO", "1")
        .output();
    let output = match done {
        Ok(output) => output,
        Err(error) => {
            let said = format!("the C# tests in {shown} were not run: `dotnet` did not start ({error})");
            return Ran { passed: 0, failed: 0, failures: vec![said.clone()], said };
        }
    };
    let text =
        String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr);
    read(&text, &shown)
}

/// The `dotnet` the tests run with and the engine's rule for them: the SDK's that compiles
/// the game's C#, found as every C# route of the engine finds it (`CsharpHost::test_tools`),
/// so an SDK named by `DOTNET_ROOT` alone runs them too.
#[cfg(feature = "dotnet")]
fn tools() -> Result<(PathBuf, Option<PathBuf>), String> {
    frost_script::CsharpHost::test_tools().map(|(dotnet, rules)| (dotnet, Some(rules)))
}

/// A `frost` with no C# has no lookup of its own, nor the rule: the path's `dotnet`.
#[cfg(not(feature = "dotnet"))]
fn tools() -> Result<(PathBuf, Option<PathBuf>), String> {
    Ok((PathBuf::from("dotnet"), None))
}

/// What `dotnet test` printed, read: its summary line, each failed test with its message,
/// or the errors of a build that failed.
fn read(text: &str, shown: &str) -> Ran {
    let count = |line: &str, name: &str| -> Option<usize> {
        let after = line.split(&format!("{name}:")).nth(1)?;
        after.trim_start().split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
    };
    let summary = text
        .lines()
        .find(|line| line.contains("Failed:") && line.contains("Passed:") && line.contains("Total:"));
    let Some(summary) = summary else {
        // It did not build, or did not run: the errors, each once.
        let mut errors: Vec<String> = Vec::new();
        for line in text.lines().filter(|line| line.contains("error ")) {
            let line = line.trim().split(" [/").next().unwrap_or(line).to_owned();
            if !errors.contains(&line) {
                errors.push(line);
            }
        }
        if errors.is_empty() {
            errors.push(text.trim().lines().last().unwrap_or("`dotnet test` said nothing").to_owned());
        }
        let said = format!("the C# tests in {shown} did not build");
        return Ran { passed: 0, failed: 0, failures: errors, said };
    };
    let (passed, failed) = (count(summary, "Passed").unwrap_or(0), count(summary, "Failed").unwrap_or(0));
    // A failed test is `  Failed NAME [TIME]`, then `  Error Message:` and its lines.
    let mut failures = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(name) = line.trim_start().strip_prefix("Failed ").filter(|_| !line.contains("Failed:"))
        else {
            continue;
        };
        let name = name.rsplit_once(" [").map_or(name, |(name, _)| name).trim().to_owned();
        let mut message = Vec::new();
        if lines.peek().is_some_and(|next| next.trim() == "Error Message:") {
            lines.next();
            while let Some(next) =
                lines.peek().filter(|next| next.trim() != "Stack Trace:" && !next.trim().is_empty())
            {
                message.push(next.trim().to_owned());
                lines.next();
            }
        }
        failures.push(format!("{name}: {}", message.join(" ")));
    }
    let tests = |n: usize| if n == 1 { "1 C# test".to_owned() } else { format!("{n} C# tests") };
    let said = match failed {
        0 => format!("{} passed", tests(passed)),
        _ => format!("{} of {} failed", tests(failed), passed + failed),
    };
    Ran { passed, failed, failures, said }
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn what_dotnet_test_prints_is_read_for_counts_and_each_failure() {
        let printed = "  Tests -> /g/tests/bin/Debug/net11.0/Tests.dll\n[xUnit.net 00:00:00.41]     SwirlTests.Fails [FAIL]\n  Failed SwirlTests.Fails [12 ms]\n  Error Message:\n   Assert.Equal() Failure: Values differ\nExpected: 3\nActual:   2\n  Stack Trace:\n     at SwirlTests.Fails() in /g/tests/SwirlTests.cs:line 9\n\nFailed!  - Failed:     1, Passed:     3, Skipped:     0, Total:     4, Duration: 2 s - Tests.dll (net11.0)\n";
        let ran = read(printed, "g/tests");
        assert_eq!((ran.passed, ran.failed), (3, 1));
        assert_eq!(
            ran.failures,
            ["SwirlTests.Fails: Assert.Equal() Failure: Values differ Expected: 3 Actual:   2"]
        );
        assert_eq!(ran.said, "1 C# test of 4 failed");
        let passing = read("Passed!  - Failed:     0, Passed:     2, Skipped:     0, Total:     2, Duration: 1 s - Tests.dll (net11.0)\n", "g/tests");
        assert!(passing.ok());
        assert_eq!(passing.said, "2 C# tests passed");
        let broken = read("/g/tests/T.cs(4,9): error CS0103: The name 'x' does not exist in the current context [/g/tests/Tests.csproj]\n/g/tests/T.cs(4,9): error CS0103: The name 'x' does not exist in the current context [/g/tests/Tests.csproj]\n", "g/tests");
        assert!(!broken.ok());
        assert_eq!(
            broken.failures,
            ["/g/tests/T.cs(4,9): error CS0103: The name 'x' does not exist in the current context"]
        );
        assert_eq!(broken.said, "the C# tests in g/tests did not build");
    }
}
