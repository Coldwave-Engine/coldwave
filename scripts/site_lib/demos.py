"""Checks on the exported games, including games not yet linked from a page."""
from pathlib import Path
import re


def check(site, out):
    problems = []
    for demo in site.config.get("demo", []):
        name = demo["name"]
        page = Path(out) / demo["path"] / "index.html"
        if not page.is_file():
            problems.append(f"demo {name}: no {demo['path']}/index.html")
            continue
        text = page.read_text()
        # A custom page owns its preview. A second introduction here would
        # give different readers different words for the very same link.
        for key in ("og:title", "og:description", "og:image", "twitter:card"):
            if text.count(f'"{key}"') != 1:
                problems.append(f"demo {name}: expected one {key} in its page")
        for attrs in re.findall(r"<script\b([^>]*)>", text, re.I):
            source = re.search(r'\bsrc="([^"]+)"', attrs)
            if not source or not (page.parent / source[1]).is_file():
                problems.append(f"demo {name}: missing or inline script in its page: <script{attrs}>")
        # A card may first be used in a later change to the front page.
        card = site.fill_played(site.play_figure(name, "/", "docs/site.toml"), "docs/site.toml")
        if f'data-game="/{demo["path"]}/index.html"' not in card or demo["title"] not in site.play_text(name):
            problems.append(f"demo {name}: its figure or Markdown twin does not name the exported game")
    return problems
