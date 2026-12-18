//! `frost serve`, `frost mcp` and `frost protocol`: the game as a server, and the list of what
//! it answers. Everything they do is in `frost_remote`; this file reads the arguments.

use std::path::{Path, PathBuf};

use frost_remote::{Dialect, Listener, Server, Session, Trust};

use crate::run::RunError;

const SERVE_USAGE: &str =
    "Usage: frost serve GAME.toml [--port N [--stdio]] [--join-file PATH [--read-join-file PATH]] [--saves DIR] [--progress] [--fusion]";
const MCP_USAGE: &str = "Usage: frost mcp GAME.toml [--saves DIR] [--tools core|all] | frost mcp (--join-file PATH | --join 127.0.0.1:PORT --token-file PATH) [--who NAME] [--tag TAG] [--mode plan|ask|trial|free] [--tools core|all]";
const PROTOCOL_USAGE: &str = "Usage: frost protocol [COMMAND]";

/// What a command line asks for: the one game, the port when `--port` is allowed and
/// given, and the folder its saves are kept in when `--saves` names one.
type Asked = (PathBuf, Option<u16>, Option<PathBuf>);

fn parse(args: &[String], usage: &'static str, takes_port: bool) -> Result<Asked, RunError> {
    let wrong = |problem: String| RunError::Usage(problem, usage);
    let (mut game, mut port, mut saves) = (None, None, None);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--port" if takes_port => {
                let text =
                    rest.next().ok_or_else(|| wrong("`--port` needs a port number after it.".into()))?;
                port = Some(text.parse::<u16>().map_err(|_| {
                    wrong(format!(
                        "`--port {text}` is not a port. Write a number from 0 to 65535; 0 picks a free one."
                    ))
                })?);
            }
            "--saves" => {
                let folder =
                    rest.next().ok_or_else(|| wrong("`--saves` needs a folder name after it.".into()))?;
                saves = Some(PathBuf::from(folder));
            }
            flag if flag.starts_with("--") => return Err(wrong(format!("`{flag}` is not an option here."))),
            path if game.is_none() => game = Some(PathBuf::from(path)),
            extra => return Err(wrong(format!("`{extra}` is a second game. One game is served at a time."))),
        }
    }
    let game = game.ok_or_else(|| wrong("which game? Add the path of a project file or a scene.".into()))?;
    Ok((game, port, saves))
}

/// Loads the game and serves it. In this version whoever connects is granted every trust
/// class, which is safe only because nothing listens beyond this machine.
///
/// With a folder in `saves` the game's saves are read from it and written to it, as
/// `frost run --saves` does: a `game.reset` is then one more launch of what the folder
/// holds, so a client can close a game and come back to it. Without one the saves end
/// with the session.
fn server(game: &Path, dialect: Dialect, saves: Option<PathBuf>, progress: bool) -> Result<Server, RunError> {
    let place = |_: Option<&str>, _| saves.map(frost_platform::SavePlace::folder);
    let loaded = match progress {
        true => {
            let tty = std::io::IsTerminal::is_terminal(&std::io::stderr());
            let loaded =
                frost_remote::watching(move |told| tell(told, tty), || Session::load_keeping(game, place));
            if tty {
                eprintln!();
            }
            if loaded.is_ok() {
                println!("{}", serde_json::json!({ "event": "game.started" }));
            }
            loaded
        }
        false => Session::load_keeping(game, place),
    };
    match loaded {
        Ok(session) => Ok(Server::new(session, dialect, Trust::Trusted).taking_in().warming()),
        // A program that started this one reads why from the last line of standard
        // error: everything a check finds, as `game.check` would return it.
        Err(error) => {
            let report =
                frost_remote::check_report(&Session::check(game).0, game.parent().unwrap_or(Path::new("")));
            Err(RunError::Refused { error: Box::new(error), report })
        }
    }
}

/// `frost serve --progress`: one file of the load done, as a line of JSON on standard
/// output (before any answer of the protocol there), and on a terminal's standard error
/// as one line written over in place.
fn tell(told: &frost_remote::Progress, tty: bool) {
    let frost_remote::Progress { phase, done, total, file } = told;
    let event = serde_json::json!({
        "event": "game.starting", "phase": phase, "done": done, "total": total, "file": file,
    });
    println!("{event}");
    if tty {
        eprint!("\r\x1b[2Kloading {phase} {done}/{total} {file}");
    }
}

/// A copy of the game whose C# that Fusion compiles runs as Fusion's machine code, as a
/// desktop export with `[csharp] fusion = "native"` runs it (`frost_remote::fused_copy`: the
/// copy the engine's oracle holds to .NET), and the folder that holds it, removed when it
/// is dropped. A test's parity mode serves one beside the game itself and holds the two
/// equal at every step (docs/guide/guides/csharp-testing.md).
#[cfg(feature = "dotnet")]
fn fused(game: &Path) -> Result<(PathBuf, Removed), RunError> {
    use frost_script::fusion_machine::{Machine, Target};
    let refused = |why: String| RunError::Says(frost_platform::slashed(game), why);
    let session = Session::load(game)?;
    let module = session.fusion_mixed()?;
    let machine = Machine::find(Target::Desktop, crate::players::beside("fusion")).map_err(refused)?;
    let name = game.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy().into_owned();
    let base = std::env::var_os("FROST_CACHE").map_or_else(std::env::temp_dir, PathBuf::from);
    let folder = base.join("frost-fused").join(format!("{name}-{}", std::process::id()));
    let copy = frost_remote::fused_copy(game, &folder, &module, &machine).map_err(refused)?;
    Ok((copy, Removed(folder)))
}

#[cfg(not(feature = "dotnet"))]
fn fused(game: &Path) -> Result<(PathBuf, Removed), RunError> {
    Err(RunError::Says(
        frost_platform::slashed(game),
        "`--fusion` needs `frost` with C# (the download whose name ends in `-csharp`).".to_owned(),
    ))
}

/// A folder removed when this is dropped.
struct Removed(PathBuf);

impl Drop for Removed {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `frost serve`: the protocol on standard streams, or on a local port.
pub(crate) fn serve(args: &[String]) -> Result<(), RunError> {
    // `--progress`: the load told as it goes, before the protocol starts.
    let progress = args.iter().any(|arg| arg == "--progress");
    let args: Vec<String> = args.iter().filter(|arg| *arg != "--progress").cloned().collect();
    // `--stdio` beside `--port`: both at once. Alone it is what is done anyway.
    let mut streams = args.iter().any(|arg| arg == "--stdio");
    let mut args: Vec<String> = args.iter().filter(|arg| *arg != "--stdio").cloned().collect();
    // `--join-file PATH`: the port and its token are written there for agents to join;
    // `--read-join-file PATH`, the same with the read-only token, for one that plans.
    let mut file_after = |flag: &str, what: &str| -> Result<Option<PathBuf>, RunError> {
        let Some(at) = args.iter().position(|arg| arg == flag) else { return Ok(None) };
        let file = args
            .get(at + 1)
            .cloned()
            .ok_or_else(|| RunError::Usage(format!("`{flag}` needs a file after it: {what}"), SERVE_USAGE))?;
        args.drain(at..at + 2);
        Ok(Some(PathBuf::from(file)))
    };
    let join_file = file_after(
        "--join-file",
        "where the address and token are written for `frost mcp --join-file` to read.",
    )?;
    let read_file = file_after(
        "--read-join-file",
        "where the address and the read-only token are written, for an agent that plans.",
    )?;
    if read_file.is_some() && join_file.is_none() {
        return Err(RunError::Usage(
            "`--read-join-file` goes with `--join-file`: the session the editor serves on its streams."
                .into(),
            SERVE_USAGE,
        ));
    }
    // `--fusion`: the game with its C# that Fusion compiles as Fusion's machine code.
    let fusion = args.iter().any(|arg| arg == "--fusion");
    args.retain(|arg| arg != "--fusion");
    let (game, mut port, saves) = parse(&args, SERVE_USAGE, true)?;
    let fused = match fusion {
        true => Some(fused(&game)?),
        false => None,
    };
    let game = fused.as_ref().map_or(game, |(copy, _)| copy.clone());
    if join_file.is_some() {
        // A session agents join is the one on these streams: the editor's.
        streams = true;
        port = port.or(Some(0));
    }
    let mut server = server(&game, Dialect::Protocol, saves, progress)?;
    let broke = |error: std::io::Error| RunError::Connection(error.to_string());
    let Some(port) = port else {
        return server.serve_stdio().map_err(broke);
    };
    let listener = Listener::bind(port)?;
    if streams {
        // Standard output is the protocol's, so the address goes to standard error.
        let address = format!("127.0.0.1:{}", listener.port().map_err(broke)?);
        // The file is there before the line says the session listens.
        let mut written = Vec::new();
        let tokens = (listener.token().to_owned(), listener.read_token().to_owned());
        for (file, read_only) in [(&join_file, false), (&read_file, true)] {
            if let Some(file) = file {
                let text = write_join_file(file, &address, &tokens, read_only, &game)?;
                written.push((file.clone(), text));
            }
        }
        // A hand's own join file (`session.token`) goes beside the session's, saying the
        // same of the session and that hand's token in place of the session's.
        if let Some((file, text)) = written.first().filter(|_| join_file.is_some()) {
            let mut said: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
            if let Some(said) = said.as_object_mut() {
                said.retain(|key, _| !matches!(key.as_str(), "token" | "read_token"));
            }
            server.hand_files(file, &said);
        }
        // As it always was: a program reads the token from the end of this line. The
        // read-only token is in the join files.
        eprintln!("listening on {address} token {}", tokens.0);
        let served = server.serve_stdio_beside(listener).map_err(broke);
        // Gone with the session, unless another session has written it since.
        for (file, text) in written {
            if std::fs::read(&file).is_ok_and(|now| now == text.as_bytes()) {
                let _ = std::fs::remove_file(file);
            }
        }
        return served;
    }
    // A client sends the token as its first line: see `frost_remote::Listener`.
    println!("listening on 127.0.0.1:{} token {}", listener.port().map_err(broke)?, listener.token());
    loop {
        // One client at a time. A client that drops its connection ends only its own visit.
        if let Err(error) = listener.serve_next(&mut server) {
            eprintln!("frost serve: {}", broke(error));
        }
    }
}

/// What `frost mcp --join` was given: the address, the token's file, who the agent is when
/// the command line says, the editor's tag and its mode for the agent.
type Join = (crate::join::Session, Option<String>, Option<String>, Option<String>);

/// Reads `--join ADDRESS --token-file PATH [--who NAME] [--tag TAG] [--mode MODE]`;
/// `None` without `--join`.
fn parse_join(args: &[String]) -> Result<Option<Join>, RunError> {
    if !args.iter().any(|arg| arg == "--join" || arg == "--join-file") {
        return Ok(None);
    }
    let wrong = |problem: String| RunError::Usage(problem, MCP_USAGE);
    let (mut address, mut token, mut who, mut tag, mut file) = (None, None, None, None, None);
    let mut mode = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value =
            |what: &str| rest.next().cloned().ok_or_else(|| wrong(format!("`{arg}` needs {what} after it.")));
        match arg.as_str() {
            "--join" => address = Some(value("the address the session printed, 127.0.0.1:PORT")?),
            "--join-file" => file = Some(PathBuf::from(value("the file `frost serve --join-file` writes")?)),
            "--token-file" => token = Some(PathBuf::from(value("the file that holds the session's token")?)),
            "--who" => who = Some(value("the agent's name")?),
            "--tag" => tag = Some(value("the editor's name for the agent's task")?),
            "--mode" => {
                let said = value("the agent's mode: plan, ask, trial or free")?;
                if !["plan", "ask", "trial", "free"].contains(&said.as_str()) {
                    return Err(wrong(format!("`--mode {said}` is not a mode: plan, ask, trial or free.")));
                }
                mode = Some(said);
            }
            other => {
                return Err(wrong(format!(
                    "`{other}` does not go with `--join`: a joined session's game is the one it plays."
                )))
            }
        }
    }
    let session = match (file, address) {
        (Some(_), Some(_)) => {
            return Err(wrong(
                "`--join-file` and `--join` are two ways to say one session: give one of them.".into(),
            ))
        }
        (Some(file), None) => crate::join::Session::File(file),
        (None, address) => {
            let token_file = token.ok_or_else(|| {
                wrong("`--join` needs `--token-file PATH`: the session's token, kept in a file so that it is never on a command line.".into())
            })?;
            crate::join::Session::At { address: address.unwrap_or_default(), token_file }
        }
    };
    Ok(Some((session, who, tag, mode)))
}

/// Writes the file `frost mcp --join-file` reads, whole and for this user alone: where the
/// session listens, its token, the game and the engine. Returns what was written. The
/// file `read_only` holds only the read-only token, as its `token`; the other has both.
fn write_join_file(
    file: &Path,
    address: &str,
    (token, read_token): &(String, String),
    read_only: bool,
    game: &Path,
) -> Result<String, RunError> {
    let game = std::fs::canonicalize(game).unwrap_or_else(|_| game.to_owned());
    let (token, read_token) = if read_only { (read_token, None) } else { (token, Some(read_token)) };
    let mut said = serde_json::json!({
        "address": address,
        "token": token,
        "game": frost_platform::slashed(&game),
        "engine": crate::changes::engine(),
        "pid": std::process::id(),
        "read_only": read_only,
    });
    if let Some(read_token) = read_token {
        said["read_token"] = serde_json::json!(read_token);
    }
    let text = said.to_string() + "\n";
    frost_platform::write_private(file, text.as_bytes())
        .map_err(|error| RunError::Write { path: file.to_owned(), reason: error.to_string() })?;
    Ok(text)
}

/// `frost mcp`: the Model Context Protocol on standard streams, for a game of its own or,
/// with `--join`, for the game a running session plays.
pub(crate) fn mcp(args: &[String]) -> Result<(), RunError> {
    // `--tools all` lists every tool to the client from the start; `core` (the default)
    // the loop's, with `tools_more` for the rest.
    let mut args = args.to_vec();
    if let Some(at) = args.iter().position(|arg| arg == "--tools") {
        match args.get(at + 1).map(String::as_str) {
            Some("all") => frost_remote::list_every_tool(),
            Some("core") => {}
            _ => {
                return Err(RunError::Usage(
                    "`--tools` is followed by core (the default) or all.".into(),
                    MCP_USAGE,
                ))
            }
        }
        args.drain(at..at + 2);
    }
    let args = args.as_slice();
    if let Some((session, who, tag, mode)) = parse_join(args)? {
        return crate::join::join(&session, who.as_deref(), tag, mode);
    }
    let (game, _, saves) = parse(args, MCP_USAGE, false)?;
    server(&game, Dialect::Mcp, saves, false)?
        .serve_stdio()
        .map_err(|error| RunError::Connection(error.to_string()))
}

/// `frost protocol`: the catalogue as text. With no argument, exactly `protocol.snap`.
pub(crate) fn protocol(args: &[String]) -> Result<(), RunError> {
    match args {
        [] => print!("{}", frost_remote::listing()),
        [name] => {
            let command = frost_remote::find(name).ok_or_else(|| {
                RunError::Usage(
                    format!(
                        "there is no command named `{name}`.{} Run `frost protocol` for the list.",
                        frost_core::meant::did_you_mean(
                            name,
                            frost_remote::CATALOGUE.iter().map(|command| command.name)
                        )
                    ),
                    PROTOCOL_USAGE,
                )
            })?;
            print!("{}", frost_remote::describe(command));
        }
        _ => {
            return Err(RunError::Usage(
                "`frost protocol` takes one command name at most.".into(),
                PROTOCOL_USAGE,
            ))
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn serve_takes_one_game_and_an_optional_port() {
        assert_eq!(parse(&args("game.toml"), SERVE_USAGE, true).unwrap(), ("game.toml".into(), None, None));
        assert_eq!(
            parse(&args("--port 0 game.toml"), SERVE_USAGE, true).unwrap(),
            ("game.toml".into(), Some(0), None)
        );
        assert_eq!(
            parse(&args("game.toml --saves kept"), MCP_USAGE, false).unwrap(),
            ("game.toml".into(), None, Some("kept".into()))
        );
        let cases = [
            ("", true, "which game?"),
            ("a.toml b.toml", true, "`b.toml` is a second game"),
            ("a.toml --port", true, "`--port` needs a port number"),
            ("a.toml --port 70000", true, "`--port 70000` is not a port"),
            ("a.toml --saves", true, "`--saves` needs a folder name"),
            ("a.toml --host 0.0.0.0", true, "`--host` is not an option"),
            ("a.toml --port 7000", false, "`--port` is not an option"),
        ];
        let Some((crate::join::Session::At { address, token_file }, who, None, mode)) =
            parse_join(&args("--join 127.0.0.1:4100 --token-file t --who Claude --mode plan")).unwrap()
        else {
            panic!("an address and a token file")
        };
        assert_eq!(
            (address.as_str(), token_file, who.as_deref()),
            ("127.0.0.1:4100", PathBuf::from("t"), Some("Claude"))
        );
        assert_eq!(mode.as_deref(), Some("plan"));
        let Some((crate::join::Session::File(file), None, None, None)) =
            parse_join(&args("--join-file s.json")).unwrap()
        else {
            panic!("a join file")
        };
        assert_eq!(file, PathBuf::from("s.json"));
        assert!(parse_join(&args("game.toml")).unwrap().is_none());
        let both = parse_join(&args("--join-file s.json --join 127.0.0.1:1")).err().unwrap().to_string();
        assert!(both.contains("two ways to say one session"), "{both}");
        for (line, says) in [
            ("--join 127.0.0.1:4100", "needs `--token-file PATH`"),
            ("--join 127.0.0.1:4100 --token-file", "`--token-file` needs the file"),
            ("--join 127.0.0.1:4100 --token-file t game.toml", "`game.toml` does not go with `--join`"),
        ] {
            let message = parse_join(&args(line)).unwrap_err().to_string();
            assert!(message.starts_with("E0501: ") && message.contains(says), "{line}: {message}");
        }
        for (line, takes_port, says) in cases {
            let message = parse(&args(line), SERVE_USAGE, takes_port).unwrap_err().to_string();
            assert!(message.starts_with("E0501: ") && message.contains(says), "{line}: {message}");
            assert!(message.ends_with(SERVE_USAGE), "{message}");
        }
    }
}
