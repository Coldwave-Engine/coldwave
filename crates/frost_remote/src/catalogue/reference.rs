//! Documentation uses the same catalogue and read trust on every transport.
use super::*;

pub(super) const READ: Command = Command {
    name: "reference.read",
    summary: "Use to read the game-making core, a reference page, a call or a component field before editing a game. Fetch protocol.COMMAND for a tool's full contract.",
    about: "Reads the game-making core and index, a page, a script call, a component field, or a protocol.COMMAND declaration. Same text as frost reference. Changes nothing; available to planning hands.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("name", Kind::Text, "A page or exact entry name, such as drawing, sound.play, Sprite.image or protocol.world.get. Left out: core and index."),
        optional("all", Kind::Scalar, "true: the complete legacy scripting reference, as frost reference --all. Cannot be combined with name."),
    ],
    result: &[field("text", Kind::Text, "The reference in Markdown, with stable ordering and no timestamps.")],
    run: read,
};

pub(super) const SEARCH: Command = Command {
    name: "reference.search",
    summary: "Use to find the right reference page or call when you know a topic but not its name. Matches every query word and returns ranked names with pages.",
    about: "Finds reference entries matching every query word, ranked by exact name, name matches, then body matches; lexical ties. A word matches by its stem too, and another engine's name (Destroy, Update) by what it is here. With no entry that has every word, those with any follow a first line that says so; with none, one line says so and names the closest topics: never empty. One line per entry: its name, its page and the one sentence of what it is, as frost reference --search; a call before a page before a field. At most 4 KB: a last line says how many more match. Changes nothing.",
    trust: Trust::Read,
    read_only: true,
    params: &[field("words", Kind::Text, "Words to find, separated by spaces. Empty text returns no matches.")],
    result: &[field("text", Kind::Text, "Ranked entries, one line each: NAME [PAGE] and its one sentence. At most 4 KB.")],
    run: |_, args| Ok(json!({"text": crate::reference::search(args.text("words"))})),
};

pub(super) const TOOLS_MORE: Command = Command {
    name: "tools.more",
    summary: "Use when a task needs tools beyond the core set an MCP client lists first: names a group of tools and lists them from now on.",
    about: "An MCP client is listed the core of the loop at first (reference, game.info, game.check, game.step, game.seek, game.try, input.set, world.query, world.get, world.series, frame.capture, change.prove, change.test, blame.value, copy.make, copy.land, profile.steps and this): about a quarter of every tool's description. This names a group, the part of a command's name before its dot (world, game, copy, frame, blame, debug, net, session, project, profile, ...; setup for a command with no dot), or all, and from then on the connection's tool list has it too; the server tells the client the list changed. Any tool can be called whether listed or not. `frost mcp --tools all` lists every tool from the start. Over the protocol it lists the group's commands and changes nothing.",
    trust: Trust::Read,
    read_only: true,
    params: &[field("group", Kind::Text, "The group: a command name's part before its dot (debug, net, copy, frame, ...), or all.")],
    result: &[
        field("group", Kind::Text, "The group opened."),
        field("tools", Kind::Texts, "Its tools, as MCP names them."),
        field("groups", Kind::Record, "Every group, with how many tools it has."),
    ],
    run: |_, args| crate::tools::more(args.text("group")),
};

fn read(_: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let bad = |reason: String| RemoteError::BadParams { command: "reference.read".into(), problem: reason };
    let all = match args.get("all") {
        None | Some(Value::Bool(false)) => false,
        Some(Value::Bool(true)) => true,
        _ => return Err(bad("all must be true or false.".into())),
    };
    let name = args.text("name");
    let text = if all {
        if args.get("name").is_some() {
            return Err(bad("Give all or name, not both.".into()));
        }
        crate::reference::all()
    } else if args.get("name").is_none() {
        crate::reference::core()
    } else {
        crate::reference::read(name).ok_or_else(|| bad(format!("No reference entry `{name}`. Use reference.search with words or reference.read with no name for the index.")))?
    };
    Ok(json!({"text": text}))
}
