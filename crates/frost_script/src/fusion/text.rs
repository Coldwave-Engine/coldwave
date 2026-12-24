//! The text the walk hands over: lists in round brackets, words between spaces, `;` to
//! the end of a line a comment.

/// A word is the text's own: a script's trees have a hundred thousand.
#[derive(Clone, Debug, PartialEq)]
pub enum S<'a> {
    Word(&'a str, u32),
    List(Vec<S<'a>>, u32),
}

impl<'a> S<'a> {
    pub fn line(&self) -> u32 {
        match self {
            Self::Word(_, line) | Self::List(_, line) => *line,
        }
    }
    pub fn error(&self, message: String) -> String {
        if message.starts_with("line ") {
            message
        } else {
            format!("line {}: {message}", self.line())
        }
    }

    pub fn word(&self) -> Result<&str, String> {
        match self {
            S::Word(word, _) => Ok(word),
            S::List(..) => Err(format!("a word was expected, and a list is here: {self}")),
        }
    }

    pub fn list(&self) -> Result<&[S<'a>], String> {
        match self {
            S::List(items, _) => Ok(items),
            S::Word(word, _) => Err(format!("a list was expected, and `{word}` is here")),
        }
    }

    /// A list's first word and the rest of it.
    pub fn form(&self) -> Result<(&str, &[S<'a>]), String> {
        match self.list()? {
            [head, rest @ ..] => Ok((head.word()?, rest)),
            [] => Err("an empty list where a form was expected".to_owned()),
        }
    }
}

impl std::fmt::Display for S<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            S::Word(word, _) => write!(f, "{word}"),
            S::List(items, _) => {
                write!(f, "(")?;
                for (at, item) in items.iter().enumerate() {
                    write!(f, "{}{item}", if at == 0 { "" } else { " " })?;
                }
                write!(f, ")")
            }
        }
    }
}

/// Every top-level list of `text`.
pub fn parse(text: &str) -> Result<Vec<S<'_>>, String> {
    let mut stack: Vec<(Vec<S>, u32)> = vec![(Vec::new(), 1)];
    let mut line = 1;
    let mut rest = text;
    // Up to the next character that ends a word, whichever it is.
    while !rest.is_empty() {
        let end = rest
            .bytes()
            .position(|byte| byte <= b' ' || !byte.is_ascii() || matches!(byte, b'(' | b')' | b';'))
            .unwrap_or(rest.len());
        let ends = |c: char| c.is_whitespace() || matches!(c, '(' | ')' | ';');
        let end = rest[end..].find(ends).map_or(rest.len(), |more| end + more);
        if end > 0 {
            stack.last_mut().unwrap().0.push(S::Word(&rest[..end], line));
        }
        rest = &rest[end..];
        let Some(c) = rest.chars().next() else { break };
        rest = &rest[c.len_utf8()..];
        match c {
            '\n' => line += 1,
            '(' => stack.push((Vec::new(), line)),
            ')' => {
                let done = stack.pop().unwrap();
                match stack.last_mut() {
                    Some(outer) => outer.0.push(S::List(done.0, done.1)),
                    None => return Err(format!("line {line}: a `)` closes nothing")),
                }
            }
            ';' => rest = &rest[rest.find('\n').unwrap_or(rest.len())..],
            _ => {}
        }
    }
    if stack.len() != 1 {
        return Err(format!("line {}: the text ends inside a list", stack.last().unwrap().1));
    }
    Ok(stack.pop().unwrap().0)
}

/// The greatest line any statement of these trees names.
pub(super) fn last_line(forms: &[S]) -> u32 {
    let mut last = 0;
    for form in forms {
        if let S::List(items, _) = form {
            if let [S::Word(head, _), S::Word(line, _), ..] = &items[..] {
                if matches!(
                    *head,
                    "let" | "set" | "do" | "if" | "while" | "for" | "loop" | "return" | "break" | "continue"
                ) {
                    last = last.max(line.parse().unwrap_or(0));
                }
            }
            last = last.max(last_line(items));
        }
    }
    last
}

/// The line of the first cast of a number's bits in a form, if it has one.
pub(super) fn casts(form: &S) -> Option<u32> {
    match form {
        S::List(items, line) => match &items[..] {
            // Nor an address as a whole number: only the trees that keep the static
            // fields do (`kept.rs`), and those are the engine's own.
            [S::Word(head, _), ..] if matches!(*head, "bits" | "addr" | "as" | "area") => Some(*line),
            _ => items.iter().find_map(casts),
        },
        S::Word(..) => None,
    }
}
