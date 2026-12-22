"""The one-line install as the site serves it (`curl -fsSL https://coldwave.sh/install | sh`).

tools/install/install.sh reads three things from the site: `install` (itself),
`releases/latest.txt` (one line, the release) and `releases/RELEASE/ARCHIVE` with its
`.sha256`. The archives are larger than a static file of the site may be, so the third is
one `_redirects` line to the engine repository's release of that version, whose assets
scripts/release named the same. All three come from one fact: docs/site/facts.json's
`engine` (the release the site is built with, which the build already holds to its ven).
An earlier release stays fetchable by its name (`COLDWAVE_VERSION=0.5.1-r577`): each one
docs/site.toml lists under `[releases] earlier` gets its own `_redirects` line.

They are written only in a build with the source public (`--public-source`): before it, the
release they point at cannot be fetched. `check` fails a build whose pages show the line
while any of the three is missing or names another release.
"""
import re
import shutil
from pathlib import Path

LINE = "coldwave.sh/install"
TAG = re.compile(r"<[^>]*>")  # a page's code is coloured word by word


def release(site):
    """`0.5.0-r571` and the tag `v0.5.0`, from the release fact; None when there is none."""
    engine = site.facts.get("engine", {})
    if not engine.get("version") or not engine.get("revision"):
        return None, None
    return f"{engine['version']}-{engine['revision']}", f"v{engine['version']}"


def write(site, out):
    """Puts `install`, `releases/latest.txt` and the archives' redirect into the built site."""
    name, tag = release(site)
    if not site.public_source or name is None:
        return
    out = Path(out)
    shutil.copyfile(site.root / "tools/install/install.sh", out / "install")
    (out / "releases").mkdir(exist_ok=True)
    (out / "releases/latest.txt").write_text(name + "\n")
    repository = site.config["links"]["github"]["url"]
    with open(out / "_redirects", "a") as rules:
        rules.write(f"/releases/{name}/* {repository}/releases/download/{tag}/:splat 302\n")
        for earlier in site.config.get("releases", {}).get("earlier", []):
            if earlier != name:
                rules.write(f"/releases/{earlier}/* {repository}/releases/download/v{earlier.split('-')[0]}/:splat 302\n")
    with open(out / "_headers", "a") as rules:
        rules.write("/install\n  Content-Type: text/plain; charset=utf-8\n")


def check(site, out):
    """The problems of a built site whose pages show the one-line install it does not serve."""
    out = Path(out)
    shown = [p for p in sorted(out.rglob("*")) if p.suffix in (".html", ".md", ".txt") and p.is_file()
             and LINE in TAG.sub("", p.read_text(errors="replace"))]
    if not shown:
        return []
    where = ", ".join(str(p.relative_to(out)) for p in shown[:3])
    name, tag = release(site)
    if name is None:
        return [f"{where}: shows the one-line install, and docs/site/facts.json names no release (`engine`)"]
    problems = []
    script = out / "install"
    if not script.is_file():
        problems.append(f"{where}: shows the one-line install, and the site has no `install`"
                        + ("" if site.public_source else " (put the line between <!--source--> marks)"))
    elif script.read_bytes() != (site.root / "tools/install/install.sh").read_bytes():
        problems.append("install: is not tools/install/install.sh")
    latest = out / "releases/latest.txt"
    said = latest.read_text().strip() if latest.is_file() else None
    if said != name:
        problems.append(f"{where}: shows the one-line install, and releases/latest.txt says {said!r}, not {name!r}")
    rules = (out / "_redirects").read_text() if (out / "_redirects").is_file() else ""
    want = re.compile(rf"^/releases/{re.escape(name)}/\* \S+/releases/download/{re.escape(tag)}/:splat 30[1278]$", re.M)
    if not want.search(rules):
        problems.append(f"{where}: shows the one-line install, and _redirects sends no /releases/{name}/* "
                        f"to the release {tag}'s downloads")
    return problems
