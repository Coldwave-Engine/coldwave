//! The screens compiler as the tools run it, for a count from outside the process:
//! cargo run --release -p frost_remote --example screens_speed -- GAME_FOLDER CASE TIMES
//! CASE is `cold`, `nothing`, `save` or `written` (`frost_remote::screens_speed`).
fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let folder = args.get(1).ok_or("give a game's folder, a case and a number of times")?;
    let case = args.get(2).map_or("cold", String::as_str);
    let times = args.get(3).and_then(|n| n.parse().ok()).unwrap_or(1);
    let (screens, lines) = frost_remote::screens_speed(std::path::Path::new(folder), case, times)?;
    println!("{screens} screens, {lines} lines, {case} {times} times");
    Ok(())
}
