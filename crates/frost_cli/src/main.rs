//! The `frost` command. Phase 0 implements `frost budgets`, `frost run --headless`, `frost dev`,
//! `frost serve`, `frost mcp`, `frost dap` and `frost protocol`; the other verbs in `AGENTS.md` are the
//! contract still to build. Loading, stepping and serving a game live in `frost_remote`, and
//! the window in `frost_platform`; this crate reads arguments, writes files, and in `dev.rs`
//! puts the two together.

mod accepted;
mod add;
mod bench;
mod blame;
mod budgets;
mod change_values;
mod changes;
mod check;
mod cook;
mod costs;
mod credits;
mod dap;
mod dev;
mod devices;
mod differs;
mod doctor;
mod engine_source;
mod environment;
mod export;
mod exported;
mod face;
mod film;
mod fusion;
mod golden;
mod help;
mod join;
mod landing;
mod models;
mod netrun;
mod new;
mod next;
mod over;
mod pack;
mod parts;
mod pictures;
mod play;
mod players;
mod profile;
mod profile_verdict;
mod projects;
mod proof;
mod recordings;
mod reference;
mod restore;
mod run;
mod says;
mod schema;
mod serve;
mod shots;
mod sim;
mod skills;
mod test;
mod types;
mod unit_tests;
mod update;
mod web_dev;
mod web_socket;
mod worked;

use std::process::ExitCode;

use help::{help_of, verb_meant, HELP, SHORT_HELP};

/// The commit of the engine this `frost` was built from: 12 hex digits, with `+` after
/// them when the source had changes that were not committed, or `unknown`.
pub(crate) const COMMIT: &str = env!("FROST_COMMIT");

/// What this `frost` was built with beyond the plain download, each as `+NAME` after
/// `frost --version`'s line (`+csharp+dotnet`), so a script can tell the builds apart.
/// Empty for the plain build.
pub(crate) fn built_with() -> String {
    let features = [
        (cfg!(feature = "csharp"), "csharp"),
        (cfg!(feature = "dotnet"), "dotnet"),
        (!cfg!(feature = "devices"), "nodevices"),
    ];
    features.iter().filter(|(on, _)| *on).map(|(_, name)| format!(" +{name}")).collect::<Vec<_>>().join("")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // A plain frost with the part `csharp` gives the command to that part's frost.
    if let Some(status) = parts::hand_over(&args) {
        return status;
    }
    // The protocol's change.test is the same test as `frost test --says`.
    frost_remote::serve_change_test(says::over_protocol);
    // The protocol's doctor is the same checks as `frost doctor --json`.
    frost_remote::serve_doctor(doctor::over_protocol);
    if let Err(message) = environment::read() {
        eprintln!("frost: {message}");
        return ExitCode::from(2);
    }
    // `frost VERB --help` (or `-h`) anywhere in a command's arguments, and `frost help VERB`,
    // print what the command takes and exit 0: how a tool asks an engine whether it has
    // a command. A word that is no command is not one either way.
    let asked = |arg: &String| arg == "--help" || arg == "-h";
    let topic = match args.as_slice() {
        [help, verb, ..] if help == "help" => Some(verb.as_str()),
        [verb, rest @ ..] if !verb.starts_with('-') && verb != "help" && rest.iter().any(asked) => {
            Some(verb.as_str())
        }
        _ => None,
    };
    if let Some(verb) = topic {
        return match help_of(verb) {
            Some(help) => {
                println!("{help}");
                ExitCode::SUCCESS
            }
            None => {
                eprintln!(
                    "frost: unknown command \"{verb}\".{} Run `frost --help` for the list.",
                    verb_meant(verb)
                );
                ExitCode::from(2)
            }
        };
    }
    cook::read_pictures_through_the_cache();
    let status = match args.first().map(String::as_str) {
        Some("budgets") => {
            let folder_after = |flag: &str| {
                let at = args.iter().position(|arg| arg == flag)?;
                args.get(at + 1).map(std::path::PathBuf::from)
            };
            let scripted = (folder_after("--scripted-native"), folder_after("--scripted-web"));
            match budgets::run(
                folder_after("--root"),
                folder_after("--native"),
                folder_after("--web"),
                scripted,
                folder_after("--csharp-web"),
            ) {
                Ok(true) => ExitCode::SUCCESS,
                Ok(false) => ExitCode::FAILURE,
                Err(message) => {
                    eprintln!("frost budgets: {message}");
                    ExitCode::from(2)
                }
            }
        }
        Some("run") if args.iter().any(|arg| arg == "--host" || arg == "--join") => {
            match netrun::run(&args[1..]) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("frost run: {error}");
                    ExitCode::from(2)
                }
            }
        }
        Some("run") => match run::parse(&args[1..]).and_then(|options| run::run(&options)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("frost run: {error}");
                ExitCode::from(2)
            }
        },
        Some(verb @ ("prove" | "optimize" | "land" | "review")) => match golden::run(verb, &args[1..]) {
            Ok(code) => ExitCode::from(code),
            Err(error) => {
                eprintln!("frost {verb}: {error}");
                ExitCode::from(2)
            }
        },
        Some("profile") => match profile::profile(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("frost profile: {error}");
                ExitCode::from(2)
            }
        },
        Some("doctor") => match doctor::doctor(&args[1..]) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::FAILURE,
            Err(error) => {
                eprintln!("frost doctor: {error}");
                ExitCode::from(2)
            }
        },
        Some(verb @ ("check" | "test" | "bench" | "sim" | "cook" | "projects" | "store")) => {
            let passed = match verb {
                "check" => check::check(&args[1..]),
                "store" => export::store(&args[1..]),
                "projects" => projects::projects(&args[1..]),
                "cook" => cook::cook(&args[1..]),
                "test" => test::test(&args[1..]),
                "sim" => sim::sim(&args[1..]),
                _ => bench::bench(&args[1..]),
            };
            match passed {
                Ok(true) => ExitCode::SUCCESS,
                Ok(false) => ExitCode::FAILURE,
                Err(error) => {
                    eprintln!("frost {verb}: {error}");
                    ExitCode::from(2)
                }
            }
        }
        Some(verb @ ("install" | "remove"))
            if verb == "install" || args.get(1).is_some_and(|name| parts::named(name).is_some()) =>
        {
            let done = match verb {
                "install" => parts::install(&args[1..]),
                _ => parts::remove(&args[1..]),
            };
            match done {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("frost {verb}: {error}");
                    ExitCode::from(2)
                }
            }
        }
        Some("update") => match update::update(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("frost update: {error}");
                ExitCode::from(2)
            }
        },
        Some("film") => match film::film(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("frost film: {error}");
                ExitCode::from(2)
            }
        },
        Some("pack") => match pack::pack(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("frost pack: {error}");
                ExitCode::from(2)
            }
        },
        Some(
            verb @ ("dev" | "play" | "export" | "serve" | "mcp" | "dap" | "protocol" | "new" | "reference"
            | "schema" | "skills" | "blame" | "add" | "remove" | "devices" | "fusion"),
        ) => {
            let done = match verb {
                "dev" => dev::dev(&args[1..]),
                "devices" => devices::devices(&args[1..]),
                "play" => play::play(&args[1..]),
                "export" => export::export(&args[1..]),
                "fusion" => fusion::fusion(&args[1..]),
                "serve" => serve::serve(&args[1..]),
                "mcp" => serve::mcp(&args[1..]),
                "dap" => dap::dap(&args[1..]),
                "new" => new::new(&args[1..]),
                "add" => add::add(&args[1..]),
                "remove" => add::remove(&args[1..]),
                "reference" => reference::reference(&args[1..]),
                "schema" => schema::schema(&args[1..]),
                "skills" => skills::skills(&args[1..]),
                "blame" => blame::blame(&args[1..]),
                _ => serve::protocol(&args[1..]),
            };
            match done {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("frost {verb}: {error}");
                    ExitCode::from(2)
                }
            }
        }
        #[cfg(feature = "relay")]
        Some("relay") => match frost_remote::relay(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("frost relay: {error}");
                ExitCode::from(2)
            }
        },
        #[cfg(not(feature = "relay"))]
        Some("relay") => {
            eprintln!(
                "frost relay: this frost is built without the relay: `cargo build --release -p frost_cli --features relay` makes one that has it."
            );
            ExitCode::from(2)
        }
        Some("changes") => match changes::changes(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("frost changes: {error}");
                ExitCode::from(2)
            }
        },
        Some("--version") => {
            // The source number is what the players beside a downloaded `frost` carry.
            println!(
                "frost {} (commit {COMMIT}, source {}){}",
                changes::engine(),
                env!("FROST_SOURCE"),
                built_with()
            );
            ExitCode::SUCCESS
        }
        Some("--help" | "-h" | "help") if args.iter().any(|arg| arg == "--all") => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        Some("--help" | "-h" | "help") | None => {
            println!("{SHORT_HELP}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!(
                "frost: unknown command \"{other}\".{} Run `frost --help` for the list.",
                verb_meant(other)
            );
            ExitCode::from(2)
        }
    };
    if status == ExitCode::SUCCESS {
        next::print(&args);
    }
    status
}
