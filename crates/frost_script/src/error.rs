//! Script errors. Each has a stable code, names the script and line, and says what to try.

use std::fmt;

use frost_core::Entity;

#[cfg(feature = "luau")]
mod luau;

/// Where a C# library of the project failed to compile, and why: see
/// [`ScriptError::CsharpLibrary`].
#[cfg(feature = "csharp")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryError {
    /// The library, as the project names it.
    pub library: String,
    /// The 1-based line of the library, when known.
    pub line: Option<usize>,
    /// The column on that line, from 1.
    pub column: Option<u32>,
    /// What the compiler said, with its own code.
    pub message: String,
}

/// The most errors of one compile that are said: a first mistake often makes dozens.
#[cfg(feature = "dotnet")]
pub(crate) const MOST_ERRORS: usize = 10;

/// Why a script could not be loaded, reloaded or stepped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptError {
    /// The source is not valid Luau, so nothing was run.
    Syntax {
        /// The script's name.
        script: String,
        /// The 1-based line of the problem, when known.
        line: Option<usize>,
        /// What the compiler expected, in its own words.
        message: String,
    },
    /// The script raised an error while it ran.
    Runtime {
        /// The script's name.
        script: String,
        /// The 1-based line that was running, when known.
        line: Option<usize>,
        /// What went wrong.
        message: String,
        /// The entity the script last read, wrote or removed before it failed, with its
        /// name when it has one: most often the one the failing code was about. `None`
        /// when the run had touched none. Boxed to keep the error small.
        entity: Option<Box<(Entity, Option<String>)>>,
        /// Where on the line it failed, and for a nil that was indexed or called, the name
        /// that was nil (see [`crate::fault`]). `None` when the line's text is not known.
        fault: Option<Box<crate::Fault>>,
        /// The C# library of the project the line is in, as the project names it, when the
        /// error was raised there and not in the script's own file. Boxed to keep
        /// the error small.
        library: Option<Box<String>>,
    },
    /// `load` was given a name that is already loaded.
    AlreadyLoaded {
        /// The script's name.
        script: String,
    },
    /// `reload` was given a name that was never loaded.
    NotLoaded {
        /// The script's name.
        script: String,
    },
    /// The script ran longer than one step allows, most often a loop that never ends.
    /// It was stopped; the host can still be used.
    StepBudget {
        /// The script's name.
        script: String,
        /// How many loop turns and function calls one run of a script may make.
        budget: u64,
    },
    /// The scripts asked for more memory than the host allows. The allocation was
    /// refused; the host can still be used.
    Memory {
        /// The name of the script that was running.
        script: String,
        /// The most memory all scripts may hold together, in bytes.
        limit: usize,
    },
    /// The script's `state` holds something that cannot be stored with the world.
    State {
        /// The script's name.
        script: String,
        /// Where the value is, as the script names it: `state.foes[2].ai`.
        path: String,
        /// What is wrong with it.
        problem: String,
    },
    /// The source did not compile (it is not valid C#, or the engine's own rules for a
    /// script refuse it), or it has no step the engine can call, so nothing was loaded.
    #[cfg(feature = "csharp")]
    Csharp {
        /// The script's name.
        script: String,
        /// The 1-based line of the problem, when known.
        line: Option<usize>,
        /// The column of the problem on its line, from 1, as the compiler counts it.
        column: Option<u32>,
        /// What the compiler said, with its own code. Its words are always English, whatever
        /// language the machine speaks: the same error is the same text everywhere.
        message: String,
    },
    /// A C# library of the project did not compile with a script: the error is the
    /// library's, at its own line.
    #[cfg(feature = "csharp")]
    CsharpLibrary {
        /// The script it was compiled with.
        script: String,
        /// Where in the library, and what: boxed to keep the error small.
        error: Box<LibraryError>,
    },
    /// One compile of a script with the project's libraries found several errors: each is
    /// said at its own file and line ([`ScriptError::each`]), in the same order every run.
    /// The error's own file, line and column are the first's.
    #[cfg(feature = "csharp")]
    CsharpSeveral {
        /// The first: one in the script's own file when it has any.
        first: Box<ScriptError>,
        /// The others, each a [`ScriptError::Csharp`] or a [`ScriptError::CsharpLibrary`].
        also: Vec<ScriptError>,
        /// How many more the compiler found that are not among them.
        unshown: usize,
    },
    /// Compiling a game's C# ahead of time needs a package that the .NET SDK has not beside
    /// it, and fetching it was not allowed.
    #[cfg(feature = "csharp")]
    Fetch {
        /// The script it was compiling.
        script: String,
        /// The package's name.
        package: String,
        /// Its version.
        version: String,
    },
    /// Publishing a game's C# for the web needs packages of .NET's that neither `frost` nor
    /// the .NET SDK has, and fetching them was not allowed.
    #[cfg(feature = "csharp")]
    FetchWeb {
        /// The first script of the game.
        script: String,
        /// Each package with its version, as the restore named them.
        packages: Vec<String>,
    },
    /// C# cannot be compiled or run on this machine as it is.
    #[cfg(feature = "csharp")]
    Dotnet {
        /// The script's name.
        script: String,
        /// What is missing, and what to do about it.
        message: String,
    },
}

impl ScriptError {
    /// A stable code for tools and agents. Codes are never reused.
    pub fn code(&self) -> &'static str {
        match self {
            ScriptError::Syntax { .. } => "E0301",
            ScriptError::Runtime { .. } => "E0302",
            ScriptError::AlreadyLoaded { .. } => "E0303",
            ScriptError::NotLoaded { .. } => "E0304",
            ScriptError::StepBudget { .. } => "E0305",
            ScriptError::Memory { .. } => "E0306",
            ScriptError::State { .. } => "E0307",
            #[cfg(feature = "csharp")]
            ScriptError::Csharp { .. }
            | ScriptError::CsharpLibrary { .. }
            | ScriptError::CsharpSeveral { .. } => "E0309",
            #[cfg(feature = "csharp")]
            ScriptError::Dotnet { .. } => "E0310",
            #[cfg(feature = "csharp")]
            ScriptError::Fetch { .. } | ScriptError::FetchWeb { .. } => "E0311",
        }
    }

    /// The entity a failing script had last touched, and its name: see
    /// [`ScriptError::Runtime`].
    pub fn entity(&self) -> Option<(Entity, Option<&str>)> {
        match self {
            ScriptError::Runtime { entity: Some(touched), .. } => Some((touched.0, touched.1.as_deref())),
            _ => None,
        }
    }

    /// Where on its line a script failed, and what was nil: see [`ScriptError::Runtime`].
    pub fn fault(&self) -> Option<&crate::Fault> {
        match self {
            ScriptError::Runtime { fault, .. } => fault.as_deref(),
            _ => None,
        }
    }

    /// The column on its line the error points at, from 1, when known: where a script
    /// failed ([`ScriptError::fault`]), or where the compiler found a C# script wrong.
    pub fn column(&self) -> Option<u32> {
        match self {
            ScriptError::Runtime { fault: Some(fault), .. } => Some(fault.column),
            #[cfg(feature = "csharp")]
            ScriptError::Csharp { column, .. } => *column,
            #[cfg(feature = "csharp")]
            ScriptError::CsharpLibrary { error, .. } => error.column,
            #[cfg(feature = "csharp")]
            ScriptError::CsharpSeveral { first, .. } => first.column(),
            _ => None,
        }
    }

    /// Each error this one is: itself, or every error one compile found, the first first.
    /// A tool lists them one by one, each with its own file and line.
    pub fn each(&self) -> Vec<&ScriptError> {
        match self {
            #[cfg(feature = "csharp")]
            ScriptError::CsharpSeveral { first, also, .. } => std::iter::once(&**first).chain(also).collect(),
            _ => vec![self],
        }
    }

    /// The name of the script the error belongs to.
    pub fn script(&self) -> &str {
        match self {
            ScriptError::Syntax { script, .. }
            | ScriptError::Runtime { script, .. }
            | ScriptError::AlreadyLoaded { script }
            | ScriptError::NotLoaded { script }
            | ScriptError::StepBudget { script, .. }
            | ScriptError::Memory { script, .. }
            | ScriptError::State { script, .. } => script,
            #[cfg(feature = "csharp")]
            ScriptError::Csharp { script, .. }
            | ScriptError::CsharpLibrary { script, .. }
            | ScriptError::Dotnet { script, .. }
            | ScriptError::Fetch { script, .. }
            | ScriptError::FetchWeb { script, .. } => script,
            #[cfg(feature = "csharp")]
            ScriptError::CsharpSeveral { first, .. } => first.script(),
        }
    }

    /// The file the error is in, as the project names it: the script's, or, for an error
    /// in a C# library, the library's.
    pub fn file(&self) -> &str {
        match self {
            #[cfg(feature = "csharp")]
            ScriptError::CsharpLibrary { error, .. } => &error.library,
            ScriptError::Runtime { library: Some(library), .. } => library,
            #[cfg(feature = "csharp")]
            ScriptError::CsharpSeveral { first, .. } => first.file(),
            _ => self.script(),
        }
    }

    /// The 1-based line the error points at, when known: of [`ScriptError::file`].
    pub fn line(&self) -> Option<usize> {
        match self {
            ScriptError::Syntax { line, .. } | ScriptError::Runtime { line, .. } => *line,
            ScriptError::AlreadyLoaded { .. }
            | ScriptError::NotLoaded { .. }
            | ScriptError::StepBudget { .. }
            | ScriptError::Memory { .. }
            | ScriptError::State { .. } => None,
            #[cfg(feature = "csharp")]
            ScriptError::Csharp { line, .. } => *line,
            #[cfg(feature = "csharp")]
            ScriptError::CsharpLibrary { error, .. } => error.line,
            #[cfg(feature = "csharp")]
            ScriptError::Dotnet { .. } | ScriptError::Fetch { .. } | ScriptError::FetchWeb { .. } => None,
            #[cfg(feature = "csharp")]
            ScriptError::CsharpSeveral { first, .. } => first.line(),
        }
    }
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The first as it is said alone, then where each of the others is and what it says.
        #[cfg(feature = "csharp")]
        if let ScriptError::CsharpSeveral { first, also, unshown } = self {
            let count = also.len() + unshown;
            write!(
                f,
                "{first} The same compile found {count} more error{}:",
                if count == 1 { "" } else { "s" }
            )?;
            for (at, other) in also.iter().enumerate() {
                let line = other.line().map_or_else(String::new, |line| format!(" line {line}"));
                let message = match other {
                    ScriptError::Csharp { message, .. } => message,
                    ScriptError::CsharpLibrary { error, .. } => &error.message,
                    _ => continue,
                };
                write!(f, "{} {}{line}: {message}", if at == 0 { "" } else { ";" }, other.file())?;
            }
            return match unshown {
                0 => write!(f, "."),
                more => write!(f, "; and {more} not shown: fix these and compile again."),
            };
        }
        write!(f, "{} {}", self.code(), self.file())?;
        if let Some(line) = self.line() {
            write!(f, " line {line}")?;
        }
        write!(f, ": ")?;
        match self {
            ScriptError::Syntax { message, .. } => {
                write!(f, "the script is not valid Luau: {message}. Fix that line and load it again.")
            }
            ScriptError::Runtime { message, .. } => write!(f, "{message}"),
            ScriptError::AlreadyLoaded { .. } => {
                write!(f, "a script with this name is already loaded. Use `reload` to replace its code.")
            }
            ScriptError::NotLoaded { .. } => {
                write!(f, "no script with this name is loaded. Use `load` first.")
            }
            ScriptError::StepBudget { budget, .. } => write!(
                f,
                "the script did not finish within one step's budget of {budget} loop turns and function calls, so it was stopped. Look for a loop that never ends, or spread the work over several steps."
            ),
            ScriptError::Memory { limit, .. } => write!(
                f,
                "the scripts asked for more than the {} MiB of memory they may hold together, so the allocation was refused. Look for a table or string that grows every step.",
                limit / (1024 * 1024)
            ),
            ScriptError::State { path, problem, .. } => write!(
                f,
                "`{path}` {problem}, so it cannot be kept. `state` is saved with the world, so it holds numbers, strings, true or false, and tables of those. Keep anything else in a `local`, and rebuild it from `state` when it is needed. See `frost reference state`."
            ),
            #[cfg(feature = "csharp")]
            ScriptError::Csharp { message, line: Some(_), .. } => {
                write!(f, "the script did not compile: {message}")?;
                if let Some(hint) = crate::guesses::csharp_hint(message) {
                    write!(f, ": {hint}")?;
                }
                write!(f, ". Fix that line and save it again.")
            }
            // With no line it is not a line's fault: the message says what to change.
            #[cfg(feature = "csharp")]
            ScriptError::Csharp { message, line: None, .. } => {
                write!(f, "the script did not compile: {message}.")
            }
            #[cfg(feature = "csharp")]
            ScriptError::CsharpLibrary { script, error } => write!(
                f,
                "the library did not compile with {script}: {}. Fix that line and save it again.",
                error.message
            ),
            // Said above, before anything else is.
            #[cfg(feature = "csharp")]
            ScriptError::CsharpSeveral { .. } => Ok(()),
            #[cfg(feature = "csharp")]
            ScriptError::Dotnet { message, .. } => write!(f, "{message}"),
            #[cfg(feature = "csharp")]
            ScriptError::Fetch { package, version, .. } => write!(
                f,
                "exporting a game in C# compiles it ahead of time with Native AOT, which needs the package {package} {version}, and this .NET SDK has it not beside it. It is fetched once from nuget.org, over the network, and kept in frost's cache: export again with `--fetch` to allow that. Nothing was fetched."
            ),
            #[cfg(feature = "csharp")]
            ScriptError::FetchWeb { packages, .. } => write!(
                f,
                "a game in C# is exported for the web with .NET's runtime for a browser, which needs {} of Microsoft's (about 30 MB in all), and neither this frost nor the .NET SDK has {}: run `frost export web GAME.toml --out DIR --fetch` once to fetch from nuget.org into frost's cache, which `frost dev --web` reads too. Nothing was fetched.",
                match packages.len() {
                    1 => format!("the package {}", packages[0]),
                    _ => format!("the packages {}", packages.join(", ")),
                },
                if packages.len() == 1 { "it" } else { "them" }
            ),
        }
    }
}

impl std::error::Error for ScriptError {}
