//! What a step played again over a network costs, for a count from outside the process:
//! cargo run --release -p frost_remote --example replayed -- GAME.toml FROM TIMES [NAME=VALUE]...
//! Plays the recording to step FROM, then TIMES frames as a player 40 ms from the relay has
//! them: seven steps are played ahead on a guess for player 0, their real input for the
//! oldest arrives and is another, so those seven are played again and one more after them
//! (`Rollback::advance`). Prints the milliseconds a step of such a frame, by span, and the
//! checksums the game comes to.
use frost_core::PlayerId;
use frost_remote::{Rollback, Session};

/// How many steps are played again at once: 40 ms to the relay and back, twice, at 60 a second.
const DEPTH: u64 = 7;
/// A seat nobody plays (`net::rollback::AWAY`): the game's own bot has it.
const AWAY: f32 = f32::from_bits(0x7FC0_A3A7);

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [game, from, times, tuned @ ..] = args.as_slice() else {
        return Err("give a game, a step, a number of times and what is tuned, NAME=VALUE".to_owned());
    };
    let number = |text: &String| text.parse::<u64>().map_err(|e| format!("{text}: {e}"));
    let (from, times) = (number(from)?, number(times)?);
    let tuned: Vec<(String, f64)> = tuned
        .iter()
        .filter_map(|one| {
            one.split_once('=').and_then(|(name, value)| Some((name.to_owned(), value.parse().ok()?)))
        })
        .collect();
    let said = |e: frost_remote::RemoteError| e.to_string();
    let mut session =
        Session::load_keeping_tuned(std::path::Path::new(game), |_, _| None, &tuned).map_err(said)?;
    while session.steps() < from {
        session.step_recorded().map_err(said)?;
    }
    let mut net = Rollback::new(&session, DEPTH + 1).map_err(said)?;
    let players = session.players();
    let away = vec![AWAY; net.width()];
    let mut taken: Vec<(u64, frost_profile::Frame)> = Vec::new();
    for frame in 0..DEPTH + times {
        for player in 1..players {
            net.give(net.played() + 1, PlayerId(player), &away).map_err(said)?;
        }
        if net.played() - net.confirmed() == DEPTH {
            // The other way at every step: never what was guessed.
            let mut row = vec![0.0; net.width()];
            row[1] = [1.0, -1.0][(frame % 2) as usize];
            net.give(net.confirmed() + 1, PlayerId(0), &row).map_err(said)?;
        }
        frost_profile::take();
        let started = std::time::Instant::now();
        net.advance(&mut session).map_err(said)?;
        if frame >= DEPTH {
            taken.push((started.elapsed().as_nanos() as u64, frost_profile::take()));
        }
    }
    taken.sort_by_key(|(whole, _)| *whole);
    let each = |ns: u64| ns as f64 / 1e6 / (DEPTH + 1) as f64;
    let (middle, last) = (taken[taken.len() / 2].0, taken[(taken.len() * 99 / 100).min(taken.len() - 1)].0);
    println!("a step of a frame of {}: {:.3} ms, 99 of 100 under {:.3}", DEPTH + 1, each(middle), each(last));
    let mut names: Vec<String> = Vec::new();
    for (_, frame) in &taken {
        for row in &frame.spans {
            if !names.contains(&row.name) {
                names.push(row.name.clone());
            }
        }
    }
    let of = |frame: &frost_profile::Frame, name: &str| {
        frame.spans.iter().filter(|row| row.name == name).map(|row| row.total_ns).sum::<u64>()
    };
    let mut rows: Vec<(u64, String)> = names
        .into_iter()
        .map(|name| {
            let mut all: Vec<u64> = taken.iter().map(|(_, frame)| of(frame, &name)).collect();
            all.sort_unstable();
            (all[all.len() / 2], name)
        })
        .collect();
    rows.sort_unstable_by(|a, b| b.cmp(a));
    for (ns, name) in rows.iter().filter(|(ns, _)| each(*ns) > 0.004) {
        println!("{:9.3}  {name}", each(*ns));
    }
    let sums = net.sums().iter().fold(0_u64, |all, sum| all.rotate_left(7) ^ sum);
    println!(
        "{} steps played again, checksums {sums:016x}, now {:016x}",
        net.counters().replayed,
        session.checksum()
    );
    Ok(())
}
