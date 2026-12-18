//! Why a project file could not be read: each error's code, line and sentence.

use std::fmt;

/// Why a project file could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectError {
    /// A streaming grid is invalid (E0576).
    Stream {
        /// What to change.
        problem: String,
        /// Project line.
        line: Option<usize>,
    },
    /// The text is not valid TOML.
    Syntax {
        /// The parser's message.
        message: String,
        /// The 1-based line of the problem, when known.
        line: Option<usize>,
    },
    /// A key holds the wrong kind of value.
    WrongType {
        /// The key, as a dotted path from the top of the file.
        path: String,
        /// What the format asks for.
        expected: &'static str,
        /// What the file has.
        found: &'static str,
        /// The 1-based line it was written on.
        line: Option<usize>,
    },
    /// A key is not part of the format, or a recording names an action that is not declared.
    UnknownKey {
        /// The key, as a dotted path from the top of the file.
        path: String,
        /// The keys that can be written there.
        allowed: Vec<String>,
        /// The 1-based line it was written on.
        line: Option<usize>,
    },
    /// A recorded stretch does not say how long it lasts.
    NoSteps {
        /// The stretch, as a dotted path from the top of the file.
        path: String,
        /// The 1-based line it starts on.
        line: Option<usize>,
    },
    /// A key holds the right kind of value, but one the format does not allow.
    BadValue {
        /// The key, as a dotted path from the top of the file.
        path: String,
        /// What is wrong with the value and what is allowed, as the end of a sentence
        /// that starts with the key.
        problem: String,
        /// The 1-based line it was written on.
        line: Option<usize>,
    },
}

impl ProjectError {
    /// The stable code for this error.
    pub fn code(&self) -> &'static str {
        self.parts().0
    }

    /// The 1-based line the error points at, when known.
    pub fn line(&self) -> Option<usize> {
        self.parts().1
    }

    fn parts(&self) -> (&'static str, Option<usize>) {
        match self {
            ProjectError::Stream { line, .. } => ("E0576", *line),
            ProjectError::Syntax { line, .. } => ("E0402", *line),
            ProjectError::WrongType { line, .. } => ("E0403", *line),
            ProjectError::UnknownKey { line, .. } => ("E0404", *line),
            ProjectError::NoSteps { line, .. } => ("E0405", *line),
            ProjectError::BadValue { line, .. } => ("E0408", *line),
        }
    }
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (code, line) = self.parts();
        write!(f, "{code}")?;
        if let Some(line) = line {
            write!(f, " line {line}")?;
        }
        write!(f, ": ")?;
        match self {
            ProjectError::Stream { problem, .. } => f.write_str(problem),
            ProjectError::Syntax { message, .. } => write!(f, "the file is not valid TOML: {message}"),
            ProjectError::WrongType { path, expected, found, .. } => {
                write!(f, "`{path}` must be {expected}, but the file has {found}.")
            }
            ProjectError::UnknownKey { path, allowed, .. } => {
                let key = path.rsplit('.').next().unwrap_or(path);
                let meant = frost_core::meant::did_you_mean(key, allowed.iter().map(|known| known.as_ref()));
                write!(
                    f,
                    "`{path}` is not known here.{meant} What can be written here: {}.",
                    allowed.join(", ")
                )
            }
            ProjectError::NoSteps { path, .. } => {
                write!(f, "`{path}` does not say how long it lasts. Add `steps = N`.")
            }
            ProjectError::BadValue { path, problem, .. } => write!(f, "`{path}` {problem}"),
        }
    }
}
