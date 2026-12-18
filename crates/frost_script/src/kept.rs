//! Finds what a script keeps outside `state`: a `local` declared outside every function
//! that a function writes. A snapshot of the game does not hold such a variable, so a
//! check warns of it, unless the script's `on_restore` empties it (assigns it, or
//! `table.clear`s it): then it is a cache the script rebuilds when the game is put back.
//! The source is read as words, not compiled: it need not load.

/// A `local` declared outside a script's functions that one of them writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptWrite {
    /// The variable.
    pub name: String,
    /// The 1-based line of the first write in a function.
    pub line: usize,
    /// The line it is declared on.
    pub declared: usize,
    /// Whether what is written is a field of the table it holds, not the variable.
    pub field: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Name,
    Symbol,
    /// A number or a string.
    Value,
}

struct Word<'a> {
    kind: Kind,
    text: &'a str,
    line: usize,
}

const KEYWORDS: [&str; 21] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local", "nil",
    "not", "or", "repeat", "return", "then", "true", "until", "while",
];
const SYMBOLS: [&str; 17] =
    ["...", "..=", "//=", "==", "~=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "^=", "..", "->", "::", "//"];
const ASSIGNS: [&str; 9] = ["=", "+=", "-=", "*=", "/=", "//=", "%=", "^=", "..="];

/// How many `=` a long bracket opens with at the start of `text`, when it opens one.
fn long_bracket(text: &str) -> Option<usize> {
    let rest = text.strip_prefix('[')?;
    let level = rest.bytes().take_while(|byte| *byte == b'=').count();
    rest[level..].starts_with('[').then_some(level)
}

/// The source as words, without its comments.
fn words(source: &str) -> Vec<Word<'_>> {
    let (bytes, mut words, mut at, mut line) = (source.as_bytes(), Vec::new(), 0, 1);
    // Skips a long bracket that opens at `from` with `level` equals signs.
    let closed = |from: usize, level: usize| {
        let close = format!("]{}]", "=".repeat(level));
        source[from..].find(&close).map_or(source.len(), |found| from + found + close.len())
    };
    while at < bytes.len() {
        let (start, byte) = (at, bytes[at]);
        let kind = if byte == b'\n' || byte.is_ascii_whitespace() {
            at += 1;
            None
        } else if source[at..].starts_with("--") {
            at = match long_bracket(&source[at + 2..]) {
                Some(level) => closed(at + 2, level),
                None => source[at..].find('\n').map_or(source.len(), |end| at + end),
            };
            None
        } else if let Some(level) = long_bracket(&source[at..]) {
            at = closed(at, level);
            Some(Kind::Value)
        } else if matches!(byte, b'"' | b'\'' | b'`') {
            at += 1;
            // Only a text between backticks goes on over the end of a line.
            while at < bytes.len() && bytes[at] != byte && (byte == b'`' || bytes[at] != b'\n') {
                at += if bytes[at] == b'\\' { 2 } else { 1 };
            }
            at = (at + 1).min(bytes.len());
            Some(Kind::Value)
        } else if byte.is_ascii_alphabetic() || byte == b'_' || !byte.is_ascii() {
            while at < bytes.len()
                && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_' || !bytes[at].is_ascii())
            {
                at += 1;
            }
            Some(Kind::Name)
        } else if byte.is_ascii_digit() || byte == b'.' && bytes.get(at + 1).is_some_and(u8::is_ascii_digit) {
            while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || matches!(bytes[at], b'.' | b'_'))
            {
                // An exponent's sign is part of the number.
                let exponent = matches!(bytes[at], b'e' | b'E') && !source[start..].starts_with("0x");
                at += if exponent && matches!(bytes.get(at + 1), Some(b'+' | b'-')) { 2 } else { 1 };
            }
            Some(Kind::Value)
        } else {
            at += SYMBOLS
                .iter()
                .find(|symbol| source[at..].starts_with(**symbol))
                .map_or(1, |symbol| symbol.len());
            Some(Kind::Symbol)
        };
        let end = at.min(bytes.len());
        at = end;
        if let Some(kind) = kind {
            words.push(Word { kind, text: &source[start..end], line });
        }
        line += source[start..end].bytes().filter(|byte| *byte == b'\n').count();
    }
    words
}

/// One block of the script that is open.
struct Block {
    /// Whether it is a function's body.
    function: bool,
    /// Whether it is the body of the script's `on_restore`.
    restores: bool,
    /// How many brackets were open where it began: a statement of it is at this depth.
    base: usize,
    /// The locals declared in it so far, each with its line.
    locals: Vec<(String, usize)>,
}

struct Reader<'a> {
    words: Vec<Word<'a>>,
    blocks: Vec<Block>,
    /// Open brackets: `(`, `{` and `[`.
    depth: usize,
    /// `if` expressions that are not over, each with the number of blocks open where
    /// it began and whether its `then` has come.
    choices: Vec<(usize, bool)>,
    /// Whether the last `then` or `else` was an `if` expression's.
    chosen: bool,
    /// The variables of a `for` whose `do` has not come.
    counted: Vec<(String, usize)>,
    found: Vec<KeptWrite>,
    /// The names `on_restore` empties: caches, not kept values.
    emptied: Vec<String>,
}

impl<'a> Reader<'a> {
    fn is(&self, at: usize, kind: Kind, text: &str) -> bool {
        self.words.get(at).is_some_and(|word| word.kind == kind && word.text == text)
    }

    fn name(&self, at: usize) -> Option<&'a str> {
        let word = self.words.get(at)?;
        (word.kind == Kind::Name && !KEYWORDS.contains(&word.text)).then_some(word.text)
    }

    fn open(&mut self, function: bool, locals: Vec<(String, usize)>) {
        self.blocks.push(Block { function, restores: false, base: self.depth, locals });
    }

    /// Whether the innermost function open is `on_restore`.
    fn restoring(&self) -> bool {
        self.blocks.iter().rev().find(|block| block.function).is_some_and(|block| block.restores)
    }

    fn declare(&mut self, name: &str, line: usize) {
        let block = self.blocks.last_mut().expect("the top block never closes");
        block.locals.push((name.to_owned(), line));
    }
}

/// Every `local` of `source` declared outside its functions that a function writes, or
/// writes a field of: one for each variable, at its first such write, in line order.
pub fn kept_writes(source: &str) -> Vec<KeptWrite> {
    let words = words(source);
    // The locals of the script's own top level are those of a block that never closes.
    let top = Block { function: false, restores: false, base: 0, locals: Vec::new() };
    let mut reader = Reader {
        words,
        blocks: vec![top],
        depth: 0,
        choices: Vec::new(),
        chosen: false,
        counted: Vec::new(),
        found: Vec::new(),
        emptied: Vec::new(),
    };
    let mut at = 0;
    while at < reader.words.len() {
        at = reader.read(at);
    }
    let emptied = std::mem::take(&mut reader.emptied);
    reader.found.retain(|write| !emptied.contains(&write.name));
    reader.found.sort_by_key(|write| write.line);
    reader.found
}

impl Reader<'_> {
    /// Whether an `if` at `at` begins an expression, which no `end` closes.
    fn chooses(&self, at: usize) -> bool {
        let Some(before) = at.checked_sub(1).map(|before| &self.words[before]) else { return false };
        match (before.kind, before.text) {
            (Kind::Name, "then" | "else") => self.chosen,
            (Kind::Name, "return" | "and" | "or" | "not" | "elseif" | "until" | "while" | "in") => true,
            (Kind::Symbol, ")" | "]" | "}" | ";") => false,
            (Kind::Symbol, _) => true,
            _ => false,
        }
    }

    /// Reads the word at `at` and returns where to read on.
    fn read(&mut self, at: usize) -> usize {
        let (kind, text) = (self.words[at].kind, self.words[at].text);
        let open = self.blocks.len();
        let choosing = self.choices.last().is_some_and(|(blocks, _)| *blocks == open);
        match (kind, text) {
            (Kind::Symbol, "(" | "{" | "[") => self.depth += 1,
            (Kind::Symbol, ")" | "}" | "]") => self.depth = self.depth.saturating_sub(1),
            (Kind::Symbol, _) if ASSIGNS.contains(&text) => self.assigned(at),
            (Kind::Name, "function") => return self.function(at),
            // `table.clear(cache)` in `on_restore` empties a cache.
            (Kind::Name, "table")
                if self.restoring()
                    && self.is(at + 1, Kind::Symbol, ".")
                    && self.is(at + 2, Kind::Name, "clear")
                    && self.is(at + 3, Kind::Symbol, "(") =>
            {
                if let Some(name) = self.name(at + 4) {
                    self.emptied.push(name.to_owned());
                }
            }
            (Kind::Name, "local") => return self.local(at),
            (Kind::Name, "for") => {
                let mut next = at + 1;
                while let Some(name) = self.name(next) {
                    self.counted.push((name.to_owned(), self.words[next].line));
                    // A type the variable is given is passed over, to the next comma.
                    next += 1;
                    while next < self.words.len()
                        && !self.is(next, Kind::Symbol, ",")
                        && !self.is(next, Kind::Symbol, "=")
                        && !self.is(next, Kind::Name, "in")
                    {
                        next += 1;
                    }
                    if !self.is(next, Kind::Symbol, ",") {
                        break;
                    }
                    next += 1;
                }
                return next;
            }
            (Kind::Name, "if") if self.chooses(at) => self.choices.push((open, false)),
            (Kind::Name, "if" | "repeat") => self.open(false, Vec::new()),
            (Kind::Name, "do") => {
                let counted = std::mem::take(&mut self.counted);
                self.open(false, counted);
            }
            (Kind::Name, "then") => {
                self.chosen = choosing && self.choices.last().is_some_and(|(_, then)| !then);
                if let Some(choice) = self.choices.last_mut().filter(|_| self.chosen) {
                    choice.1 = true;
                }
            }
            (Kind::Name, "elseif") if choosing => {
                self.choices.last_mut().expect("it is choosing").1 = false;
            }
            (Kind::Name, "else") if choosing => {
                self.choices.pop();
                self.chosen = true;
            }
            // The next branch of an `if` has locals of its own.
            (Kind::Name, "else" | "elseif") => {
                self.chosen = false;
                if let Some(block) = self.blocks.last_mut().filter(|_| open > 1) {
                    block.locals.clear();
                }
            }
            (Kind::Name, "end" | "until") if open > 1 => {
                let closed = self.blocks.pop().expect("more than one is open");
                self.depth = closed.base;
                self.choices.retain(|(blocks, _)| *blocks < open);
            }
            _ => {}
        }
        at + 1
    }

    /// A `function` at `at`: its name, its parameters, and its body opened.
    fn function(&mut self, at: usize) -> usize {
        let mut next = at + 1;
        while next < self.words.len() && !self.is(next, Kind::Symbol, "(") {
            next += 1;
        }
        // `function on_restore()`: the body that empties the script's caches.
        let restores = next == at + 2 && self.is(at + 1, Kind::Name, "on_restore");
        // The parameters: the names right after the bracket and after each comma of it.
        let (mut parameters, mut depth, mut first) = (Vec::new(), 0usize, true);
        while next < self.words.len() {
            let text = self.words[next].text;
            let symbol = self.words[next].kind == Kind::Symbol;
            match text {
                "(" | "{" | "[" | "<" if symbol => depth += 1,
                ")" | "}" | "]" | ">" if symbol => depth = depth.saturating_sub(1),
                "," if symbol && depth == 1 => first = true,
                _ => {
                    if let Some(name) = self.name(next).filter(|_| first && depth == 1) {
                        parameters.push((name.to_owned(), self.words[next].line));
                    }
                    first = false;
                }
            }
            if matches!(text, "(" | ",") && symbol && depth == 1 {
                first = true;
            }
            next += 1;
            if depth == 0 {
                break;
            }
        }
        self.open(true, parameters);
        self.blocks.last_mut().expect("just opened").restores = restores;
        next
    }

    /// A `local` at `at`: the names it declares.
    fn local(&mut self, at: usize) -> usize {
        if self.is(at + 1, Kind::Name, "function") {
            if let Some(name) = self.name(at + 2) {
                self.declare(name, self.words[at + 2].line);
            }
            return at + 1;
        }
        let mut next = at + 1;
        while let Some(name) = self.name(next) {
            self.declare(name, self.words[next].line);
            next += 1;
            if self.is(next, Kind::Symbol, ":") {
                next = self.typed(next + 1);
            }
            if !self.is(next, Kind::Symbol, ",") {
                break;
            }
            next += 1;
        }
        // The `=` of a declaration is not an assignment.
        if self.is(next, Kind::Symbol, "=") {
            next += 1;
        }
        next
    }

    /// Passes over a type that begins at `at`: to the `=` or the comma after it, or to
    /// where the next statement begins.
    fn typed(&self, mut at: usize) -> usize {
        let (mut depth, mut whole) = (0usize, false);
        while let Some(word) = self.words.get(at) {
            let symbol = word.kind == Kind::Symbol;
            match word.text {
                "(" | "{" | "[" | "<" if symbol => depth += 1,
                ")" | "}" | "]" | ">" if symbol && depth > 0 => depth -= 1,
                "=" | "," if symbol && depth == 0 => break,
                _ if depth > 0 => {}
                // Between two parts of a type there is a sign; two parts in a row are
                // a type and the statement after it.
                "." | "|" | "&" | "->" | "?" if symbol => whole = word.text == "?",
                _ if symbol || whole || KEYWORDS.contains(&word.text) && word.text != "nil" => break,
                _ => whole = true,
            }
            if depth == 0 && matches!(word.text, ")" | "}" | "]" | ">") && symbol {
                whole = true;
            }
            at += 1;
        }
        at
    }

    /// An assignment whose sign is at `at`: what it writes, read backwards from the sign.
    fn assigned(&mut self, at: usize) {
        let block = self.blocks.last().expect("the top block never closes");
        if self.depth != block.base || !self.blocks.iter().any(|block| block.function) {
            return;
        }
        let (mut end, mut written) = (at, Vec::new());
        loop {
            // One thing written: a name, and after it the fields and the indexes.
            let (mut start, mut field) = (end, false);
            loop {
                let Some(before) = start.checked_sub(1) else { return };
                if self.is(before, Kind::Symbol, "]") {
                    let mut depth = 0usize;
                    start = before;
                    loop {
                        match self.words[start].text {
                            "]" | ")" | "}" if self.words[start].kind == Kind::Symbol => depth += 1,
                            "[" | "(" | "{" if self.words[start].kind == Kind::Symbol => depth -= 1,
                            _ => {}
                        }
                        if depth == 0 {
                            break;
                        }
                        let Some(back) = start.checked_sub(1) else { return };
                        start = back;
                    }
                    field = true;
                } else if self.name(before).is_some() && before > 0 && self.is(before - 1, Kind::Symbol, ".")
                {
                    start = before - 1;
                    field = true;
                } else if self.name(before).is_some() {
                    start = before;
                    written.push((before, field));
                    break;
                } else {
                    // What a call gave, or anything else that is no variable.
                    return;
                }
            }
            match start.checked_sub(1) {
                Some(before) if self.is(before, Kind::Symbol, ",") => end = before,
                // A declaration, a loop's counter, a type's name or a method's.
                Some(before)
                    if self.is(before, Kind::Name, "local")
                        || self.is(before, Kind::Name, "for")
                        || self.is(before, Kind::Name, "type")
                        || self.is(before, Kind::Symbol, ":")
                        || self.is(before, Kind::Symbol, ".") =>
                {
                    return
                }
                _ => break,
            }
        }
        let restoring = self.restoring();
        for (word, field) in written.into_iter().rev() {
            let (name, line) = (self.words[word].text, self.words[word].line);
            // In `on_restore`: assigning the variable empties it, and nothing there is kept.
            if restoring {
                if !field {
                    self.emptied.push(name.to_owned());
                }
                continue;
            }
            // The nearest declaration of the name decides: one in a function hides it.
            let holds =
                |block: &Block| block.locals.iter().rev().find(|(known, _)| known == name).map(|at| at.1);
            let nearest =
                self.blocks.iter().enumerate().rev().find_map(|(at, block)| Some((at, holds(block)?)));
            let declared =
                nearest.map(|(at, line)| (line, self.blocks[..=at].iter().any(|block| block.function)));
            let Some((declared, false)) = declared else { continue };
            if !self.found.iter().any(|write| write.name == name) {
                self.found.push(KeptWrite { name: name.to_owned(), line, declared, field });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(source: &str) -> Vec<(String, usize, usize, bool)> {
        kept_writes(source)
            .into_iter()
            .map(|write| (write.name, write.line, write.declared, write.field))
            .collect()
    }

    fn one(name: &str, line: usize, declared: usize, field: bool) -> (String, usize, usize, bool) {
        (name.to_owned(), line, declared, field)
    }

    #[test]
    fn a_local_outside_the_functions_that_a_function_writes_is_found_at_its_first_write() {
        let source = "local turns = 0\nlocal speed = 3\nfunction step(dt)\n    turns += 1\n    turns = turns + speed\nend\n";
        assert_eq!(found(source), [one("turns", 4, 1, false)]);
        // Each of several written at once, and one behind a comment or in a text is not.
        let source = "local a, b, c = 1, 2, 3\n-- a = 2\nlocal text = \"b = 2\"\nlocal function swap()\n    a, b = b, a\n    print([[ c = 1 ]])\nend\n";
        assert_eq!(found(source), [one("a", 5, 1, false), one("b", 5, 1, false)]);
        // One in a block of the top level is kept the same way.
        let source = "do\n    local seen = 0\n    function count()\n        seen = seen + 1\n    end\nend\n";
        assert_eq!(found(source), [one("seen", 4, 2, false)]);
    }

    #[test]
    fn a_local_that_is_only_read_or_written_only_as_the_script_loads_is_not() {
        let source = "local speed = 3\nlocal total = 0\ntotal = total + speed\nif speed > 2 then\n    total += 1\nend\nfor i = 1, 3 do\n    total = total + i\nend\nfunction step(dt)\n    local x = speed * dt + total\n    set(find(\"a\"), \"T\", \"x\", x)\nend\n";
        assert_eq!(found(source), []);
    }

    #[test]
    fn a_field_written_in_a_function_is_found_and_a_table_filled_at_load_is_not() {
        let source = "local seen = {}\nlocal lib = {}\nlib.speed = 2\nfunction lib.count(key)\n    seen[key] = (seen[key] or 0) + 1\n    seen.last.at = key\nend\nreturn lib\n";
        assert_eq!(found(source), [one("seen", 5, 1, true)]);
    }

    #[test]
    fn a_name_a_function_declares_for_itself_hides_the_one_outside() {
        let source = "local x, y, i, k = 0, 0, 0, 0\nfunction a(x)\n    x = 1\n    local y = 2\n    y = 3\n    for i = 1, 2 do\n        i = i\n    end\n    for k, v in pairs({}) do\n        k = v\n    end\nend\nfunction b()\n    if true then\n        local x = 1\n        x = 2\n    else\n        x = 3\n    end\n    y = 4\nend\n";
        assert_eq!(found(source), [one("x", 18, 1, false), one("y", 20, 1, false)]);
    }

    #[test]
    fn a_cache_that_on_restore_empties_is_not_kept() {
        let source = "local sim = nil\nlocal seen = {}\nlocal turns = 0\nfunction on_restore()\n    sim = nil\n    table.clear(seen)\nend\nfunction step(dt)\n    sim = sim or {}\n    seen[1] = true\n    turns += 1\nend\n";
        assert_eq!(found(source), [one("turns", 11, 3, false)]);
        // Emptied in another function is not enough: only on_restore runs after a put back.
        let source = "local sim = nil\nfunction on_scene(name)\n    sim = nil\nend\nfunction step(dt)\n    sim = {}\nend\n";
        assert_eq!(found(source), [one("sim", 3, 1, false)]);
        // A field written there is no emptying.
        let source = "local cache = {}\nfunction on_restore()\n    cache.x = nil\nend\nfunction step(dt)\n    cache.x = 1\nend\n";
        assert_eq!(found(source), [one("cache", 6, 1, true)]);
    }

    #[test]
    fn what_looks_like_a_write_and_is_none_is_passed() {
        // A table's fields, a named argument's default, a comparison, a declaration
        // with a type, a type's own name, an `if` that is an expression, and a call.
        let source = "local n: number = 0\nlocal hp = 1\nlocal t = {}\ntype hp = number\nfunction step(dt: number): number\n    local made = { n = 1, hp = 2 }\n    local same = n == hp\n    local pick = if n > 0 then n else hp\n    local other: number = if same then 1 elseif pick then 2 else 3\n    if n >= hp then\n        made.n = 3\n    end\n    t:reset()\n    call(function() return n end).hp = 4\n    return pick\nend\nfunction after()\n    hp = 2\nend\n";
        assert_eq!(found(source), [one("hp", 18, 2, false)]);
        // A function given as an argument writes as any other does.
        let source = "local hits = 0\non(\"hit\", function(e)\n    hits += 1\nend)\n";
        assert_eq!(found(source), [one("hits", 3, 1, false)]);
        // Half a script is read without a panic.
        for cut in 0..source.len() {
            kept_writes(&source[..cut]);
        }
        kept_writes("function ( = ] end end until local local for , = [[");
    }
}
