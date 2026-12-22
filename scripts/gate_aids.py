"""What `scripts/verify` does around its checks, which changes what no check says.

  python3 scripts/gate_aids.py disk           before a gate, when the disk is nearly full: the
                                              build folders likely no longer needed (below)
  python3 scripts/gate_aids.py rerun JUNIT CONFIG
                                              each test nextest's junit file has failed, run once
                                              more alone by the gate's profile in CONFIG (the
                                              run's copy of .config/nextest.toml): FLAKY when it
                                              passes then

THE DISK. On 20 Dec 2026 the disk came to 0 bytes free with the build folders of finished
worktrees, and no gate could run. When less than `LOW` is free, the gate lists the build folders
of the other worktrees of this clone whose commit is in origin/main and that have nothing
uncommitted, with their sizes, largest first. It deletes nothing: whoever reads it decides. The
main checkout is never listed (its target/ holds the gate's record), nor the worktree the gate
runs in. Whether a worktree has something uncommitted is asked with untracked files shown,
whatever its git configuration says.

A FAILED TEST, ONCE MORE. When the tests fail, each test that failed runs once more alone (of the
same build and the gate's profile, with its time limit, as the gate's run had them), and is said
`FLAKY: passed on rerun` when nextest says it
passed, else `failed again on rerun`. A rerun that ran no test is no pass. The stage still FAILS
either way: a test that fails once fails the gate, and its name is said so the cause is found and
the test put on a list, never hidden by a retry (the gate's nextest profile has none).

`prove` is these two held on throwaway inputs; `scripts/affected check` runs it.
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

LOW = 40 * 10**9
# A worktree's build output, from its top.
BUILDS = ("target",)
# More failures than this are no flake: the tree is broken, and the reruns would cost minutes.
AT_MOST = 8


def git(root, *args):
    return subprocess.run(["git", "-C", str(root), *args], capture_output=True, text=True)


def worktrees(root):
    """(path, commit) of each worktree of the clone but the main checkout and `root`'s own."""
    listed, path = [], None
    for line in git(root, "worktree", "list", "--porcelain").stdout.split("\n"):
        if line.startswith("worktree "):
            path = line[len("worktree "):]
        elif line.startswith("HEAD ") and path:
            listed.append((path, line[len("HEAD "):]))
    here = os.path.realpath(root)
    return [(path, commit) for path, commit in listed[1:] if os.path.realpath(path) != here]


def size(folder):
    """Its size in bytes, or None when `du` did not say within a minute."""
    try:
        said = subprocess.run(["du", "-sk", str(folder)], capture_output=True, text=True, timeout=60)
        return int(said.stdout.split()[0]) * 1024
    except (subprocess.TimeoutExpired, ValueError, IndexError):
        return None


def finished(root, path, commit, main):
    """The build folders of a worktree whose commit is in `main` and that has nothing uncommitted."""
    builds = [Path(path) / name for name in BUILDS if (Path(path) / name).is_dir()]
    if not builds or git(root, "merge-base", "--is-ancestor", commit, main).returncode != 0:
        return []
    status = git(path, "status", "--porcelain", "--untracked-files=normal", "--ignore-submodules=none")
    return builds if status.returncode == 0 and not status.stdout.strip() else []


def gb(size_of):
    return "%6.1f GB" % (size_of / 10**9) if size_of is not None else "  ?     "


def disk(root, low=LOW, free=None):
    """The lines to print before a gate: none while `low` or more is free."""
    free = shutil.disk_usage(root).free if free is None else free
    if free >= low:
        return []
    main = git(root, "rev-parse", "-q", "--verify", "refs/remotes/origin/main").stdout.strip()
    head = ["== DISK: %.0f GB free, under %.0f GB." % (free / 10**9, low / 10**9)]
    if not main:
        return head + ["   No origin/main to tell finished worktrees by."]
    with ThreadPoolExecutor(8) as pool:
        folders = [f for found in pool.map(lambda w: finished(root, *w, main), worktrees(root)) for f in found]
        sizes = list(pool.map(size, folders))
    if not folders:
        return head + ["   No worktree merged into origin/main and clean has a build folder."]
    rows = sorted(zip(sizes, folders), key=lambda row: -(row[0] or 0))
    return (head + ["   Build folders of worktrees merged into origin/main with nothing uncommitted"
                    " (nothing is deleted here; delete by hand what is no longer needed):"]
            + ["   %s  %s" % (gb(s), f) for s, f in rows]
            + ["   %s  in all" % gb(sum(s for s in sizes if s))])


def failed_tests(junit):
    """(binary, test) of each test the junit file has failed, in its order."""
    import xml.etree.ElementTree as ElementTree

    try:
        suites = ElementTree.parse(junit).getroot().iter("testsuite")
    except (OSError, ElementTree.ParseError):
        return []
    return [(suite.get("name"), case.get("name")) for suite in suites for case in suite.iter("testcase")
            if any(child.tag in ("failure", "error") for child in case)]


def alone(binary, test, config):
    """The command that runs one test of the gate's build by itself, by the gate's profile as the
    run's own configuration has it: a rerun that hangs is stopped as the gate's tests are."""
    return ["cargo", "nextest", "run", "--workspace", "--profile", "gate", "--config-file", config, "--cargo-quiet",
            "-E", "binary_id(=%s) & test(=%s)" % (binary, test)]


def passed_alone(code, out):
    return code == 0 and re.search(r"\b1 tests? run: 1 passed\b", out) is not None


def rerun(junit, config, run):
    """Each failed test run once more alone by `run(command)` (its exit status and output): a line
    each, and the names of those that passed."""
    tests = failed_tests(junit)
    said, flaky = [], []
    for binary, test in tests[:AT_MOST]:
        name = "%s %s" % (binary, test)
        if passed_alone(*run(alone(binary, test, config))):
            flaky.append(name)
            said.append("FLAKY: passed on rerun, failed first: %s" % name)
        else:
            said.append("failed again on rerun: %s" % name)
    if len(tests) > AT_MOST:
        said.append("%d more failed, not run again: more than %d failures is no flake" % (len(tests) - AT_MOST, AT_MOST))
    if flaky:
        said.append("THE TESTS STILL FAIL: %d passed alone after failing (FLAKY above); find each one's cause" % len(flaky))
    return said, flaky


def prove():
    """These two on throwaway inputs: what is wrong, said."""
    bad = []
    with tempfile.TemporaryDirectory(prefix="gate aids proof-") as folder:
        junit = os.path.join(folder, "junit.xml")
        with open(junit, "w", encoding="utf-8") as file:
            file.write('<testsuites><testsuite name="frost_cli::test"><testcase name="a"><failure/></testcase>'
                       '<testcase name="b"/><testcase name="c"><error/></testcase></testsuite>'
                       '<testsuite name="frost_core"><testcase name="d"><failure/></testcase></testsuite></testsuites>')
        answers = {"a": (0, "Summary [ 1.0s] 1 test run: 1 passed, 900 skipped"), "c": (1, "1 test run: 0 passed, 1 failed"),
                   "d": (0, "Summary [ 0.1s] 0 tests run: 0 passed, 12 skipped")}
        asked = []

        def run(command):
            asked.append(command)
            return answers[command[-1].rsplit("=", 1)[1].rstrip(")")]
        said, flaky = rerun(junit, "/gate/nextest.toml", run)
        if asked[0][asked[0].index("--profile") + 1:asked[0].index("--profile") + 4] != ["gate", "--config-file", "/gate/nextest.toml"]:
            bad.append("gate_aids: a rerun is not of the gate's profile in the run's own configuration (its time limit stops a hung test)")
        if asked[0] != alone("frost_cli::test", "a", "/gate/nextest.toml") or len(asked) != 3:
            bad.append("gate_aids: a failed test is not run alone by its binary and name: %s" % asked)
        if flaky != ["frost_cli::test a"]:
            bad.append("gate_aids: FLAKY should be the test that passed alone, not %s (a rerun of no test is no pass)" % flaky)
        if not said[-1].startswith("THE TESTS STILL FAIL"):
            bad.append("gate_aids: a flaky test does not say the tests still fail")

        top = Path(folder)
        env = dict(os.environ, GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull, GIT_AUTHOR_NAME="Gate",
                   GIT_AUTHOR_EMAIL="gate@example.invalid", GIT_COMMITTER_NAME="Gate", GIT_COMMITTER_EMAIL="gate@example.invalid")
        for name in [n for n in env if n.startswith("GIT_") and n not in ("GIT_CONFIG_NOSYSTEM", "GIT_CONFIG_GLOBAL")
                     and not n.startswith(("GIT_AUTHOR", "GIT_COMMITTER"))]:
            env.pop(name)

        def sh(root, *args):
            subprocess.run(["git", "-C", str(root), *args], env=env, check=True, capture_output=True)
        main = top / "main"
        main.mkdir()
        sh(main, "init", "-q", "--initial-branch=main")
        (main / ".gitignore").write_text("target/\n")
        sh(main, "add", "-A")
        sh(main, "commit", "-qm", "one")
        sh(main, "update-ref", "refs/remotes/origin/main", "HEAD")
        (main / "target").mkdir()
        for name in ("landed", "dirty", "ahead"):
            sh(main, "worktree", "add", "-q", "-b", name, str(top / name))
            (top / name / "target").mkdir()
        (top / "dirty" / "new.txt").write_text("not committed\n")
        # A worktree that hides untracked files from `git status` by its own configuration is
        # still dirty.
        sh(top / "dirty", "config", "status.showUntrackedFiles", "no")
        (top / "ahead" / "more.txt").write_text("more\n")
        sh(top / "ahead", "add", "-A")
        sh(top / "ahead", "commit", "-qm", "not landed")
        if disk(main, low=10, free=11):
            bad.append("gate_aids: the disk is said with room to spare")
        listed = [line for line in disk(main, low=40 * 10**9, free=3 * 10**9) if line.rstrip().endswith("target")]
        if len(listed) != 1 or not listed[0].endswith(os.path.join("landed", "target")):
            bad.append("gate_aids: under 40 GB free, the one build folder to list is landed's, not %s" % listed)
        # Run from inside a finished worktree, its own build folder is not listed.
        if [line for line in disk(top / "landed", low=40 * 10**9, free=3 * 10**9) if line.rstrip().endswith("target")]:
            bad.append("gate_aids: the worktree the gate runs in lists its own build folder")
        if not all((top / name / "target").is_dir() for name in ("main", "landed", "dirty", "ahead")):
            bad.append("gate_aids: a build folder was deleted")
    return bad


def main(args):
    root = Path(__file__).resolve().parent.parent
    if args == ["disk"]:
        print("".join(line + "\n" for line in disk(root)), end="")
    elif args[:1] == ["rerun"] and len(args) == 3:
        def run(command):
            done = subprocess.run(command, cwd=root, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
            return done.returncode, done.stdout
        print("".join(line + "\n" for line in rerun(args[1], args[2], run)[0]), end="")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
