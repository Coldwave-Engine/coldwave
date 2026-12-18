//! The text the walk hands over: lists in round brackets, words between spaces, `;` to
//! the end of a line a comment.

#[derive(Clone, Debug, PartialEq)]
pub enum S {
    Word(String, u32),
    List(Vec<S>, u32),
}

impl S {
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

    pub fn list(&self) -> Result<&[S], String> {
        match self {
            S::List(items, _) => Ok(items),
            S::Word(word, _) => Err(format!("a list was expected, and `{word}` is here")),
        }
    }

    /// A list's first word and the rest of it.
    pub fn form(&self) -> Result<(&str, &[S]), String> {
        match self.list()? {
            [head, rest @ ..] => Ok((head.word()?, rest)),
            [] => Err("an empty list where a form was expected".to_owned()),
        }
    }
}

impl std::fmt::Display for S {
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
pub fn parse(text: &str) -> Result<Vec<S>, String> {
    let mut stack: Vec<(Vec<S>, u32)> = vec![(Vec::new(), 1)];
    let mut word = String::new();
    let mut comment = false;
    for (line, row) in text.lines().enumerate() {
        for c in row.chars().chain(std::iter::once('\n')) {
            if comment {
                comment = c != '\n';
                continue;
            }
            if !(c.is_whitespace() || c == '(' || c == ')' || c == ';') {
                word.push(c);
                continue;
            }
            if !word.is_empty() {
                stack.last_mut().unwrap().0.push(S::Word(std::mem::take(&mut word), line as u32 + 1));
            }
            match c {
                '(' => stack.push((Vec::new(), line as u32 + 1)),
                ')' => {
                    let done = stack.pop().unwrap();
                    match stack.last_mut() {
                        Some(outer) => outer.0.push(S::List(done.0, done.1)),
                        None => return Err(format!("line {}: a `)` closes nothing", line + 1)),
                    }
                }
                ';' => comment = true,
                _ => {}
            }
        }
    }
    if stack.len() != 1 {
        return Err(format!("line {}: the text ends inside a list", stack.last().unwrap().1));
    }
    Ok(stack.pop().unwrap().0)
}
