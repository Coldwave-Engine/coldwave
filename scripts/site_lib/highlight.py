"""Syntax colouring for the site's code blocks, done when the site is built (no script in
the reader's browser, no library): shell, TOML, Luau, C#, Rust, JSON, WGSL and Python.

`colour(code, lang)` returns the code as HTML, each token that matters wrapped in a span
whose class the stylesheet colours: `c` comment, `s` string, `k` keyword, `n` number or
constant, `f` a function or a command, `t` a type, table or component, `p` a key or
property, `o` a command-line option, `v` a variable. Everything else is escaped text.
"""
import html
import re

# What each fence's language is called on the page, and which rules colour it.
NAMES = {
    "sh": ("Shell", "sh"), "bash": ("Shell", "sh"), "shell": ("Shell", "sh"),
    "toml": ("TOML", "toml"),
    "lua": ("Luau", "luau"), "luau": ("Luau", "luau"),
    "cs": ("C#", "cs"), "csharp": ("C#", "cs"),
    "rust": ("Rust", "rust"), "rs": ("Rust", "rust"),
    "json": ("JSON", "json"),
    "wgsl": ("WGSL", "wgsl"),
    "python": ("Python", "py"), "py": ("Python", "py"),
    "js": ("JavaScript", "js"),
    # A screen in TSX (guides/ui2) is JavaScript's words with tags; its theme is CSS.
    "ts": ("TypeScript", "js"), "tsx": ("TSX", "js"), "jsx": ("JSX", "js"),
    "css": ("CSS", "css"),
    "gdscript": ("GDScript", "py"), "gd": ("GDScript", "py"),
    "cpp": ("C++", "cs"), "c++": ("C++", "cs"),
    "text": ("Output", "text"), "txt": ("Output", "text"), "console": ("Output", "text"),
}

WORDS = {
    "luau": "and break continue do else elseif end export for function if in local not or "
            "repeat return then type typeof until while",
    "cs": "abstract as base break case catch class const continue default delegate do else enum "
          "event explicit extern finally fixed for foreach goto if implicit in interface internal "
          "is lock namespace new operator out override params private protected public readonly "
          "ref return sealed sizeof stackalloc static struct switch this throw try typeof unchecked "
          "unsafe using var virtual void volatile while record init get set when where yield",
    "rust": "as async await break const continue crate dyn else enum extern fn for if impl in let "
            "loop match mod move mut pub ref return self Self static struct super trait type unsafe "
            "use where while",
    "wgsl": "fn let var const return if else for loop break continue struct switch case default "
            "discard while",
    "py": "func var extends onready and as assert break class continue def del elif else except finally for from global "
          "if import in is lambda nonlocal not or pass raise return try while with yield",
    "js": "break case catch class const continue default do else export for function if import in "
          "let new of return switch this throw try typeof var while",
}
CONSTANTS = {
    "luau": "true false nil self", "cs": "true false null", "rust": "true false None Some Ok Err",
    "wgsl": "true false", "py": "True False None self", "js": "true false null undefined",
    "toml": "true false", "json": "true false null",
}
TYPES = {
    "cs": "bool byte char decimal double float int long object sbyte short string uint ulong ushort",
    "rust": "bool char f32 f64 i8 i16 i32 i64 i128 isize str u8 u16 u32 u64 u128 usize String Vec",
    "wgsl": "f32 i32 u32 bool vec2 vec3 vec4 vec2f vec3f vec4f mat4x4 mat3x3 array",
}
COMMENTS = {
    "luau": r"--\[\[.*?\]\]|--\[=\[.*?\]=\]|--[^\n]*",
    "cs": r"/\*.*?\*/|//[^\n]*", "rust": r"/\*.*?\*/|//[^\n]*", "wgsl": r"/\*.*?\*/|//[^\n]*",
    "js": r"/\*.*?\*/|//[^\n]*", "css": r"/\*.*?\*/", "py": r"#[^\n]*", "toml": r"#[^\n]*", "sh": r"(?:(?<=\s)|^)#[^\n]*",
}
STRINGS = {
    "luau": r"\[\[.*?\]\]|\[=\[.*?\]=\]|\"(?:\\.|[^\"\\\n])*\"|'(?:\\.|[^'\\\n])*'|`(?:\\.|[^`\\])*`",
    "cs": r"@\"(?:\"\"|[^\"])*\"|\$?\"(?:\\.|[^\"\\\n])*\"|'(?:\\.|[^'\\\n])'",
    "rust": r"r#*\"[^\"]*\"#*|b?\"(?:\\.|[^\"\\])*\"|b?'(?:\\.|[^'\\\n])'",
    "wgsl": r"\"(?:\\.|[^\"\\\n])*\"",
    "py": r"\"\"\".*?\"\"\"|'''.*?'''|\"(?:\\.|[^\"\\\n])*\"|'(?:\\.|[^'\\\n])*'",
    "js": r"\"(?:\\.|[^\"\\\n])*\"|'(?:\\.|[^'\\\n])*'|`(?:\\.|[^`\\])*`",
    "toml": r"\"\"\".*?\"\"\"|'''.*?'''|\"(?:\\.|[^\"\\\n])*\"|'[^'\n]*'",
    "json": r"\"(?:\\.|[^\"\\\n])*\"",
    "css": r"\"(?:\\.|[^\"\\\n])*\"|'(?:\\.|[^'\\\n])*'",
    "sh": r"\"(?:\\.|[^\"\\])*\"|'[^']*'",
}
NUMBER = r"\b(?:0x[0-9a-fA-F_]+|\d[\d_]*(?:\.\d[\d_]*)?(?:[eE][+-]?\d+)?)(?:[a-zA-Z]\w*)?\b|\b\.\d+\b"


def words(table, lang):
    return set(table.get(lang, "").split())


def rules(lang):
    """The ordered (class, pattern) pairs of one language."""
    out = []
    if lang == "text":
        # What a command printed: its verdicts, codes, hashes, numbers, quoted names, paths.
        return [("k", r"\b(?:ok|passed|all passed|no problems|FAILED|failed|error|warning|refused)\b"),
                ("k", r"\b[EW]\d{4}\b"),
                ("s", r"\"(?:\\.|[^\"\\\n])*\"|`[^`\n]*`"),
                ("n", r"\b[0-9a-f]{16}\b"),
                ("f", r"(?<![\w/.-])[\w.-]+/[\w./-]+|\b[\w-]+\.(?:toml|luau|cs|png|json|md|wav|ogg|glb|gltf|txt|html|wasm)\b"),
                ("n", NUMBER)]
    if lang in COMMENTS:
        out.append(("c", COMMENTS[lang]))
    if lang == "json":
        out.append(("p", r"\"(?:\\.|[^\"\\\n])*\"(?=\s*:)"))
    if lang == "toml":
        out.append(("t", r"^[ \t]*\[\[?[^\]\n]+\]\]?"))
        out.append(("p", r"(?<![\w.\"-])(?:[A-Za-z0-9_\-]+|\"[^\"\n]*\")(?:\.(?:[A-Za-z0-9_\-]+|\"[^\"\n]*\"))*(?=[ \t]*=(?!=))"))
    if lang in STRINGS:
        out.append(("s", STRINGS[lang]))
    if lang == "sh":
        out.append(("v", r"\$\{?\w+\}?"))
        out.append(("o", r"(?<![\w-])--?[A-Za-z][\w-]*(?:=\S*)?"))
        out.append(("f", r"(?:^|(?<=[|;&(]\s)|(?<=&&\s)|(?<=\|\|\s))[ \t]*[A-Za-z_./][\w./-]*"))
    if lang in ("cs", "rust"):
        out.append(("t", r"\[[A-Z]\w*(?:\([^)\n]*\))?\]") if lang == "cs" else ("t", r"#!?\[[^\]\n]*\]"))
    out.append(("n", NUMBER))
    out.append(("w", r"[A-Za-z_]\w*(?:!)?"))
    return out


def compile_rules(lang):
    joined = "|".join(f"(?P<{kind}{n}>{pattern})" for n, (kind, pattern) in enumerate(rules(lang)))
    return re.compile(joined, re.MULTILINE | re.DOTALL)


_CACHE = {}


def colour(code, lang):
    """The code as HTML with its tokens marked, or only escaped for an unknown language."""
    rule = NAMES.get(lang, (None, None))[1]
    if not rule:
        return html.escape(code)
    if rule not in _CACHE:
        _CACHE[rule] = compile_rules(rule)
    pattern = _CACHE[rule]
    keywords, constants, types = words(WORDS, rule), words(CONSTANTS, rule), words(TYPES, rule)
    out, at = [], 0
    for m in pattern.finditer(code):
        kind = m.lastgroup.rstrip("0123456789")
        text = m.group(0)
        out.append(html.escape(code[at:m.start()]))
        at = m.end()
        if kind == "w":
            kind = word_kind(text, code, m.end(), rule, keywords, constants, types)
            if kind is None and rule in ("luau", "cs", "rust", "js", "py", "wgsl"):
                kind = "v"
        if kind == "f" and rule == "sh":
            lead = len(text) - len(text.lstrip())
            out.append(html.escape(text[:lead]))
            text = text[lead:]
        out.append(f'<span class="{kind}">{html.escape(text)}</span>' if kind else html.escape(text))
    out.append(html.escape(code[at:]))
    return "".join(out)


def word_kind(word, code, end, lang, keywords, constants, types):
    if word in keywords:
        return "k"
    if word in constants:
        return "n"
    if word in types:
        return "t"
    if lang in ("sh", "toml", "json"):
        return None
    after = code[end:end + 40]
    if word.endswith("!") or after.lstrip(" ").startswith("("):
        return "f"
    if lang in ("cs", "rust", "wgsl") and word[:1].isupper() and (
            after[:1] in ".<:" or re.match(r"[ \t]+[A-Za-z_]", after)):
        return "t"
    return None


def label(lang):
    """What the code block's corner calls its language."""
    return NAMES.get(lang, (lang.upper() if lang else "", None))[0]


PATH = re.compile(r"^[\w.~$-]*/[\w./*-]*$|^[\w*-]+\.(?:toml|luau|lua|cs|png|jpg|webp|json|md|wav|ogg|glb|gltf|txt|html|wasm|so|dylib|apk|app|exe|svg|ttf|otf|csproj|sln|slnx|dll)$")
WORD = re.compile(r"[A-Za-z_][\w]*|\d[\d_.]*(?:e[+-]?\d+)?|\"[^\"]*\"|'[^']*'|\S")


def span(kind, text):
    return f'<span class="{kind}">{html.escape(text)}</span>' if kind else html.escape(text)


def generic(code, ident="v"):
    """Identifiers, numbers, strings and punctuation, each in its own colour."""
    out = []
    for m in re.finditer(r"\s+|" + WORD.pattern, code):
        t = m.group(0)
        if t.isspace():
            out.append(html.escape(t))
        elif t[0] in "\"'":
            out.append(span("s", t))
        elif t[0].isdigit():
            out.append(span("n", t))
        elif t[0].isalpha() or t[0] == "_":
            out.append(span("t" if t[0].isupper() and ident == "v" else ident, t))
        else:
            out.append(span("u", t))
    return "".join(out)


def signature(code):
    """`ns.name(a, b?, c = 1)`: the namespace, the name, the punctuation and each
    parameter in its own colour, with a break allowed after each comma."""
    m = re.match(r"^([\w.:]*?)([A-Za-z_]\w*)(\()(.*)(\))(.*)$", code, re.S)
    if not m:
        return generic(code)
    ns, name, open_, params, close, rest = m.groups()
    head = ""
    if ns:
        parts = re.split(r"([.:])", ns)
        head = "".join(span("u", p) if p in ".:" else span("k", p) for p in parts if p)
    body = generic(params).replace(span("u", ","), span("u", ",") + "<wbr>")
    return head + span("f", name) + span("u", open_) + body + span("u", close) + generic(rest)


def inline(code):
    """Inline code, coloured by what it most likely is: a command line, a call signature,
    a TOML fragment, a path, a component or field name, a number or a string."""
    c = code.strip()
    if not c:
        return html.escape(code)
    if re.match(r"^(?:frost|ven|cargo|git|xattr|cd|dotnet|rustup|npx|python3|adb|shasum)\b", c) or re.match(r"^--?[a-z]", c):
        return colour(code, "sh")
    if re.match(r"^[\w.:]+\(.*\)$", c, re.S):
        return signature(code)
    if re.match(r"^\[\[?[\w. \"-]+\]\]?$", c):
        return span("t", code)
    if re.search(r"[\w\]\"]\s*=\s*\S", c) and "==" not in c and not re.search(r";|\breturn\b|\blocal\b", c):
        # A key and its value; an assignment in code (`a[i] = x`) marks nothing as TOML,
        # and is coloured as code below.
        toml = colour(code, "toml")
        if "<span" in toml:
            return toml
    if re.match(r"^(?:local|function|for|if|return|each|spawn|get|set|find|send|events)\b", c) and ("(" in c or " " in c):
        return colour(code, "luau")
    if re.match(r"^(?:public|using|World\.|Input\.|var |int |float |\[State\])", c):
        return colour(code, "cs")
    if re.match(r"^[EW]\d{4}$", c):
        return span("k", code)
    if PATH.match(c):
        return span("s", code)
    if re.match(r"^\"[^\"]*\"$|^'[^']*'$", c):
        return span("s", code)
    if re.match(r"^-?[\d_.,]+(?:\s*\w{1,3})?$", c):
        return span("n", code)
    if re.match(r"^[A-Z][A-Za-z0-9]*$", c):
        return span("t", code)
    if re.match(r"^[A-Z]\w*(?:\.\w+)+$", c):
        first, _, rest = code.partition(".")
        return span("t", first) + span("u", ".") + "".join(span("u", p) if p == "." else span("p", p) for p in re.split(r"(\.)", rest) if p)
    if re.match(r"^[a-z_]\w*(?:\.[a-z_]\w*)+$", c):
        parts = re.split(r"(\.)", code)
        return "".join(span("u", p) if p == "." else span("f" if i == len(parts) - 1 else "k", p) for i, p in enumerate(parts))
    if re.match(r"^[a-z_][\w]*$", c):
        return span("p", code)
    return generic(code, "p")
