//! The agent bench's scripted trips (`benches/agents/trips.json`, played by
//! `benches/agents/lib/trips.py`) with this `frost`: each task done in the calls it records,
//! each call saying what the next relies on. A change that takes such a fact out of an
//! answer, or makes a call fail, fails here; one that changes how many calls a task needs
//! changes the file, which the `agentbench` stage counts. No model is ever started.

use std::path::Path;
use std::process::Command;

#[test]
fn each_scripted_trip_of_the_agent_bench_does_its_task_in_the_calls_it_records() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let done = Command::new("python3")
        .arg("-I")
        .arg(root.join("benches/agents/lib/trips.py"))
        .arg("--frost")
        .arg(env!("CARGO_BIN_EXE_frost"))
        .output()
        .expect("python3 runs");
    let said = format!("{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
    assert!(done.status.success() && said.contains(" 0 failed"), "{said}");
}
