"""The subset of YAML Unity writes for scenes, prefabs, .meta files and project settings.

Scalars stay strings (a guid of digits and an `e` must never become a number); callers
convert with `coldwave_scene.num`. Documents are `--- !u!CLASS &FILEID [stripped]`.
"""
import re

_HEADER = re.compile(r"^--- !u!(\d+) &(-?\d+)(.*)$")


class Doc:
    __slots__ = ("cls", "id", "stripped", "type", "body")

    def __init__(self, cls, fid, stripped, typ, body):
        self.cls = cls
        self.id = fid
        self.stripped = stripped
        self.type = typ
        self.body = body

    def get(self, key, default=None):
        return self.body.get(key, default) if isinstance(self.body, dict) else default


def _indent(line):
    return len(line) - len(line.lstrip(" "))


def _unquote(s):
    s = s.strip()
    if len(s) >= 2 and s[0] == s[-1] == "'":
        return s[1:-1].replace("''", "'")
    if len(s) >= 2 and s[0] == s[-1] == '"':
        return bytes(s[1:-1], "utf-8").decode("unicode_escape", errors="replace") if "\\" in s else s[1:-1]
    return s


def parse_flow(text):
    """`{a: 1, b: {c: d}}` or `[x, y]` or a scalar."""
    value, rest = _flow(text.strip(), 0)
    return value


def _flow(s, i):
    while i < len(s) and s[i] == " ":
        i += 1
    if i < len(s) and s[i] == "{":
        out = {}
        i += 1
        while True:
            while i < len(s) and s[i] in " ,":
                i += 1
            if i >= len(s) or s[i] == "}":
                return out, i + 1
            j = s.find(":", i)
            if j < 0:
                return out, len(s)
            key = s[i:j].strip()
            val, i = _flow(s, j + 1)
            out[key] = val
    if i < len(s) and s[i] == "[":
        out = []
        i += 1
        while True:
            while i < len(s) and s[i] in " ,":
                i += 1
            if i >= len(s) or s[i] == "]":
                return out, i + 1
            val, i = _flow(s, i)
            out.append(val)
    if i < len(s) and s[i] in "'\"":
        q = s[i]
        j = i + 1
        while j < len(s):
            if s[j] == q and not (q == "'" and j + 1 < len(s) and s[j + 1] == "'"):
                break
            j += 2 if (q == "'" and j + 1 < len(s) and s[j + 1] == "'") else 1
        return _unquote(s[i:j + 1]), j + 1
    j = i
    depth = 0
    while j < len(s):
        if s[j] in ",}]" and depth == 0:
            break
        j += 1
    return s[i:j].strip(), j


def _scalar(text):
    t = text.strip()
    if t.startswith("{") or t.startswith("["):
        return parse_flow(t)
    return _unquote(t)


def _split_key(line):
    """`key: value` -> (key, value) or None. Keys may hold spaces (`orthographic size`)."""
    s = line.strip()
    if s.startswith(("'", '"')):
        m = re.match(r"^(['\"])(.*?)\1:\s?(.*)$", s)
        return (m.group(2), m.group(3)) if m else None
    i = s.find(": ")
    if s.endswith(":") and (i < 0 or i == len(s) - 1):
        return s[:-1], ""
    if i < 0:
        return None
    return s[:i], s[i + 2:]


def _block(lines, i, indent):
    """Parse the block starting at lines[i] whose lines are at `indent`."""
    if i < len(lines) and lines[i].lstrip(" ").startswith("- ") or (i < len(lines) and lines[i].strip() == "-"):
        return _seq(lines, i, indent)
    return _map(lines, i, indent)


def _seq(lines, i, indent):
    out = []
    while i < len(lines):
        line = lines[i]
        if not line.strip():
            i += 1
            continue
        ind = _indent(line)
        s = line.strip()
        if ind != indent or not (s.startswith("- ") or s == "-"):
            break
        item = s[2:] if s.startswith("- ") else ""
        kv = _split_key(item) if item and not item.startswith(("{", "[", "'", '"')) else None
        if kv is not None:
            # A mapping whose first key is on the dash line; the rest are at indent + 2.
            sub = [" " * (indent + 2) + item] + []
            j = i + 1
            while j < len(lines) and (not lines[j].strip() or _indent(lines[j]) > indent):
                sub.append(lines[j])
                j += 1
            value, _ = _map(sub, 0, indent + 2)
            out.append(value)
            i = j
        elif item:
            out.append(_scalar(item))
            i += 1
        else:
            j = i + 1
            if j < len(lines) and _indent(lines[j]) > indent:
                value, i = _block(lines, j, _indent(lines[j]))
                out.append(value)
            else:
                out.append("")
                i = j
    return out, i


def _map(lines, i, indent):
    out = {}
    last = None
    while i < len(lines):
        line = lines[i]
        if not line.strip():
            i += 1
            continue
        ind = _indent(line)
        if ind < indent:
            break
        if ind > indent:
            # A plain scalar continued on the next line.
            if last is not None and isinstance(out.get(last), str):
                out[last] = (out[last] + " " + line.strip()).strip()
            i += 1
            continue
        if line.strip().startswith("- "):
            break
        kv = _split_key(line)
        if kv is None:
            i += 1
            continue
        key, rest = kv
        last = key
        if rest.strip():
            value = _scalar(rest)
            i += 1
            # Multi-line flow mappings: keep reading until braces balance.
            if isinstance(value, dict) and rest.count("{") > rest.count("}"):
                text = rest
                while i < len(lines) and text.count("{") > text.count("}"):
                    text += " " + lines[i].strip()
                    i += 1
                value = parse_flow(text)
            out[key] = value
            continue
        i += 1
        while i < len(lines) and not lines[i].strip():
            i += 1
        if i < len(lines):
            nind = _indent(lines[i])
            ns = lines[i].strip()
            if nind == indent and (ns.startswith("- ") or ns == "-"):
                out[key], i = _seq(lines, i, indent)
                continue
            if nind > indent:
                out[key], i = _block(lines, i, nind)
                continue
        out[key] = ""
    return out, i


def parse(text):
    """A Unity YAML file as a list of Doc (or one Doc with cls None for a plain file like .meta)."""
    lines = text.replace("\r\n", "\n").replace("\t", "    ").split("\n")
    docs = []
    current = None
    body = []

    def finish():
        if current is None:
            return
        cls, fid, stripped = current
        typ, value = None, {}
        content = [l for l in body if l.strip() and not l.startswith("%")]
        if content:
            m = _split_key(content[0])
            if m and not m[1].strip() and _indent(content[0]) == 0:
                typ = m[0]
                rest = content[1:]
                if rest:
                    value, _ = _block(rest, 0, _indent(rest[0]))
            else:
                value, _ = _block(content, 0, _indent(content[0]))
        docs.append(Doc(cls, fid, stripped, typ, value))

    plain = True
    for line in lines:
        m = _HEADER.match(line)
        if m:
            plain = False
            finish()
            current = (int(m.group(1)), m.group(2), "stripped" in m.group(3))
            body = []
        elif line.startswith("%"):
            continue
        else:
            if current is None:
                current = (None, "0", False)
            body.append(line)
    finish()
    if plain and len(docs) == 1:
        return docs
    return [d for d in docs if d.cls is not None or d.type]


def parse_file(path):
    with open(path, "r", encoding="utf-8", errors="replace") as f:
        return parse(f.read())


def ref(value):
    """(fileID, guid) of a reference `{fileID: n, guid: g, type: t}`, or (None, None)."""
    if isinstance(value, dict):
        fid = value.get("fileID")
        if fid in (None, "0", ""):
            return None, None
        return str(fid), value.get("guid")
    return None, None
