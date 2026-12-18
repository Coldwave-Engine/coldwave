//! The Model Context Protocol adapter: the catalogue as MCP tools, over the same
//! line-per-message JSON-RPC as the plain protocol. Nothing here is written per command.
//!
//! Implemented revision: **2026-07-28**, the stateless one. Every request names its
//! revision in `params._meta`, `server/discover` describes the server, and there is no
//! handshake. Clients of the revisions before it (2025-11-25 and earlier) open with
//! `initialize` instead; that handshake is answered too, and the other answers are valid
//! for both, so the server keeps no per-connection state and needs none.

use serde_json::{json, Map, Value};

use crate::catalogue::{self, Command, Kind, Trust, CATALOGUE};
use crate::error::RemoteError;
use crate::rpc::Request;
use crate::session::Session;

/// The revision this server implements.
pub const REVISION: &str = "2026-07-28";
/// The handshake revisions answered for older clients, newest first.
const HANDSHAKE_REVISIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
/// How long a client may keep the tool list, in milliseconds. The list is fixed for the
/// life of the process.
const LIST_TTL_MS: u64 = 3_600_000;
const INSTRUCTIONS: &str = "A running Coldwave game. Start with reference_read for the core and index; \
use reference_search to find a page or call, and reference_read with protocol.COMMAND for a tool's full contract \
(a tool's list gives each parameter's first sentence). The core of the loop is listed; tools_more {group} lists more. \
Read the game with game_info, world_query and world_get. To play input and read what came of it, use one \
game_try {inputs, read}, not input_set, game_step and world_get in turn (60 steps are one second); inspect frame_capture. \
From a shell, `frost run --headless --steps N --state --input run.toml game.toml` plays \
`recording = [ { steps = 90, move_x = 1 } ]` and prints what scripts keep, and \
`frost blame game.toml --input run.toml --step N hero.Transform.y` reads one field there. Change the game and prove it in one call with \
change_prove {says, edits, expect}: it plays the edits beside the game, says how the run's ending changed and \
names the next call; write the edits once it passes. Tool descriptions and annotations identify writes; \
project and landing commands can write files, and script_reload runs supplied code.";

/// What MCP's tools act on: the session in this process, or one this process joined.
/// Everything else an MCP answer holds is the catalogue's, the same either way.
pub trait Tools {
    /// Carries out one command of the catalogue: its result, or its refusal as the
    /// protocol sends it, the message and the error's `data`.
    fn call(&mut self, command: &str, arguments: &Map<String, Value>) -> Result<Value, (String, Value)>;
    /// The client said who it is: an `initialize` with `clientInfo`.
    fn hello(&mut self, who: &str, model: Option<&str>);
    /// The groups of tools this connection opened beyond the core (`tools.more`).
    fn opened(&mut self) -> &mut std::collections::BTreeSet<String>;
}

/// The session in this process, with the trust its connection was granted.
pub(crate) struct Local<'a> {
    pub(crate) session: &'a mut Session,
    pub(crate) granted: Trust,
}

impl Tools for Local<'_> {
    fn call(&mut self, command: &str, arguments: &Map<String, Value>) -> Result<Value, (String, Value)> {
        catalogue::call(self.session, self.granted, command, arguments).map_err(|error| {
            let data = crate::rpc::error_object(&error, self.session.folder())["data"].take();
            (error.to_string(), data)
        })
    }

    fn hello(&mut self, who: &str, model: Option<&str>) {
        let step = self.session.steps();
        self.session.hands.say(who, true, model, None, None, step);
    }

    fn opened(&mut self) -> &mut std::collections::BTreeSet<String> {
        self.session.hands.opened()
    }
}

thread_local! {
    /// Whether the request being answered changed its connection's tool list.
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    static CHANGED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The reply to one line of MCP, with the notice that the tool list changed after it when
/// the request opened a group (`tools.more`): two lines then.
pub(crate) fn reply(answer: Option<String>) -> Option<String> {
    match CHANGED.with(|changed| changed.replace(false)) {
        true => {
            let notice = json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"});
            Some(match answer {
                Some(answer) => format!("{answer}\n{notice}"),
                None => notice.to_string(),
            })
        }
        false => answer,
    }
}

/// Answers one line of MCP for `tools`: the reply line, or `None` for a notification.
/// What a server that joined another's session (`frost mcp --join`) answers with.
pub fn answer(line: &str, tools: &mut impl Tools) -> Option<String> {
    reply(crate::rpc::answer(line, std::path::Path::new(""), |request| route(tools, request)))
}

/// Answers one MCP request.
pub(crate) fn route(tools: &mut impl Tools, request: &Request) -> Result<Value, RemoteError> {
    let params = &request.params;
    let asked = params.get("_meta").and_then(|meta| meta.get(VERSION_KEY)).and_then(Value::as_str);
    if let Some(requested) = asked.filter(|requested| *requested != REVISION) {
        return Err(RemoteError::Version {
            requested: requested.to_owned(),
            supported: vec![REVISION.to_owned()],
        });
    }
    match request.method.as_str() {
        "server/discover" => Ok(json!({
            "resultType": "complete",
            "supportedVersions": [REVISION],
            "capabilities": {"tools": {}},
            "instructions": INSTRUCTIONS,
            "ttlMs": LIST_TTL_MS,
            "cacheScope": "public",
            "_meta": server_meta(),
        })),
        "initialize" => {
            // The client's name is the agent's hand: what it writes names it.
            if let Some((who, model)) = client_info(params) {
                tools.hello(&who, model.as_deref());
            }
            let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or_default();
            let revision =
                HANDSHAKE_REVISIONS.iter().find(|known| **known == asked).unwrap_or(&HANDSHAKE_REVISIONS[0]);
            Ok(json!({
                "protocolVersion": revision,
                "capabilities": {"tools": {"listChanged": true}},
                "serverInfo": server_info(),
                "instructions": INSTRUCTIONS,
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({
            "resultType": "complete",
            "tools": listed(tools),
            "ttlMs": LIST_TTL_MS,
            "cacheScope": "public",
            "_meta": server_meta(),
        })),
        "tools/call" => call(tools, params),
        other => Err(RemoteError::UnknownCommand { name: other.to_owned() }),
    }
}

/// The tools a connection is listed: the core and the groups it opened (`tools.rs`).
fn listed(tools: &mut impl Tools) -> Vec<Value> {
    let opened = tools.opened().clone();
    CATALOGUE.iter().filter(|command| crate::tools::listed(command.name, &opened)).map(tool).collect()
}

/// Who an `initialize` says the client is: `clientInfo.name`, cut to a hand's longest
/// name, and its version as the model, when it gives them.
fn client_info(params: &Map<String, Value>) -> Option<(String, Option<String>)> {
    let info = params.get("clientInfo")?;
    let who: String = info.get("name")?.as_str()?.trim().chars().take(64).collect();
    let model = info.get("version").and_then(Value::as_str).filter(|model| !model.is_empty());
    (!who.is_empty()).then(|| (who, model.map(str::to_owned)))
}

fn server_info() -> Value {
    json!({"name": "frost", "title": "Coldwave", "version": env!("CARGO_PKG_VERSION")})
}

fn server_meta() -> Value {
    json!({"io.modelcontextprotocol/serverInfo": server_info()})
}

/// A command's MCP tool name. Many clients accept only letters, digits, `_` and `-` in a
/// tool name, so the dot becomes an underscore: `game.step` is the tool `game_step`.
fn tool_name(command: &Command) -> String {
    command.name.replace('.', "_")
}

/// A parameter's hint as a tool's schema gives it: its first sentence. The whole hint is
/// the command's declaration, which `reference_read {name: "protocol.COMMAND"}` reads; every
/// tool's list costs a client before its first call, so it carries the least that chooses.
fn first_sentence(hint: &str) -> &str {
    let mut from = 0;
    while let Some(at) = hint[from..].find(". ") {
        let end = from + at + 1;
        // An abbreviation or a dotted name (`e.g.`, `game.step.`) is not a sentence's end.
        let word = hint[..end - 1].rsplit(|c: char| c.is_whitespace()).next().unwrap_or_default();
        if !word.is_empty() && !word.contains('.') {
            return &hint[..end];
        }
        from = end;
    }
    hint
}

/// One command as an MCP tool: description, input schema and behaviour hints, all read
/// from the declaration.
fn tool(command: &Command) -> Value {
    let mut properties = Map::new();
    for param in command.params {
        let mut schema = param.kind.schema();
        schema["description"] = json!(first_sentence(param.hint));
        properties.insert(param.name.to_owned(), schema);
    }
    let required: Vec<&str> =
        command.params.iter().filter(|param| !param.optional).map(|param| param.name).collect();
    json!({
        "name": tool_name(command),
        "title": command.name,
        "description": command.summary,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        },
        "annotations": {
            "readOnlyHint": command.read_only,
            // A write replaces what was there: a field, the held input, the clock, the code.
            "destructiveHint": !command.read_only,
            "idempotentHint": command.read_only,
            // A game is a closed world: no tool reaches outside the process.
            "openWorldHint": false,
        },
    })
}

/// `tools/call`. A request that names no known tool is a protocol error; a command that
/// refuses is a tool result with `isError`, which a model can read and correct.
fn call(tools: &mut impl Tools, params: &Map<String, Value>) -> Result<Value, RemoteError> {
    let bad = |problem: String| RemoteError::BadParams { command: "tools/call".into(), problem };
    let name = params.get("name").and_then(Value::as_str);
    let name =
        name.ok_or_else(|| bad("\"name\" is missing: the tool to call, as tools/list names it.".into()))?;
    let command = CATALOGUE
        .iter()
        .find(|command| tool_name(command) == name)
        .ok_or_else(|| bad(format!("there is no tool named \"{name}\". Call tools/list for the tools.")))?;
    let none = Map::new();
    let arguments = match params.get("arguments") {
        None => &none,
        Some(Value::Object(arguments)) => arguments,
        Some(_) => return Err(bad("\"arguments\" must be an object of named arguments.".into())),
    };

    let mut result = match tools.call(command.name, arguments) {
        Ok(result) => result,
        Err((message, data)) => {
            return Ok(json!({
                "resultType": "complete",
                "content": [{"type": "text", "text": message}],
                "structuredContent": data,
                "isError": true,
            }));
        }
    };
    // A group opened is listed to this connection from now on, and the client told.
    if command.name == "tools.more" {
        if let Some(group) = result["group"].as_str() {
            if tools.opened().insert(group.to_owned()) {
                CHANGED.with(|changed| changed.set(true));
            }
        }
    }
    // A picture travels as an image block, not as base64 inside the JSON text.
    let mut images = Vec::new();
    for field in command.result.iter().filter(|field| field.kind == Kind::Png) {
        if let Some(Value::String(data)) = result.as_object_mut().and_then(|result| result.remove(field.name))
        {
            images.push(json!({"type": "image", "data": data, "mimeType": "image/png"}));
        }
    }
    let mut content = vec![json!({"type": "text", "text": result.to_string()})];
    content.append(&mut images);
    Ok(json!({"resultType": "complete", "content": content, "structuredContent": result, "isError": false}))
}
