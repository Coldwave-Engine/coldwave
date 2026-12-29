"""The tests a feature turns on, and whether any stage of the gate compiles them.

A test under `#[cfg(feature = "dotnet")]` is no test at all in a build without the feature, and a
file of nothing else then says `0 tests`, which looks like a pass: on 24 Dec 2026 fifteen files
of C# tests stood in no stage. So `scripts/affected check` asks here, of every test
under a `cfg`, whether one of `scripts/verify`'s own test commands makes that `cfg` true: the
features are followed as cargo turns them on, from a command's packages and `--features` through
the manifests, and the `cfg` is worked out, not searched for a word.

What it cannot see: a test that asks for a feature as it runs (`cfg!`), and one a macro writes.
"""
import re


class Features:
    """What each test command of `scripts/verify` compiles, and the tests that none does."""

    # Tests (or whole test binaries) no stage compiles, each with why.
    APART = {
        "frost_cli::mobile": "a simulator or an emulator runs it, asked for by FROST_IOS_TESTS and FROST_ANDROID_TESTS",
    }

    def __init__(self, meta, verify):
        """`meta` is cargo's metadata of the workspace, `verify` the gate's code."""
        self.packages = {package["name"]: package for package in meta["packages"]}
        # A crate's own tests by the name of what they are in: its library, or its program.
        self.own = {}
        for name, package in self.packages.items():
            targets = [target for target in package["targets"] if {"lib", "rlib", "bin"} & set(target["kind"])]
            self.own[name] = min(targets, key=lambda target: "bin" in target["kind"])["name"] if targets else name
        # The csharp stage builds once and runs by lanes what it built: what no lane names never runs.
        self.lanes = set(" ".join(re.findall(r"^ *csharp_lane ([a-z0-9_ ]+)$", verify, re.M)).split())
        self.runs = []  # (packages, features turned on, test binaries, the names of `own` run, the filter)
        code = verify.replace("\\\n", " ")
        for line in re.findall(r"cargo (?:test|nextest run) ([^\n]*)", code):
            words = line.split(" -- ")[0].split()
            given = lambda flag: [words[at + 1] for at, word in enumerate(words[:-1]) if word == flag]
            if "--doc" in words or "$" in "".join(given("--test")):
                continue
            named = given("-p") or list(self.packages)
            features = set() if "--no-default-features" in words else {(name, "default") for name in named}
            for text in ",".join(given("--features")).split(","):
                if text:
                    features |= {tuple(text.split("/"))} if "/" in text else {(name, text) for name in named}
            tests = set(given("--test"))
            every = not tests and "--lib" not in words
            units = {self.own[name] for name in named if every or ("--lib" in words and self.own[name] == name)} | set(given("--bin"))
            if "--no-run" in words and "--workspace" not in words:
                tests, units = tests & self.lanes, units & self.lanes
            last = words[-1] if "--lib" in words and words[-2] == "--lib" and not words[-1].startswith(("-", ">")) else ""
            self.runs.append((set(named), self.closed(features, named), tests, units, last))

    def closed(self, features, named):
        """Every feature that `features` of the packages `named` turn on, in what they are built from too."""
        on, todo, built = set(), list(features), set()

        def build(name):
            if name in built or name not in self.packages:
                return
            built.add(name)
            for dep in self.packages[name]["dependencies"]:
                if dep["name"] in self.packages and not dep["optional"]:
                    asked(dep)

        def asked(dep):
            build(dep["name"])
            todo.extend((dep["name"], feature) for feature in dep["features"] + ["default"] * dep["uses_default_features"])

        for name in named:
            build(name)
        while todo:
            name, feature = todo.pop()
            if (name, feature) in on or name not in self.packages:
                continue
            on.add((name, feature))
            for said in self.packages[name]["features"].get(feature, []):
                other, _, rest = said.replace("dep:", "").replace("?", "").partition("/")
                if not said.startswith("dep:") and not rest:
                    todo.append((name, said))
                    continue
                for dep in self.packages[name]["dependencies"]:
                    if (dep["rename"] or dep["name"]) == other and "?" not in said:
                        asked(dep)
                    if (dep["rename"] or dep["name"]) == other and rest:
                        todo.append((dep["name"], rest))
        return on

    @staticmethod
    def holds(cfg, on):
        """Whether a `cfg` holds with the features `on` in a test build; what it asks of the
        machine (`unix`) is taken to hold."""
        words = re.findall(r'feature = "[^"]*"|\w+(?: = "[^"]*")?|[(),]', cfg)

        def one():
            word = words.pop(0)
            if word not in ("all", "any", "not"):
                return word[11:-1] in on if word.startswith("feature = ") else None if word != "test" else True
            words.pop(0)
            each = []
            while words[0] != ")":
                each.append(one())
                if words[0] == ",":
                    words.pop(0)
            words.pop(0)
            if word == "not":
                return None if each[0] is None else not each[0]
            end = word == "any"
            return end if end in each else None if None in each else not end

        return one() is not False

    @staticmethod
    def gated(text):
        """(what stands under it, its name, the `cfg`s over it) for each test of a source file, and
        each module, whose own lines or file they are over."""
        whole = re.findall(r"^#!\[cfg\((.*)\)\]$", text, re.M)
        over, test, inside = [], False, []
        for line in text.split("\n"):
            bare, margin = line.strip(), len(line) - len(line.lstrip())
            if bare == "}" and inside and inside[-1][0] == margin:
                inside.pop()
            cfg = re.fullmatch(r"#\[cfg\((.*)\)\]", bare)
            if cfg:
                over.append(cfg.group(1))
            elif bare == "#[test]":
                test = True
            elif bare and not bare.startswith("#["):
                item = re.match(r"(?:pub(?:\([^)]*\))? )?(fn|mod) (\w+)", bare)
                if item and (test or item.group(1) == "mod"):
                    all_over = whole + [cfg for _, _, held in inside for cfg in held] + over
                    yield item.group(1), "::".join([name for _, name, _ in inside] + [item.group(2)]), all_over
                    if item.group(1) == "mod" and bare.endswith("{"):
                        inside.append((margin, item.group(2), over))
                over, test = [], False

    def left_out(self, graph, sources):
        """The tests that no command compiles, of `sources` (each path's code)."""
        said, over = [], {}

        def module(path):
            parts = path[:-3].split("/")[3:]
            return [part for part in parts if part not in ("lib", "main", "mod")]

        rust = sorted((path for path in sources if path.endswith(".rs") and graph.crate_of(path)), key=lambda path: (path.count("/"), path))
        found = {path: list(self.gated(sources[path])) for path in rust}
        # What stands over a module's line stands over its file, and the files under that.
        for path in rust:
            for what, name, cfgs in found[path]:
                if what == "mod":
                    top = "/".join(path.split("/")[:3])
                    over.setdefault((top, *module(path), *name.split("::")), []).append(cfgs)
        for path in rust:
            parts = path.split("/")
            package, top, names = parts[1], "/".join(parts[:3]), module(path)
            binary = graph.owner(path) if parts[2] == "tests" else None
            if parts[2] not in ("src", "tests") or (parts[2] == "tests" and binary is None):
                continue
            # A module declared twice has two forms, one for each side of a feature.
            forms = [over.get((top, *names[:end]), []) for end in range(1, len(names) + 1)]
            above = [cfg for form in forms if len(form) == 1 for cfg in form[0]]
            for what, name, cfgs in found[path]:
                full = "::".join([*names, name])
                called = "::".join([package, *([binary] if binary else []), full if not binary else name])
                if what == "mod" or not above + cfgs or called in self.APART or "%s::%s" % (package, binary) in self.APART:
                    continue
                if not any(
                    package in named and (binary in tests or not tests and not only if binary else self.own[package] in units and full.startswith(only))
                    and all(self.holds(cfg, {feature for of, feature in on if of == package}) for cfg in above + cfgs)
                    for named, on, tests, units, only in self.runs
                ):
                    said.append("%s: no stage of the gate compiles the test %s: its cfg is %s, and no `cargo test` of scripts/verify"
                                " that runs %s turns that on" % (path, name, " and ".join(dict.fromkeys(above + cfgs)), binary or "the crate's own tests"))
        return said


def prove(graph, meta, verify, sources):
    """What is wrong, said: the tests no stage compiles; and this check held on a test it must
    find and one it must not, or it could pass by finding nothing."""
    features = Features(meta, verify)
    said = features.left_out(graph, sources)
    for text, found in (('#![cfg(feature = "party-test")]\n#[test]\nfn a() {}\n', 1), ('#[cfg(feature = "relay")]\n#[test]\nfn a() {}\n', 0),
                        ('mod b {\n    #[cfg(not(any(test, feature = "relay")))]\n    #[test]\n    fn a() {}\n}\n', 1)):
        if len(features.left_out(graph, {"crates/frost_cli/tests/web.rs": text})) != found:
            said.append("scripts/gate_features.py does not find %d tests left out in %r" % (found, text))
    for name in features.APART:
        test = name.rsplit("::", 1)[-1]
        if not any("fn %s(" % test in text for text in sources.values()) and test not in graph.tests[name.split("::")[0]]:
            said.append("scripts/gate_features.py sets %s apart, which is gone" % name)
    return said
