//! A Luau error made one of ours: the binding's types stay inside this crate.

use super::ScriptError;

impl ScriptError {
    /// Turns an error from the Luau binding into ours, so its types stay inside this crate.
    /// `memory_limit` is what a refused allocation is reported against.
    pub(crate) fn from_lua(script: &str, error: &mlua::Error, memory_limit: usize) -> Self {
        if out_of_memory(error) {
            return ScriptError::Memory { script: script.to_owned(), limit: memory_limit };
        }
        match error {
            mlua::Error::SyntaxError { message, .. } => {
                let (line, message) = split_location(script, message);
                ScriptError::Syntax { script: script.to_owned(), line, message }
            }
            // An error returned by one of our own functions: the message is ours, and the
            // line is the first frame of this script in the call stack.
            mlua::Error::CallbackError { traceback, cause } => {
                let message = match &**cause {
                    mlua::Error::RuntimeError(message) => message.clone(),
                    other => other.to_string(),
                };
                let line = traceback.lines().find_map(|frame| split_location(script, frame).0);
                ScriptError::Runtime {
                    script: script.to_owned(),
                    line,
                    message,
                    entity: None,
                    fault: None,
                    library: None,
                }
            }
            mlua::Error::RuntimeError(message) => {
                let first = message.lines().next().unwrap_or_default();
                let (line, message) = split_location(script, first);
                ScriptError::Runtime {
                    script: script.to_owned(),
                    line,
                    message,
                    entity: None,
                    fault: None,
                    library: None,
                }
            }
            other => ScriptError::Runtime {
                script: script.to_owned(),
                line: None,
                message: other.to_string(),
                entity: None,
                fault: None,
                library: None,
            },
        }
    }
}

/// Whether the error is a refused allocation, raised directly or inside one of our own
/// functions.
fn out_of_memory(error: &mlua::Error) -> bool {
    match error {
        mlua::Error::MemoryError(_) => true,
        mlua::Error::CallbackError { cause, .. } => out_of_memory(cause),
        _ => false,
    }
}

/// Splits `name:12: message` into the line and the message. Text that does not start with
/// this script's name and a line number is returned whole, with no line.
fn split_location(script: &str, text: &str) -> (Option<usize>, String) {
    let located =
        text.trim_start().strip_prefix(script).and_then(|rest| rest.strip_prefix(':')).and_then(|rest| {
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            let line = rest[..digits].parse().ok()?;
            Some((line, rest[digits..].trim_start_matches(':').trim()))
        });
    match located {
        Some((line, message)) => (Some(line), message.to_owned()),
        None => (None, text.trim().to_owned()),
    }
}
