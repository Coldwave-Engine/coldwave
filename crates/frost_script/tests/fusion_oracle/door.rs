use super::{folder, has_node, here, run};
use std::process::Command;

#[test]
fn a_whole_game_runs_through_its_door() {
    if !has_node() {
        return;
    }
    let source="(struct Game (N i32)) (fn step entry (params (state g Game)) (returns) (set 1 (kept g N) (i32 1))) (step step)";
    let other = source.replace("(i32 1)", "(i32 2)");
    let game = frost_script::fusion::game("", &[("one.cs", source), ("two.cs", &other)]).unwrap();
    let out = folder("door");
    let path = out.join("game.wasm");
    std::fs::write(&path, game.bytes).unwrap();
    eprintln!("{}", run(Command::new("node").arg(here().join("door.mjs")).arg(&path)));
    std::fs::remove_dir_all(out).unwrap();
}
