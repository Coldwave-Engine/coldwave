//! What a running app holds of the system's, counted to find what a run leaves behind.

use super::*;

/// What a running app holds of the system's: open descriptors and the program's own
/// threads (both read as root; 0 when adb is not), and memory (the system's "TOTAL
/// PSS", in kilobytes). The program's threads are those named as the thread
/// `android_main` runs on, which a thread it starts is named after; the system's own
/// (its binder pool grows as it is called) are not counted.
///
/// The emulator's graphics driver (goldfish, `/dev/goldfish_pipe*`) is counted apart, in
/// `driver`, and not in `descriptors`: a thread of any app that used its Vulkan and ends
/// leaves one of its pipes open and some 4 MB behind, in a 40-line program of wgpu alone
/// too. A game that ends its run ends its threads, so on such an image each run
/// adds a pipe and memory that are the driver's, not the game's; no phone has the driver.
pub(super) struct Holds {
    pub(super) descriptors: usize,
    pub(super) driver: usize,
    pub(super) threads: usize,
    pub(super) kilobytes: usize,
    /// What each counted descriptor is open on, a socket's or pipe's number left out
    /// (`socket`, `pipe`, `anon_inode:[eventfd]`, a file's path): what [`Holds::more`] compares.
    open: Vec<String>,
}

impl std::fmt::Debug for Holds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { descriptors, driver, threads, kilobytes, .. } = self;
        write!(f, "Holds {{ descriptors: {descriptors}, driver: {driver}, threads: {threads}, kilobytes: {kilobytes} }}")
    }
}

impl Holds {
    pub(super) fn of(package: &str, pid: &str) -> Self {
        let (descriptors, driver, threads, open) = match rooted() {
            true => {
                // Not the frames' fences (`sync_file`), which the GPU holds for each frame
                // in flight: 12 to 16 of them for Embers at any moment, measured over 30
                // rounds away and back, with nothing else changing but a socket.
                let open = adb_says(&["shell", "ls", "-l", &format!("/proc/{pid}/fd")]);
                let open: Vec<&str> = open
                    .lines()
                    .filter(|line| line.contains(" -> ") && !line.contains("anon_inode:sync_file"))
                    .collect();
                let driver = open.iter().filter(|line| line.contains("/dev/goldfish_pipe")).count();
                let kinds = open.iter().filter(|line| !line.contains("/dev/goldfish_pipe"));
                let kinds = kinds.filter_map(|line| line.split(" -> ").nth(1));
                let numbered = |on: &str| on.starts_with("socket:") || on.starts_with("pipe:");
                let kinds =
                    kinds.map(|on| if numbered(on) { on.split(':').next().unwrap_or(on) } else { on });
                let kinds = kinds.map(|on| on.trim().to_owned());
                let kinds: Vec<String> = kinds.collect();
                let threads = adb_says(&["shell", &format!("cat /proc/{pid}/task/*/comm")])
                    .lines()
                    .filter(|name| *name == "android_main")
                    .count();
                (open.len() - driver, driver, threads, kinds)
            }
            false => (0, 0, 0, Vec::new()),
        };
        let memory = adb_says(&["shell", "dumpsys", "meminfo", package]);
        let total = memory.lines().find_map(|line| line.trim().strip_prefix("TOTAL PSS:")).unwrap_or(&memory);
        let kilobytes = total.split_whitespace().next().and_then(|number| number.parse().ok());
        Self {
            descriptors,
            driver,
            threads,
            kilobytes: kilobytes.unwrap_or_else(|| panic!("{memory}")),
            open,
        }
    }

    /// What this holds open that `before` did not, and what it no longer holds, each kind
    /// with how many more or fewer: for a count that grew, what grew.
    pub(super) fn more(&self, before: &Self) -> String {
        let mut kinds: Vec<&String> = self.open.iter().chain(&before.open).collect();
        kinds.sort();
        kinds.dedup();
        let count = |open: &[String], kind: &str| open.iter().filter(|on| *on == kind).count() as i64;
        let changed = kinds.into_iter().filter_map(|kind| {
            let by = count(&self.open, kind) - count(&before.open, kind);
            (by != 0).then(|| format!("{kind} {by:+}"))
        });
        changed.collect::<Vec<_>>().join(", ")
    }
}
