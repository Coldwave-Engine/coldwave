//! The machine `frost doctor` looks at, as one value: its `PATH`, the variables the checks
//! read, its home and application folders, this `frost`, and the graphics adapter. The
//! real one is read once from the process ([`Env::real`]); a test makes a fake one over
//! a folder of its own, with programs that are small scripts, and the checks cannot tell.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// The graphics adapter, or why there is none.
pub(crate) type Gpu = Result<frost_gfx::probe::Adapter, String>;

/// The variables a check reads. Only these are taken from the process, so a fake machine
/// says everything a check can see.
pub(crate) const VARIABLES: [&str; 21] = [
    "HOME",
    "FROST_CACHE",
    "FROST_PARTS",
    "FROST_NETCOREDBG",
    "FROST_CSHARP_AOT_PACKS",
    "CARGO_TARGET_DIR",
    "ANDROID_HOME",
    "ANDROID_SDK_ROOT",
    "ANDROID_NDK_HOME",
    "ANDROID_AVD_HOME",
    "ANDROID_USER_HOME",
    "ANDROID_ADB_SERVER_PORT",
    "JAVA_HOME",
    "EMSDK",
    "XDG_CACHE_HOME",
    "LOCALAPPDATA",
    "USERPROFILE",
    "PROGRAMFILES",
    "PROGRAMFILES(X86)",
    "DEVELOPER_DIR",
    "HOMEBREW_PREFIX",
];

/// One machine.
pub(crate) struct Env {
    /// The running `frost`, its links followed.
    pub(crate) program: PathBuf,
    /// The folders of `PATH`, in order.
    pub(crate) path: Vec<PathBuf>,
    /// The variables of [`VARIABLES`] that are set.
    pub(crate) vars: BTreeMap<String, OsString>,
    /// `std::env::consts::OS`, or what a test says it is.
    pub(crate) os: &'static str,
    /// Where applications are installed (`/Applications`, `~/Applications`).
    pub(crate) apps: Vec<PathBuf>,
    /// Homebrew's prefixes, where its keg-only JDKs are (`/opt/homebrew`, `/usr/local`).
    pub(crate) brew: Vec<PathBuf>,
    /// macOS's `java_home`, which names the JDKs it knows; a fake machine's own.
    pub(crate) java_home: PathBuf,
    /// The checkout this `frost` was built in, when it was built in one.
    pub(crate) checkout: Option<PathBuf>,
    /// The folder `frost` was started in: where a game named by a relative path is.
    pub(crate) here: PathBuf,
    /// How long one program may take to answer before it is stopped.
    pub(crate) patience: Duration,
    /// Asks the graphics adapter; asked once, by the first check that wants it.
    pub(crate) gpu: fn() -> Gpu,
    asked_gpu: OnceLock<Gpu>,
}

/// What running a program came to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Ran {
    /// It is not on `PATH` (or not at the path given).
    Missing,
    /// It did not answer in time and was stopped.
    Late,
    /// It ran: whether it succeeded, and what it printed on standard output and error.
    Done { ok: bool, out: String, err: String },
}

impl Ran {
    /// What it printed, when it ran and succeeded.
    pub(crate) fn said(&self) -> Option<&str> {
        match self {
            Ran::Done { ok: true, out, .. } => Some(out.trim()),
            _ => None,
        }
    }
}

fn real_gpu() -> Gpu {
    frost_gfx::probe::adapter().map_err(|error| error.to_string())
}

impl Env {
    /// This machine, as the process sees it.
    pub(crate) fn real() -> Self {
        // The frost a person started: `PATH` and a game's `.mcp.json` name that one.
        let program = crate::parts::started().unwrap_or_else(|| PathBuf::from("frost"));
        let path =
            std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect()).unwrap_or_default();
        let vars = VARIABLES
            .iter()
            .filter_map(|name| Some((name.to_string(), std::env::var_os(name)?)))
            .collect::<BTreeMap<_, _>>();
        let home = vars.get("HOME").map(PathBuf::from);
        let mut apps = vec![PathBuf::from("/Applications")];
        apps.extend(home.map(|home| home.join("Applications")));
        let brew = vars.get("HOMEBREW_PREFIX").map(PathBuf::from).into_iter();
        let brew = brew.chain(["/opt/homebrew", "/usr/local"].map(PathBuf::from)).collect();
        Env {
            program,
            path,
            vars,
            os: std::env::consts::OS,
            apps,
            brew,
            java_home: PathBuf::from("/usr/libexec/java_home"),
            checkout: crate::players::checkout().map(|root| root.canonicalize().unwrap_or(root)),
            here: std::env::current_dir().unwrap_or_default(),
            patience: Duration::from_millis(1500),
            gpu: real_gpu,
            asked_gpu: OnceLock::new(),
        }
    }

    /// A machine made of what a test gives: nothing is read from the process.
    #[cfg(test)]
    pub(crate) fn fake(program: PathBuf, path: Vec<PathBuf>, os: &'static str, gpu: fn() -> Gpu) -> Self {
        Env {
            program,
            path,
            vars: BTreeMap::new(),
            os,
            apps: Vec::new(),
            brew: Vec::new(),
            java_home: PathBuf::from("/nonexistent/java_home"),
            checkout: None,
            here: PathBuf::from("/"),
            patience: Duration::from_millis(1500),
            gpu,
            asked_gpu: OnceLock::new(),
        }
    }

    /// A variable, when it is set and not empty.
    pub(crate) fn var(&self, name: &str) -> Option<&OsString> {
        self.vars.get(name).filter(|value| !value.is_empty())
    }

    /// A variable that names a folder.
    pub(crate) fn folder(&self, name: &str) -> Option<PathBuf> {
        self.var(name).map(PathBuf::from)
    }

    /// The home folder.
    pub(crate) fn home(&self) -> Option<PathBuf> {
        self.folder("HOME").or_else(|| self.folder("USERPROFILE"))
    }

    /// The graphics adapter: asked once, the other checks that want it waiting for it.
    pub(crate) fn gpu(&self) -> &Gpu {
        self.asked_gpu.get_or_init(self.gpu)
    }

    /// A program in one of the folders of `PATH`.
    pub(crate) fn find(&self, program: &str) -> Option<PathBuf> {
        let names: Vec<String> = match self.os {
            "windows" => vec![format!("{program}.exe"), format!("{program}.cmd"), program.to_owned()],
            _ => vec![program.to_owned()],
        };
        self.path
            .iter()
            .flat_map(|folder| names.iter().map(move |name| folder.join(name)))
            .find(|path| path.is_file())
    }

    /// Runs `program` (a name on `PATH`, or a path) with `args`, its input closed, and
    /// stops it when it has not finished in [`Env::patience`].
    pub(crate) fn run(&self, program: &str, args: &[&str]) -> Ran {
        let found = match Path::new(program).is_absolute() {
            true => Some(PathBuf::from(program)).filter(|path| path.is_file()),
            false => self.find(program),
        };
        let Some(found) = found else { return Ran::Missing };
        self.run_at(&found, args)
    }

    /// Runs the program at `program`.
    pub(crate) fn run_at(&self, program: &Path, args: &[&str]) -> Ran {
        self.run_with(program, args, &[])
    }

    /// Runs the program at `program` with variables of its own set too.
    pub(crate) fn run_with(&self, program: &Path, args: &[&str], more: &[(&str, &str)]) -> Ran {
        let mut command = Command::new(program);
        command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Ok(path) = std::env::join_paths(&self.path) {
            command.env("PATH", path);
        }
        for (name, value) in &self.vars {
            command.env(name, value);
        }
        for (name, value) in more {
            command.env(name, value);
        }
        let Ok(mut child) = command.spawn() else { return Ran::Missing };
        // Each stream is read on a thread of its own, so a program that fills one pipe
        // is never stuck; and read through a channel, so a program that left something
        // running with the pipe open (a server it started) cannot hold the doctor.
        let pipe = |reader: Option<Box<dyn Read + Send>>| {
            let (sender, receiver) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let mut text = Vec::new();
                if let Some(mut reader) = reader {
                    let _ = reader.read_to_end(&mut text);
                }
                let _ = sender.send(String::from_utf8_lossy(&text).into_owned());
            });
            receiver
        };
        let out = pipe(child.stdout.take().map(|out| Box::new(out) as Box<dyn Read + Send>));
        let err = pipe(child.stderr.take().map(|err| Box::new(err) as Box<dyn Read + Send>));
        let until = Instant::now() + self.patience;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(5)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
            }
        };
        let Some(status) = status else { return Ran::Late };
        let read = |receiver: std::sync::mpsc::Receiver<String>| {
            let left = until.saturating_duration_since(Instant::now()).max(Duration::from_millis(50));
            receiver.recv_timeout(left).unwrap_or_default()
        };
        Ran::Done { ok: status.success(), out: read(out), err: read(err) }
    }
}
