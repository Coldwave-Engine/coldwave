//! Reads a screen's TSX into [`Module`]: a hand-written reader of the subset UI 2 takes,
//! with no dependency (docs/guide/guides/ui2.md says why: a full TypeScript parser cost
//! the engine's whole clean-build budget). Anything it does not know is a syntax error
//! (`E0492`) at its line and column, never skipped.

use super::tree::*;
use super::Fault;

pub(crate) fn module(text: &str) -> Result<Module<'_>, Fault> {
    let mut reader = Reader { text, at: 0, blanked: usize::MAX };
    reader.module()
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    /// Where white space and comments were last skipped to: nothing to skip there.
    blanked: usize,
}

fn syntax(at: At, said: impl Into<String>) -> Fault {
    Fault::new(at, "E0492", said)
}

fn starts_name(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == '$'
}

fn in_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

/// Operators by how tightly they bind, loosest first.
const BINARY: &[&[&str]] = &[
    &["??"],
    &["||"],
    &["&&"],
    &["===", "!==", "==", "!="],
    &["<=", ">=", "<", ">"],
    &["+", "-"],
    &["*", "/", "%"],
];

impl<'a> Reader<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn peek_char(&self) -> Option<char> {
        self.rest().chars().next()
    }

    /// Skips white space and comments.
    fn blank(&mut self) {
        if self.at == self.blanked {
            return;
        }
        self.skip_blanks();
        self.blanked = self.at;
    }

    fn skip_blanks(&mut self) {
        loop {
            // ASCII white space by its bytes; any other byte past 127 as `trim_start` says.
            let bytes = &self.text.as_bytes()[self.at..];
            let ascii =
                bytes.iter().position(|b| !matches!(b, b' ' | b'\n' | b'\t' | b'\r' | b'\x0b' | b'\x0c'));
            self.at += ascii.unwrap_or(bytes.len());
            if bytes.get(ascii.unwrap_or(bytes.len())).is_some_and(|b| *b >= 0x80) {
                let rest = self.rest();
                self.at += rest.len() - rest.trim_start().len();
            }
            let trimmed = self.rest();
            if trimmed.starts_with("//") {
                self.at += trimmed.find('\n').unwrap_or(trimmed.len());
            } else if trimmed.starts_with("/*") {
                self.at += trimmed.find("*/").map_or(trimmed.len(), |end| end + 2);
            } else {
                return;
            }
        }
    }

    /// Whether `word` comes next (after blanks), as punctuation or a whole word.
    fn sees(&mut self, word: &str) -> bool {
        self.blank();
        let rest = self.rest();
        // The first byte alone tells most words apart, without a comparison of them all.
        if rest.as_bytes().first() != word.as_bytes().first() || !rest.starts_with(word) {
            return false;
        }
        let after = rest[word.len()..].chars().next();
        match word.chars().last() {
            Some(last) if in_name(last) => !after.is_some_and(in_name),
            // `=` is not `==` or `=>`, `<` is not `<=`, `&` and `|` not `&&` and `||`.
            _ => match word {
                "=" => !matches!(after, Some('=' | '>')),
                "<" | ">" | "!" => after != Some('='),
                "?" => !matches!(after, Some('?' | '.')),
                "|" => after != Some('|'),
                _ => true,
            },
        }
    }

    fn eat(&mut self, word: &str) -> bool {
        let seen = self.sees(word);
        if seen {
            self.at += word.len();
        }
        seen
    }

    fn expect(&mut self, word: &str) -> Result<(), Fault> {
        if self.eat(word) {
            return Ok(());
        }
        let found = self.rest().chars().take_while(|c| !c.is_whitespace()).take(12).collect::<String>();
        let found = if found.is_empty() { "the end of the file".to_owned() } else { format!("`{found}`") };
        Err(syntax(self.at, format!("expected `{word}` here, and found {found}")))
    }

    fn name(&mut self) -> Result<Word<'a>, Fault> {
        self.blank();
        let rest = self.rest();
        if !rest.chars().next().is_some_and(starts_name) {
            return Err(syntax(self.at, "expected a name here"));
        }
        let len = rest.find(|c: char| !in_name(c)).unwrap_or(rest.len());
        self.at += len;
        Ok(&rest[..len])
    }

    /// A string in quotes: a slice of the file, made only when it has an escape.
    fn string(&mut self) -> Result<Text<'a>, Fault> {
        self.blank();
        let start = self.at;
        let Some(quote) = self.peek_char().filter(|c| *c == '"' || *c == '\'') else {
            return Err(syntax(self.at, "expected a string in quotes here"));
        };
        self.at += 1;
        let from = self.at;
        let mut made: Option<String> = None;
        loop {
            let Some(c) = self.peek_char() else { return Err(syntax(start, "this string has no end")) };
            let here = self.at;
            self.at += c.len_utf8();
            match c {
                '\n' => return Err(syntax(start, "this string has no end on its line")),
                '\\' => {
                    let escaped = self.escape(start)?;
                    made.get_or_insert_with(|| self.text[from..here].to_owned()).push(escaped);
                }
                c if c == quote => {
                    return Ok(match made {
                        Some(made) => Text::Owned(made),
                        None => Text::Borrowed(&self.text[from..here]),
                    })
                }
                c => {
                    if let Some(made) = made.as_mut() {
                        made.push(c);
                    }
                }
            }
        }
    }

    fn escape(&mut self, start: At) -> Result<char, Fault> {
        let Some(c) = self.peek_char() else { return Err(syntax(start, "this string has no end")) };
        self.at += c.len_utf8();
        Ok(match c {
            'n' => '\n',
            't' => '\t',
            '0' => '\0',
            other => other,
        })
    }

    fn module(&mut self) -> Result<Module<'a>, Fault> {
        let mut module = Module::default();
        loop {
            self.blank();
            let at = self.at;
            if self.rest().is_empty() {
                return Ok(module);
            }
            if self.eat(";") {
                continue;
            }
            if self.eat("import") {
                module.imports.push(self.import(at)?);
            } else if self.eat("export") {
                if self.eat("default") {
                    if self.eat("function") {
                        let function = self.function(at)?;
                        module.default = Some(function.name);
                        module.functions.push(function);
                    } else {
                        let name = self.name()?;
                        module.default = Some(name);
                    }
                } else if self.eat("function") {
                    module.functions.push(self.function(at)?);
                } else if self.sees("const") {
                    self.top_const(&mut module)?;
                } else if self.eat("type") || self.eat("interface") {
                    self.type_declaration()?;
                } else {
                    return Err(syntax(self.at, "after `export` this subset takes `default`, `function`, `const`, `type` or `interface`"));
                }
            } else if self.eat("function") {
                module.functions.push(self.function(at)?);
            } else if self.sees("const") {
                self.top_const(&mut module)?;
            } else if self.eat("type") || self.eat("interface") {
                self.type_declaration()?;
            } else if self.sees("let") || self.sees("var") || self.sees("class") {
                let word = self.name()?;
                return Err(Fault::new(at, "E0493", format!("`{word}` at the top of a screen file is not taken: write `const` for a value and `function` for a component")));
            } else {
                return Err(syntax(at, "a screen file has imports, `function` components, `const` values and types at its top level"));
            }
        }
    }

    fn import(&mut self, at: At) -> Result<Import<'a>, Fault> {
        self.blank();
        if self.peek_char().is_some_and(|c| c == '"' || c == '\'') {
            let from = self.string()?;
            return Ok(Import { at, from, names: Vec::new() });
        }
        let _ = self.eat("type");
        let mut names = Vec::new();
        if self.peek_char().is_some_and(starts_name) {
            let name = self.name()?;
            names.push(("default", name));
            let _ = self.eat(",");
        }
        if self.eat("*") {
            return Err(Fault::new(at, "E0493", "`import * as` is not taken: name what you import, `import { useState } from \"preact/hooks\"`"));
        }
        if self.eat("{") {
            while !self.eat("}") {
                let _ = self.eat("type");
                let name = self.name()?;
                let local = if self.eat("as") { self.name()? } else { name };
                names.push((name, local));
                if !self.eat(",") {
                    self.expect("}")?;
                    break;
                }
            }
        }
        self.expect("from")?;
        let from = self.string()?;
        Ok(Import { at, from, names })
    }

    fn top_const(&mut self, module: &mut Module<'a>) -> Result<(), Fault> {
        self.blank();
        let at = self.at;
        self.expect("const")?;
        let name = self.name()?;
        if self.eat(":") {
            self.ty()?;
        }
        self.expect("=")?;
        let value = self.expr()?;
        // `const Row = (props) => <.../>` is a component like a `function`.
        if let Kind::Arrow(params, body) = value.kind {
            let body = match body {
                Body::Block(body) => body,
                Body::Expr(value) => vec![Stmt::Return(value.at, Some(*value))],
            };
            module.functions.push(Function { at, end: self.at, name, params, body });
        } else {
            module.constants.push((at, name, value));
        }
        Ok(())
    }

    fn type_declaration(&mut self) -> Result<(), Fault> {
        self.name()?;
        if self.eat("<") {
            self.skip_to('>')?;
        }
        if self.eat("=") {
            self.ty()?;
        } else {
            let _ = self.eat("extends") && self.ty().is_ok();
            self.blank();
            if self.peek_char() == Some('{') {
                self.ty()?;
            }
        }
        Ok(())
    }

    /// Skips to the matching `close`, counting brackets of its kind.
    fn skip_to(&mut self, close: char) -> Result<(), Fault> {
        let open = match close {
            '>' => '<',
            '}' => '{',
            ')' => '(',
            _ => ']',
        };
        let start = self.at;
        let mut depth = 1;
        while let Some(c) = self.peek_char() {
            self.at += c.len_utf8();
            if c == open {
                depth += 1;
            } else if c == close {
                depth -= 1;
                if depth == 0 {
                    return Ok(());
                }
            }
        }
        Err(syntax(start, format!("no `{close}` closes this")))
    }

    fn function(&mut self, at: At) -> Result<Function<'a>, Fault> {
        let name = self.name()?;
        if self.eat("<") {
            self.skip_to('>')?;
        }
        let params = self.params()?;
        if self.eat(":") {
            self.ty()?;
        }
        let body = self.block()?;
        Ok(Function { at, end: self.at, name, params, body })
    }

    fn params(&mut self) -> Result<Vec<Param<'a>>, Fault> {
        self.expect("(")?;
        let mut params = Vec::new();
        while !self.eat(")") {
            self.blank();
            let at = self.at;
            let pattern = self.pattern()?;
            let _ = self.eat("?");
            let ty = if self.eat(":") { Some(self.ty()?) } else { None };
            if self.eat("=") {
                return Err(Fault::new(
                    self.at,
                    "E0493",
                    "a default for a parameter is not taken: give the prop where the component is used",
                ));
            }
            params.push(Param { at, pattern, ty });
            if !self.eat(",") {
                self.expect(")")?;
                break;
            }
        }
        Ok(params)
    }

    fn pattern(&mut self) -> Result<Pattern<'a>, Fault> {
        if self.eat("[") {
            let mut names = Vec::new();
            while !self.eat("]") {
                // `const [, setPaused] = ...`: a hole keeps the place.
                if self.sees(",") {
                    self.eat(",");
                    names.push("");
                    continue;
                }
                names.push(self.name()?);
                if !self.eat(",") {
                    self.expect("]")?;
                    break;
                }
            }
            return Ok(Pattern::List(names));
        }
        if self.eat("{") {
            let mut names = Vec::new();
            while !self.eat("}") {
                let key = self.name()?;
                let local = if self.eat(":") { self.name()? } else { key };
                names.push((key, local));
                if !self.eat(",") {
                    self.expect("}")?;
                    break;
                }
            }
            return Ok(Pattern::Object(names));
        }
        Ok(Pattern::Name(self.name()?))
    }

    /// A type annotation: what the compiler follows of it, the rest read and set aside.
    pub(crate) fn ty(&mut self) -> Result<Ty, Fault> {
        let _ = self.eat("|");
        let mut ty = self.ty_one()?;
        while self.eat("|") {
            let other = self.ty_one()?;
            if other != ty {
                ty = Ty::Any;
            }
        }
        Ok(ty)
    }

    fn ty_one(&mut self) -> Result<Ty, Fault> {
        self.blank();
        let mut ty = if self.eat("{") {
            let mut fields = Vec::new();
            while !self.eat("}") {
                let key = self.name()?;
                let _ = self.eat("?");
                self.expect(":")?;
                fields.push((key.to_owned(), self.ty()?));
                if !(self.eat(";") || self.eat(",")) {
                    self.expect("}")?;
                    break;
                }
            }
            Ty::Object(fields)
        } else if self.sees("(") {
            // A function's type, or a type in brackets.
            let at = self.at;
            self.at += 1;
            self.skip_to(')')?;
            if self.eat("=>") {
                self.ty()?;
                Ty::Any
            } else {
                self.at = at + 1;
                let ty = self.ty()?;
                self.expect(")")?;
                ty
            }
        } else if self.peek_char().is_some_and(|c| c == '"' || c == '\'') {
            self.string()?;
            Ty::Text
        } else if self.peek_char().is_some_and(|c| c.is_ascii_digit()) {
            self.number()?;
            Ty::Number
        } else {
            let name = self.name()?;
            if self.eat("<") {
                self.skip_to('>')?;
            }
            match name {
                "number" => Ty::Number,
                "string" => Ty::Text,
                "boolean" | "true" | "false" => Ty::Truth,
                _ => Ty::Any,
            }
        };
        while self.sees("[") && self.rest()[1..].trim_start().starts_with(']') {
            self.eat("[");
            self.expect("]")?;
            ty = Ty::List(Box::new(ty));
        }
        Ok(ty)
    }

    fn block(&mut self) -> Result<Vec<Stmt<'a>>, Fault> {
        self.expect("{")?;
        let mut body = Vec::new();
        while !self.eat("}") {
            if self.rest().trim().is_empty() {
                return Err(syntax(self.at, "this block has no `}` closing it"));
            }
            if let Some(stmt) = self.stmt()? {
                body.push(stmt);
            }
        }
        Ok(body)
    }

    fn stmt(&mut self) -> Result<Option<Stmt<'a>>, Fault> {
        self.blank();
        let at = self.at;
        if self.eat(";") {
            return Ok(None);
        }
        if self.eat("const") || self.eat("let") {
            let pattern = self.pattern()?;
            let ty = if self.eat(":") { Some(self.ty()?) } else { None };
            self.expect("=")?;
            let value = self.expr()?;
            let _ = self.eat(";");
            return Ok(Some(Stmt::Let { at, pattern, ty, value }));
        }
        if self.eat("return") {
            self.blank();
            let value = if self.sees(";") || self.sees("}") { None } else { Some(self.expr()?) };
            let _ = self.eat(";");
            return Ok(Some(Stmt::Return(at, value)));
        }
        if self.eat("if") {
            self.expect("(")?;
            let test = self.expr()?;
            self.expect(")")?;
            let then = self.branch()?;
            let other = if self.eat("else") { self.branch()? } else { Vec::new() };
            return Ok(Some(Stmt::If(test, then, other)));
        }
        for word in ["for", "while", "do", "switch", "var", "function", "class", "try", "throw"] {
            if self.sees(word) {
                return Err(Fault::new(at, "E0493", format!("`{word}` is not taken in a component: make elements with `.map`, choose with `if` or `?:`")));
            }
        }
        let value = self.expr()?;
        let _ = self.eat(";");
        Ok(Some(Stmt::Expr(value)))
    }

    fn branch(&mut self) -> Result<Vec<Stmt<'a>>, Fault> {
        if self.sees("{") {
            return self.block();
        }
        Ok(self.stmt()?.into_iter().collect())
    }

    pub(crate) fn expr(&mut self) -> Result<Expr<'a>, Fault> {
        self.blank();
        let at = self.at;
        let test = self.binary(0)?;
        if self.eat("?") {
            let then = self.expr()?;
            self.expect(":")?;
            let other = self.expr()?;
            return Ok(Expr { at, kind: Kind::If(Box::new(test), Box::new(then), Box::new(other)) });
        }
        for word in ["+=", "-=", "*=", "/=", "++", "--"] {
            if self.sees(word) {
                return Err(Fault::new(
                    self.at,
                    "E0493",
                    format!(
                        "`{word}` is not taken: a component changes what it keeps with its state's setter"
                    ),
                ));
            }
        }
        if self.sees("=") {
            return Err(Fault::new(self.at, "E0493", "assignment is not taken: a component changes what it keeps with its state's setter, `setCount(count + 1)`"));
        }
        Ok(test)
    }

    fn binary(&mut self, level: usize) -> Result<Expr<'a>, Fault> {
        if level == BINARY.len() {
            return self.unary();
        }
        let mut left = self.binary(level + 1)?;
        'more: loop {
            self.blank();
            // No operator of this level starts with the next byte: none follows.
            let next = self.rest().as_bytes().first().copied();
            for op in BINARY[level].iter().filter(|op| Some(op.as_bytes()[0]) == next) {
                if self.eat(op) {
                    let right = self.binary(level + 1)?;
                    let at = left.at;
                    left = Expr { at, kind: Kind::Binary(op, Box::new(left), Box::new(right)) };
                    continue 'more;
                }
            }
            return Ok(left);
        }
    }

    fn unary(&mut self) -> Result<Expr<'a>, Fault> {
        self.blank();
        let at = self.at;
        for op in ["!", "-", "+"] {
            if self.eat(op) {
                let value = self.unary()?;
                return Ok(Expr { at, kind: Kind::Unary(op, Box::new(value)) });
            }
        }
        for word in ["typeof", "new", "await", "delete", "void"] {
            if self.sees(word) {
                return Err(Fault::new(at, "E0493", format!("`{word}` is not taken in a screen")));
            }
        }
        self.postfix()
    }

    fn postfix(&mut self) -> Result<Expr<'a>, Fault> {
        let mut value = self.primary()?;
        loop {
            let at = value.at;
            if self.sees("?.") {
                return Err(Fault::new(
                    self.at,
                    "E0493",
                    "`?.` is not taken: what a screen reads is always there",
                ));
            }
            if self.eat(".") {
                let name = self.name()?;
                value = Expr { at, kind: Kind::Member(Box::new(value), name) };
            } else if self.sees("(") {
                let args = self.args()?;
                value = Expr { at, kind: Kind::Call(Box::new(value), args) };
            } else if self.eat("[") {
                let index = self.expr()?;
                self.expect("]")?;
                value = Expr { at, kind: Kind::Index(Box::new(value), Box::new(index)) };
            } else if self.eat("as") {
                self.ty()?;
            } else if self.rest().starts_with('!') && !self.rest().starts_with("!=") {
                // TypeScript's non-null mark: nothing at run time.
                self.at += 1;
            } else if self.sees("<") && matches!(value.kind, Kind::Name(_)) {
                match self.type_arguments() {
                    Some(ty) => value = Expr { at, kind: Kind::Generic(Box::new(value), ty) },
                    None => return Ok(value),
                }
                continue;
            } else {
                return Ok(value);
            }
        }
    }

    /// `useState<number>(0)`: reads the type arguments when a call follows them, and
    /// leaves `a < b` alone.
    fn type_arguments(&mut self) -> Option<Ty> {
        let at = self.at;
        self.at += self.rest().find('<').unwrap_or(0) + 1;
        let read = (|| -> Result<Ty, Fault> {
            let first = self.ty()?;
            while self.eat(",") {
                self.ty()?;
            }
            self.expect(">")?;
            Ok(first)
        })();
        match read {
            Ok(ty) if self.sees("(") => Some(ty),
            _ => {
                self.at = at;
                None
            }
        }
    }

    fn args(&mut self) -> Result<Vec<Expr<'a>>, Fault> {
        self.expect("(")?;
        let mut args = Vec::new();
        while !self.eat(")") {
            if self.sees("...") {
                return Err(Fault::new(self.at, "E0493", "`...` is not taken: pass each value"));
            }
            args.push(self.expr()?);
            if !self.eat(",") {
                self.expect(")")?;
                break;
            }
        }
        Ok(args)
    }

    fn number(&mut self) -> Result<f64, Fault> {
        self.blank();
        let rest = self.rest();
        let mut len =
            rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '_')).unwrap_or(rest.len());
        // An exponent with its sign, `1e-7`: the sign ends the run above.
        let decimal = !rest.starts_with("0x") && !rest.starts_with("0X");
        if decimal && rest[..len].ends_with(['e', 'E']) && rest[len..].starts_with(['-', '+']) {
            let digits = rest[len + 1..].find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len() - len - 1);
            len += 1 + digits;
        }
        let written = &rest[..len];
        let joined;
        let written = if written.contains('_') {
            joined = written.replace('_', "");
            &joined
        } else {
            written
        };
        let value = match written.strip_prefix("0x") {
            Some(hex) => i64::from_str_radix(hex, 16).ok().map(|n| n as f64),
            None => written.parse::<f64>().ok(),
        };
        let value = value.ok_or_else(|| syntax(self.at, format!("`{}` is not a number", &rest[..len])))?;
        self.at += len;
        Ok(value)
    }

    fn primary(&mut self) -> Result<Expr<'a>, Fault> {
        self.blank();
        let at = self.at;
        let Some(c) = self.peek_char() else {
            return Err(syntax(at, "the file ends where a value was expected"));
        };
        let kind = match c {
            '0'..='9' | '.' => Kind::Number(self.number()?),
            '"' | '\'' => Kind::Text(self.string()?),
            '`' => self.template()?,
            '[' => {
                self.at += 1;
                let mut items = Vec::new();
                while !self.eat("]") {
                    self.blank();
                    let spread_at = self.at;
                    if self.eat("...") {
                        let value = self.expr()?;
                        items.push(Expr { at: spread_at, kind: Kind::Spread(Box::new(value)) });
                    } else {
                        items.push(self.expr()?);
                    }
                    if !self.eat(",") {
                        self.expect("]")?;
                        break;
                    }
                }
                Kind::List(items)
            }
            '{' => {
                self.at += 1;
                let mut fields = Vec::new();
                while !self.eat("}") {
                    self.blank();
                    let key_at = self.at;
                    if self.eat("...") {
                        let value = self.expr()?;
                        fields.push((Text::Borrowed(""), value));
                        if !self.eat(",") {
                            self.expect("}")?;
                            break;
                        }
                        continue;
                    }
                    let quoted = self.peek_char().is_some_and(|c| c == '"' || c == '\'');
                    let key = if quoted { self.string()? } else { Text::Borrowed(self.name()?) };
                    let value = if self.eat(":") {
                        self.expr()?
                    } else if quoted {
                        return Err(syntax(key_at, "a key in quotes is followed by `:` and its value, `{ \"key\": value }`; a name alone is written bare, `{ name }`"));
                    } else {
                        Expr { at: key_at, kind: Kind::Name(&self.text[key_at..self.at]) }
                    };
                    fields.push((key, value));
                    if !self.eat(",") {
                        self.expect("}")?;
                        break;
                    }
                }
                Kind::Object(fields)
            }
            '(' => {
                if let Some(arrow) = self.arrow()? {
                    return Ok(arrow);
                }
                self.at += 1;
                let value = self.expr()?;
                self.expect(")")?;
                return Ok(value);
            }
            '<' => Kind::Element(Box::new(self.element()?)),
            c if starts_name(c) => {
                let name = self.name()?;
                match name {
                    "true" => Kind::Truth(true),
                    "false" => Kind::Truth(false),
                    "null" | "undefined" => {
                        return Err(Fault::new(at, "E0493", format!("`{name}` is not taken: a screen's values are always there; hide an element with `hidden` or `&&`")))
                    }
                    "function" | "class" => {
                        return Err(Fault::new(at, "E0493", format!("`{name}` here is not taken: write an arrow function, `() => ...`")))
                    }
                    _ if self.sees("=>") => {
                        self.eat("=>");
                        let param = Param { at, pattern: Pattern::Name(name), ty: None };
                        let body = self.arrow_body()?;
                        return Ok(Expr { at, kind: Kind::Arrow(vec![param], body) });
                    }
                    _ => Kind::Name(name),
                }
            }
            _ => return Err(syntax(at, format!("`{c}` cannot start a value"))),
        };
        Ok(Expr { at, kind })
    }

    /// An arrow function from its `(`, or None when the brackets hold a value instead.
    fn arrow(&mut self) -> Result<Option<Expr<'a>>, Fault> {
        let at = self.at;
        let params = match self.params() {
            Ok(params) => params,
            Err(_) => {
                self.at = at;
                return Ok(None);
            }
        };
        let typed = self.at;
        if self.eat(":") && self.ty().is_err() {
            self.at = typed;
        }
        if !self.eat("=>") {
            self.at = at;
            return Ok(None);
        }
        let body = self.arrow_body()?;
        Ok(Some(Expr { at, kind: Kind::Arrow(params, body) }))
    }

    fn arrow_body(&mut self) -> Result<Body<'a>, Fault> {
        if self.sees("{") {
            return Ok(Body::Block(self.block()?));
        }
        Ok(Body::Expr(Box::new(self.expr()?)))
    }

    fn template(&mut self) -> Result<Kind<'a>, Fault> {
        let start = self.at;
        self.at += 1;
        let (mut texts, mut values) = (Vec::new(), Vec::new());
        // The text since `from`: a slice of the file, made only once it has an escape.
        let mut from = self.at;
        let mut made: Option<String> = None;
        let source = self.text;
        let text = |made: &mut Option<String>, from: usize, to: usize| match made.take() {
            Some(made) => Text::Owned(made),
            None => Text::Borrowed(&source[from..to]),
        };
        loop {
            let Some(c) = self.peek_char() else {
                return Err(syntax(start, "this template string has no closing `` ` ``"));
            };
            let here = self.at;
            self.at += c.len_utf8();
            match c {
                '`' => {
                    texts.push(text(&mut made, from, here));
                    return Ok(Kind::Template(texts, values));
                }
                '\\' => {
                    let escaped = self.escape(start)?;
                    made.get_or_insert_with(|| self.text[from..here].to_owned()).push(escaped);
                }
                '$' if self.rest().starts_with('{') => {
                    self.at += 1;
                    texts.push(text(&mut made, from, here));
                    values.push(self.expr()?);
                    self.expect("}")?;
                    from = self.at;
                }
                c => {
                    if let Some(made) = made.as_mut() {
                        made.push(c);
                    }
                }
            }
        }
    }

    fn element(&mut self) -> Result<Element<'a>, Fault> {
        let at = self.at;
        self.expect("<")?;
        if self.eat(">") {
            let children = self.children("")?;
            return Ok(Element { at, tag: "", attrs: Vec::new(), children });
        }
        let tag = self.tag()?;
        let mut attrs = Vec::new();
        loop {
            self.blank();
            if self.eat("/>") {
                return Ok(Element { at, tag, attrs, children: Vec::new() });
            }
            if self.eat(">") {
                break;
            }
            let attr_at = self.at;
            if self.sees("{") {
                return Err(Fault::new(
                    attr_at,
                    "E0493",
                    "`{...props}` on an element is not taken: write each attribute",
                ));
            }
            let name = self.tag()?;
            let value = if self.eat("=") {
                self.blank();
                if self.peek_char().is_some_and(|c| c == '"' || c == '\'') {
                    let value_at = self.at;
                    Some(Expr { at: value_at, kind: Kind::Text(self.string()?) })
                } else {
                    self.expect("{")?;
                    let value = self.expr()?;
                    self.expect("}")?;
                    Some(value)
                }
            } else {
                None
            };
            attrs.push(Attr { at: attr_at, name, value });
        }
        let children = self.children(tag)?;
        Ok(Element { at, tag, attrs, children })
    }

    /// A tag or an attribute's name: letters, digits, `-` and `.`.
    fn tag(&mut self) -> Result<Word<'a>, Fault> {
        self.blank();
        let rest = self.rest();
        if !rest.chars().next().is_some_and(starts_name) {
            return Err(syntax(self.at, "expected an element's or an attribute's name here"));
        }
        let len =
            rest.find(|c: char| !(in_name(c) || c == '-' || c == '.' || c == ':')).unwrap_or(rest.len());
        self.at += len;
        Ok(&rest[..len])
    }

    fn children(&mut self, tag: &str) -> Result<Vec<Child<'a>>, Fault> {
        let mut children = Vec::new();
        // The text since the last element or value: the file from `from`.
        let mut from = self.at;
        let mut text_at = self.at;
        loop {
            let Some(c) = self.peek_char() else {
                return Err(syntax(self.at, format!("`<{tag}>` is not closed: write `</{tag}>`")));
            };
            match c {
                '<' if self.rest().starts_with("</") => {
                    push_text(&mut children, text_at, &self.text[from..self.at]);
                    let close_at = self.at;
                    self.at += 2;
                    let closed = if self.eat(">") { "" } else { self.tag()? };
                    if closed != tag {
                        return Err(syntax(
                            close_at,
                            format!("`</{closed}>` closes `<{tag}>`: they must match"),
                        ));
                    }
                    if !closed.is_empty() {
                        self.expect(">")?;
                    }
                    return Ok(children);
                }
                '<' => {
                    push_text(&mut children, text_at, &self.text[from..self.at]);
                    children.push(Child::Element(self.element()?));
                    (from, text_at) = (self.at, self.at);
                }
                '{' => {
                    push_text(&mut children, text_at, &self.text[from..self.at]);
                    self.at += 1;
                    self.blank();
                    if !self.eat("}") {
                        children.push(Child::Expr(self.expr()?));
                        self.expect("}")?;
                    }
                    (from, text_at) = (self.at, self.at);
                }
                c => {
                    if from == self.at && !c.is_whitespace() {
                        text_at = self.at;
                    }
                    self.at += c.len_utf8();
                }
            }
        }
    }
}

/// JSX's rule for text between tags: lines are trimmed, blank ones dropped, and the rest
/// joined by one space.
fn push_text<'a>(children: &mut Vec<Child<'a>>, at: At, text: &'a str) {
    if !text.contains('\n') {
        if !text.is_empty() {
            children.push(Child::Text(at, Text::Borrowed(text)));
        }
        return;
    }
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let Some(first) = lines.next() else { return };
    let joined = match lines.next() {
        None => Text::Borrowed(first),
        Some(second) => {
            let mut joined = [first, second].join(" ");
            for line in lines {
                joined.push(' ');
                joined.push_str(line);
            }
            Text::Owned(joined)
        }
    };
    children.push(Child::Text(at, joined));
}
