//! JSON-RPC 2.0, one message per line. This file knows the envelope and nothing about
//! what the methods do: a dialect (`catalogue::call`, or `mcp::route`) is passed in.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use serde_json::{json, Map, Value};

use crate::error::RemoteError;

/// One request, taken out of its envelope.
pub(crate) struct Request {
    /// The method name.
    pub(crate) method: String,
    /// The parameters: an empty object when the request sent none.
    pub(crate) params: Map<String, Value>,
}

/// Answers one line. Returns the reply line, or `None` for a notification (a request
/// with no id), which is carried out and never answered.
pub(crate) fn answer(
    line: &str,
    folder: &Path,
    route: impl FnOnce(&Request) -> Result<Value, RemoteError>,
) -> Option<String> {
    let (id, request) = read(line);
    let outcome = request.and_then(|request| {
        // A panic fails this one request, not the server.
        catch_unwind(AssertUnwindSafe(|| route(&request))).unwrap_or_else(|panic| {
            let reason = panic.downcast_ref::<String>().map(String::as_str);
            let reason = reason.or_else(|| panic.downcast_ref::<&str>().copied()).unwrap_or("no message");
            Err(RemoteError::Internal { reason: reason.to_owned() })
        })
    });
    let id = id?;
    let reply = match outcome {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err(error) => json!({"jsonrpc": "2.0", "id": id, "error": error_object(&error, folder)}),
    };
    // Written straight into the line: `Display` (`to_string`) writes the same bytes through
    // the formatter, a call for each piece, a third of a long list's time.
    Some(serde_json::to_string(&reply).expect("a JSON value is always written"))
}

/// The JSON-RPC error object: the number, the message, and in `data` the engine's stable
/// code with the file and line when they are known, and for a script that failed the
/// entity it had last touched (`entity`, and its `name` or null). The file is named from `folder`, the
/// project file's folder.
pub(crate) fn error_object(error: &RemoteError, folder: &Path) -> Value {
    let mut data = Map::new();
    data.insert("code".into(), json!(error.code()));
    if let Some(file) = error.file_in(folder) {
        data.insert("file".into(), json!(file));
    }
    if let Some(line) = error.line() {
        data.insert("line".into(), json!(line));
    }
    #[cfg(feature = "script")]
    if let RemoteError::Script(script) = error {
        if let Some((entity, name)) = script.entity() {
            data.insert("entity".into(), json!(format!("e{}.{}", entity.index(), entity.generation())));
            data.insert("name".into(), json!(name));
        }
        if let Some(column) = script.column() {
            data.insert("column".into(), json!(column));
        }
        if let Some(fault) = script.fault() {
            data.insert("nil".into(), nil(fault.nil.as_ref()));
        }
    }
    #[cfg(feature = "protocol")]
    if let RemoteError::Planning { command, tried } = error {
        data.insert("command".into(), json!(command));
        let tried: Map<String, Value> =
            tried.iter().map(|(key, value)| ((*key).to_owned(), value.clone())).collect();
        data.insert("tried".into(), Value::Object(tried));
    }
    #[cfg(feature = "protocol")]
    if let RemoteError::Clashed { clashes, .. } = error {
        data.insert("clashes".into(), json!(clashes));
    }
    if let RemoteError::Version { requested, supported } = error {
        data.insert("requested".into(), json!(requested));
        data.insert("supported".into(), json!(supported));
    }
    json!({"code": error.rpc_code(), "message": error.to_string(), "data": data})
}

/// A nil a script indexed, called or gave to an operator, as an answer says it: `{name,
/// how, key, op, also, since, last_written}`, or null.
#[cfg(feature = "script")]
pub(crate) fn nil(nil: Option<&frost_script::Nil>) -> Value {
    nil.map_or(Value::Null, |nil| {
        let wrote = nil
            .last_written
            .as_ref()
            .map(|wrote| json!({"file": wrote.file, "line": wrote.line, "step": wrote.step}));
        json!({
            "name": nil.name, "how": nil.how, "key": nil.key, "op": nil.op, "also": nil.also,
            "since": nil.since, "last_written": wrote,
        })
    })
}

/// Takes a line apart into the id the reply must carry and the request. The id is
/// `None` for a notification, and null when the line did not get far enough to have one.
fn read(line: &str) -> (Option<Value>, Result<Request, RemoteError>) {
    let wrong = |problem: &str| Err(RemoteError::NotARequest { problem: problem.to_owned() });
    let null = Some(Value::Null);
    let mut message = match serde_json::from_str(line) {
        Ok(Value::Object(message)) => message,
        Ok(Value::Array(_)) => {
            return (null, wrong("batches are not supported; send the requests one per line"))
        }
        Ok(_) => return (null, wrong("it is not a JSON object")),
        Err(error) => return (null, Err(RemoteError::NotJson { reason: error.to_string() })),
    };
    let id = match message.remove("id") {
        Some(id) if id.is_string() || id.is_number() => Some(id),
        None => None,
        Some(_) => return (null, wrong("\"id\" must be a string or a number")),
    };
    if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        // Not JSON-RPC at all, so the no-reply rule for notifications does not apply.
        return (id.or(null), wrong("\"jsonrpc\" must be \"2.0\""));
    }
    let Some(Value::String(method)) = message.remove("method") else {
        return (id.or(null), wrong("\"method\" must be a string naming a command"));
    };
    let params = match message.remove("params") {
        None => Map::new(),
        Some(Value::Object(params)) => params,
        Some(_) => {
            let problem =
                "\"params\" must be an object of named parameters, like {\"steps\": 10}.".to_owned();
            return (id, Err(RemoteError::BadParams { command: method, problem }));
        }
    };
    (id, Ok(Request { method, params }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_fails_one_request_and_the_next_is_answered() {
        let line = r#"{"jsonrpc":"2.0","id":1,"method":"any"}"#;
        let reply = answer(line, Path::new(""), |_| panic!("the floor gave way")).unwrap();
        let reply: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!((reply["id"].as_i64(), reply["error"]["code"].as_i64()), (Some(1), Some(-32603)));
        assert_eq!(reply["error"]["data"]["code"], "E0419");
        assert!(reply["error"]["message"].as_str().unwrap().contains("(the floor gave way)"), "{reply}");

        let reply = answer(line, Path::new(""), |request| Ok(json!(request.method))).unwrap();
        assert_eq!(reply, r#"{"id":1,"jsonrpc":"2.0","result":"any"}"#);
    }
}
