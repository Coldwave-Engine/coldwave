"""The pages made from the engine rather than written: never a copy of its facts.

Each function returns [(url, markdown, nav title or None, description)], the first the
section's own page and any others its children.
"""
import re
import subprocess

from . import md


def tokens(text):
    """The engine's own count (ven_remote's `reference::tokens`): a word is a token per
    four letters or digits, and every other mark that is not a space is one."""
    count = run = 0
    for character in text:
        if character.isalnum():
            run += 1
            continue
        count += -(-run // 4) + (0 if character.isspace() else 1)
        run = 0
    return count + -(-run // 4)


def said(ven, *argv):
    done = subprocess.run([ven, *argv], capture_output=True, text=True)
    if done.returncode != 0:
        raise SystemExit(f"{ven} {' '.join(argv)} failed:\n{done.stdout}{done.stderr}")
    return done.stdout


def reference(ven):
    """The scripting reference as the binary prints it (`ven reference PAGE`), in its
    index's order: never a copy kept by hand."""
    index = said(ven, "reference", "index")
    names = re.findall(r"^- `([^`]+)`: (.*)$", index, re.MULTILINE)
    core = said(ven, "reference", "core")
    intro = ("# Scripting reference\n\nEvery call a script can make and every component a scene can "
             "use, a page a subject. These pages are written by the engine itself, so they always "
             "match your `ven`: `ven reference` prints the same text offline, and the editor shows it "
             "too. If you are new, read [your first game](../start/first-game.md) first, then "
             "[the core](core.md), the one short page that covers everyday game-making, and open "
             "a page below when you need it. `ven reference CALL` opens one entry.\n\n"
             "| Page | Use when |\n| --- | --- |\n| [core](core.md) | Starting or changing any game: "
             "project shape, edit, check, test, screenshots |\n")
    for name, about in names:
        use = re.sub(r"^Use when ", "", about.split(" Calls:")[0]).rstrip(".")
        intro += f"| [{name}]({name}.md) | {use[:1].upper() + use[1:]} |\n"
    pages = [("reference/index", intro, None, "Every page of the scripting reference, and when to use each.")]
    pages.append(("reference/core", core, "Core", "The core of the scripting reference: the small page every game-making agent reads first."))
    for name, about in names:
        text = lead(pointed(said(ven, "reference", name)), REFERENCE_LEAD)
        # The binary titles a page by its name (`# 3d`); the site, as a reader says it.
        shown = REFERENCE_TITLES.get(name, name.replace("-", " ").capitalize())
        text = re.sub(rf"\A# {re.escape(name)}\s*$", f"# {shown}", text, count=1, flags=re.M)
        pages.append((f"reference/{name}", text, None, about.split(" Calls:")[0]))
    return pages


REFERENCE_TITLES = {"3d": "3D", "ui": "UI", "ecs": "ECS", "csharp": "C#", "kit": "The C# kit"}

REFERENCE_LEAD = ("Part of the [scripting reference](index.md), written by the engine so it matches "
                  "your `ven`. Start with [your first game](../start/first-game.md) if you are new.")


LONG = 150  # words: a paragraph the engine wrote that is longer is shown as its points


def sentences(text):
    """A paragraph's sentences. Nothing inside `code` ends one, and what follows an end
    starts with a capital, a digit, `code`, a bracket or an option."""
    out, start, code = [], 0, False
    for i, c in enumerate(text):
        if c == "`":
            code = not code
        elif c == " " and not code and re.search(r"[.!?][)\"']?$", text[start:i]) and re.match(r"[A-Z0-9`(\[*-]", text[i + 1:i + 2]):
            out.append(text[start:i])
            start = i + 1
    return out + [text[start:]]


LEANS = {"it", "its", "they", "them", "their", "this", "that", "these", "those", "then", "so", "both", "either", "otherwise"}


def points(text):
    """A long paragraph as what it opens with and a list of its points, each word as the
    engine wrote it, so a reader can find one thing in it. A point is a sentence, with the
    sentences after it that lean on it: a short one, or one that opens on `it` or `they`.
    An option that opens a point is set as code."""
    said = sentences(" ".join(text.split()))
    if len(text.split()) < LONG or len(said) < 3:
        return text
    made = [said[0]]
    for one in said[1:]:
        opening = re.findall(r"[a-z]+", " ".join(one.lower().split()[:4]))
        if len(one.split()) < 8 or LEANS & set(opening):
            made[-1] += " " + one
        else:
            made.append(re.sub(r"^(--[\w-]+)", r"`\1`", one))
    return made[0] + "\n\n" + "\n".join(f"- {one}" for one in made[1:])


def pointed(page):
    """A page the engine wrote, each long paragraph of it as its points. A table, a list, a
    heading and a code block are as they were."""
    out, fence = [], False
    for block in re.split(r"\n[ \t]*\n", page):
        if fence or block.lstrip().startswith("```"):
            fence = (block.count("```") % 2 == 1) != fence
        elif re.match(r"[A-Za-z`*(\[]", block) and "\n```" not in block:
            block = points(block)
        out.append(block)
    return "\n\n".join(out)


def lead(text, sentence):
    """A reference page with one sentence for a newcomer under its title."""
    lines = text.split("\n")
    for i, line in enumerate(lines):
        if line.startswith("# "):
            return "\n".join(lines[:i + 1] + ["", sentence] + lines[i + 1:])
    return sentence + "\n\n" + text


def cli(ven, budget):
    """`ven help --all`, a section a command: how to call it and what it does. (`--help` is
    the short list since the command was renamed; the lines name the binary as it is called.)"""
    text = said(ven, "help", "--all")
    blocks, current = [], None
    for line in text.splitlines():
        m = re.match(r"^  [\w-]+ ([a-z]+)\b", line)
        # A short command has its words on its own line, after two spaces or more.
        usage, said_too = (re.split(r"(?<=\S)\s{2,}(?=\S)", line.strip(), maxsplit=1) + [""])[:2]
        if m and (current is None or current[0] != m.group(1) or current[2]):
            current = [m.group(1), [usage], [said_too] if said_too else []]
            blocks.append(current)
        elif m:
            current[1].append(usage)
            if said_too:
                current[2].append(said_too)
        elif current is not None and re.match(r"^\s{6,}\[|^\s{6,12}[A-Z.]+$", line) and not current[2]:
            current[1].append("    " + line.strip())
        elif current is not None and line.strip():
            current[2].append(line.strip())
    merged = {}
    for name, usage, words in blocks:
        merged.setdefault(name, []).append((usage, words))
    head = ("# Command line\n\nEvery command `ven` has, as `ven help --all` prints it: how to call "
            "it, then what it does. Start with [your first game](../start/first-game.md) for the "
            "everyday ones: `new`, `dev`, `check`, `test` and `export`.\n\n")
    sections = []
    # The everyday commands first, as the page's opening names them; the rest as printed.
    everyday = ["new", "dev", "check", "test", "export"]
    order = sorted(merged, key=lambda name: everyday.index(name) if name in everyday else len(everyday))
    for name, entries in ((name, merged[name]) for name in order):
        section = f"## `ven {name}`\n\n"
        for usage, words in entries:
            section += "```sh\n" + "\n".join(usage) + "\n```\n\n" + points(" ".join(words)) + "\n\n"
        sections.append((name, section))
    parts, part = [], []
    for name, section in sections:
        if part and tokens(head + "".join(s for _, s in part) + section) > budget - 800:
            parts.append(part)
            part = []
        part.append((name, section))
    parts.append(part)
    pages = []
    for n, part in enumerate(parts, 1):
        url = "reference/cli" if n == 1 else f"reference/cli-{n}"
        listing = "".join(f"- [`ven {name}`]({'' if m == n else ('cli' if m == 1 else f'cli-{m}') + '.md'}#ven-{name})\n"
                          for m, p in enumerate(parts, 1) for name, _ in p)
        text = (head + listing + "\n" if n == 1 else f"# Command line, part {n} of {len(parts)}\n\nBack to [all commands](cli.md).\n\n")
        text += "".join(s for _, s in part)
        pages.append((url, text, None if n == 1 else f"Command line, part {n}",
                      "Every ven command, how to call it and what it does, from ven --help." if n == 1
                      else holding(f"How to call these ven commands and what each does, part {n} of {len(parts)}", [name for name, _ in part])))
    return pages


def holding(lead, names, most=160):
    """What a page that is one part of a longer one is for: its lead, then the names of what
    it holds, as many as a description has room for and how many more there are."""
    if not names:
        return lead + "."
    fit = len(names)
    while fit > 1 and len(f"{lead}: {', '.join(names[:fit])} and {len(names) - fit} more.") > most:
        fit -= 1
    return f"{lead}: {', '.join(names[:fit])}" + (f" and {len(names) - fit} more." if fit < len(names) else ".")


def protocol(ven, budget):
    """`ven protocol`: a page a group of commands (more when a group is long), each
    command as `ven protocol NAME` says it."""
    listing = subprocess.check_output([ven, "protocol"], text=True)
    names = [line.split(" ", 1)[0] for line in listing.splitlines() if line.strip()]
    groups = {}
    for name in names:
        groups.setdefault(name.split(".")[0], []).append(name)
    index = ("# Protocol commands\n\nThe protocol is how a program talks to a running game: step it, "
             "press its keys, read and change its world, take a picture. The editor, the command "
             "line and AI agents all use these same commands, so anything you can do by hand a "
             "program can do too. Send them as JSON-RPC over standard streams or a local port "
             "(`ven serve`), or as MCP tools (`ven mcp`, where dots become underscores). This list "
             "is written by the engine: `ven protocol NAME` prints one command, and "
             "[the protocol](../concepts/protocol.md) explains the ideas.\n\n"
             "| Group | Commands |\n| --- | --- |\n")
    pages = []
    for group, commands in groups.items():
        parts, part, size = [], [], 0
        for name in commands:
            text = command(subprocess.check_output([ven, "protocol", name], text=True), name)
            if part and size + tokens(text) > budget - 300:
                parts.append(part)
                part, size = [], 0
            part.append((name, text))
            size += tokens(text)
        parts.append(part)
        listed = []
        for n, part in enumerate(parts, 1):
            stem = group if n == 1 else f"{group}-{n}"
            title = group if len(parts) == 1 else f"{group}, part {n} of {len(parts)}"
            body = (f"# Protocol: {title}\n\nThe `{group}` commands a program sends to a running game, "
                    "as the engine describes them: what each takes, what it answers and what it "
                    "does. Back to [all commands](../protocol-commands.md).\n")
            body += "".join("\n" + text for _, text in part)
            listed += [f"[`{name}`](protocol/{stem}.md#{md.slug(name)})" for name, _ in part]
            pages.append((f"reference/protocol/{stem}", body, None,
                          holding(f"What each of the protocol's {group} commands takes, answers and does", [name for name, _ in part])))
        index += f"| {group} | {', '.join(listed)} |\n"
    return [("reference/protocol-commands", index, None, "Every command a program can send to a running game, by group, each linked to what it takes and answers.")] + pages


def command(text, name):
    """One `ven protocol NAME` answer as Markdown: the signature, what it does, two tables."""
    lines = text.rstrip("\n").split("\n")
    head = lines[0]
    m = re.match(r"^(\S+) (\{.*?\}) -> (\{.*?\}|\S+) \[([^\]]*)\] (.*)$", head)
    out = f"## {name}\n\n"
    if not m:
        return out + "```\n" + text.strip() + "\n```\n"
    _, params, result, tags, about = m.groups()
    out += f"`{name} {params} -> {result}` · {tags}\n\n{points(about)}\n"
    table = None
    for line in lines[1:]:
        if not line.strip():
            continue
        if line.rstrip().endswith(":") and not line.startswith(" "):
            table = line.strip().rstrip(":")
            out += f"\n| {table} | Type | Meaning |\n| --- | --- | --- |\n"
            continue
        parts = line.split(None, 2)
        if table and len(parts) >= 2:
            meaning = parts[2] if len(parts) > 2 else ""
            out += f"| `{parts[0]}` | {parts[1]} | {meaning.replace('|', '\\|')} |\n"
        else:
            out += "\n" + line.strip() + "\n"
    return out


def license(root):
    """The licence page: LICENSE as it is, after what it means in plain words."""
    text = (root / "LICENSE").read_text().strip()
    page = """# The Coldwave License

Coldwave is licensed under the Coldwave License, Version 1.0: the Apache License 2.0 with
one more condition, in the shape of the Defold License. Copyright 2026 JOYDLE INTERACTIVE
LTD.

## In plain words

- **Free for any game, commercial included.** Make games with Coldwave and sell them, with
  no fee, no revenue share and no account. A game ships the Coldwave player inside it, and
  its `licences.txt` carries this licence.
- **Free to change and share.** Read, change, fork and share the source, keeping the
  licence and its notices with it and marking what you changed.
- **One thing is not allowed:** selling or otherwise commercialising Coldwave, changed or
  not, as a game engine product. A free fork is allowed.
- **The splash is yours to keep or drop.** "Made with Coldwave" shows as a game starts
  by default; one line, `[window] splash = false`, turns it off, with no condition and no
  fee. The licence does not require it.
- **Everything else is Apache-2.0's:** the patent licence, no warranty, no liability, no
  trademark rights, and contributions coming in under the same licence.

This summary is not the licence: the text below is.

## The text

```text
""" + text + "\n```\n"
    return [("license", page, None, "The Coldwave License: free for any game, commercial included; you may change and share the engine, and may not sell it as a game engine.")]


def changelog(root, budget):
    """CHANGES.md, newest first, cut into pages that each keep to the page budget."""
    text = (root / "CHANGES.md").read_text()
    lines = text.split("\n")
    first = next(i for i, line in enumerate(lines) if line.startswith("- "))
    # What stands before the first entry: the file's own words to its maintainers, which the
    # page's head says for readers, then the newest version's heading and its lead, kept.
    before = lines[1:first]
    newest = next((i for i, line in enumerate(before) if line.startswith("## ")), len(before))
    newest = "\n".join(before[newest:]).strip()
    entries, current = [], []
    for line in lines[first:]:
        if line.startswith("- ") and current:
            entries.append("\n".join(current).rstrip())
            current = []
        if line.strip() or current:
            current.append(line)
    if current:
        entries.append("\n".join(current).rstrip())
    pages, page = [], []
    limit = budget - 400
    for entry in entries:
        if page and tokens("\n".join(page + [entry])) > limit:
            pages.append(page)
            page = []
        page.append(entry)
    if page:
        pages.append(page)
    out = []
    for n, page in enumerate(pages, 1):
        url = "changelog" if n == 1 else f"changelog/{n}"
        title = "Changelog" if n == 1 else f"Changelog, part {n}"
        nav = []
        if n > 1:
            nav.append(f"[newer]({'../changelog' if n == 2 else n - 1}.md)")
        if n < len(pages):
            nav.append(f"[older]({'changelog/' if n == 1 else ''}{n + 1}.md)")
        head = f"# {title}\n\n"
        if n == 1:
            head += ("What is new in Vendetta, and what to change in a game you made with an older "
                     "version, newest first. `ven changes` prints the same list offline. A change "
                     "here usually moves a recorded run's checksum: play your game, see that it is "
                     "still right, then accept the new run with `ven test --write`.\n\n")
        head += f"Part {n} of {len(pages)}: {' · '.join(nav)}.\n\n"
        if n == 1 and newest:
            head += newest + "\n\n"
        body = head + "\n".join(entry for entry in page) + "\n"
        out.append((url, body, None, "What is new, and what to change in a game made with an older version, newest first." if n == 1 else f"Older changes, part {n}."))
    return out


CODE = re.compile(r"\b([EW]\d{4})\b")


def errors(pages, budget):
    """Every error and warning code the site mentions, with the pages that explain it.

    `pages` is [(url, title, markdown, headings)]. The engine has no list of its codes to
    read, so this index is made from the documentation itself: it links, never restates.
    Returns [(url, markdown)], more than one page when the index outgrows the budget."""
    seen = {}
    for url, title, text, headings in pages:
        ids = iter(h[2] for h in headings)
        heading = ""
        for line in md.prose_lines(text):
            if re.match(r"^#{1,6}\s+", line):
                heading = next(ids, "")
            for code in CODE.findall(line):
                places = seen.setdefault(code, [])
                if not any(u == url for u, _, _ in places):
                    places.append((url, title, heading))
    rows = []
    for code in sorted(seen):
        where = ", ".join(f"[{t}](URL{u}.md{'#' + h if h else ''})" for u, t, h in seen[code][:3])
        rows.append(f"| `{code}` | {where} |\n")
    head = ("# Error and warning codes\n\nWhen something is wrong with a game, `ven` tells you with a "
            "code, the file and line, what is wrong and how to fix it: `FILE:LINE: CODE: what and "
            "the fix`. A code starting with `E` stops the game or the command; one starting with "
            "`W` is a warning. Codes are stable and never reused, so you can search for one. "
            "Find yours below and follow the link to the page that explains it.\n\n")
    chunks, chunk = [], []
    for row in rows:
        if chunk and tokens("".join(chunk) + row) > budget - 600:
            chunks.append(chunk)
            chunk = []
        chunk.append(row)
    chunks.append(chunk)
    out = []
    for n, chunk in enumerate(chunks, 1):
        first, last = chunk[0].split("`")[1], chunk[-1].split("`")[1]
        url = "reference/errors" if n == 1 else f"reference/errors/{n}"
        up = "../" if n == 1 else "../../"
        def link(k):
            if n == 1:
                return f"errors/{k}.md"
            return "../errors.md" if k == 1 else f"{k}.md"
        others = " · ".join(f"[{c[0].split('`')[1]} to {c[-1].split('`')[1]}]({link(k)})"
                            for k, c in enumerate(chunks, 1) if k != n)
        body = (head if n == 1 else f"# Error and warning codes, {first} to {last}\n\n") + \
            (f"Codes {first} to {last} here; {others}.\n\n" if len(chunks) > 1 else "") + \
            "| Code | Explained in |\n| --- | --- |\n" + "".join(chunk).replace("](URL", "](" + up)
        out.append((url, body))
    return out
