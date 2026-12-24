use super::*;

/// A game of five steps that goes another way where `wrong` says: on which load (0 the
/// first, 1 after a reset) or seek, at which step. It counts its starts as a program that
/// keeps its code does.
struct Kept {
    loads: u32,
    step: u64,
    /// `(load, step)` of a play that strays, and the step a seek to which strays.
    wrong: (Option<(u32, u64)>, Option<u64>),
    asked: Vec<String>,
}

const WANT: [u64; 6] = [10, 11, 12, 13, 14, 15];

impl Route for Kept {
    fn start(&mut self) -> Result<u64, String> {
        self.asked.push("start".into());
        Ok(WANT[0])
    }

    fn reset(&mut self) -> Result<u64, String> {
        self.asked.push("reset".into());
        (self.loads, self.step) = (self.loads + 1, 0);
        Ok(WANT[0])
    }

    fn play(&mut self, want: &[u64]) -> Result<Option<(u64, u64)>, String> {
        self.asked.push(format!("play {}", want.len()));
        for want in want {
            self.step += 1;
            if self.wrong.0 == Some((self.loads, self.step)) {
                return Ok(Some((self.step, want + 100)));
            }
        }
        Ok(None)
    }

    fn seek(&mut self, step: u64) -> Result<u64, String> {
        self.asked.push(format!("seek {step}"));
        self.step = step;
        Ok(WANT[step as usize] + if self.wrong.1 == Some(step) { 100 } else { 0 })
    }
}

fn kept(wrong: (Option<(u32, u64)>, Option<u64>)) -> Kept {
    Kept { loads: 0, step: 0, wrong, asked: Vec::new() }
}

#[test]
fn an_exported_game_is_played_reset_played_again_and_sought_to_the_middle_the_start_and_the_end() {
    let mut route = kept((None, None));
    assert_eq!(held(&mut route, &WANT), Ok(None));
    assert_eq!(route.asked, ["start", "play 5", "reset", "play 5", "seek 2", "seek 0", "seek 5"]);
}

#[test]
fn the_first_world_that_differs_is_told_with_its_step_and_which_move_it_was() {
    let strayed = |after: &str, step: u64| {
        Ok(Some(Strayed {
            after: after.into(),
            step,
            exported: WANT[step as usize] + 100,
            frost: WANT[step as usize],
        }))
    };
    assert_eq!(held(&mut kept((Some((0, 3)), None)), &WANT), strayed("the first time it is played", 3));
    // What only a game loaded again does: nothing of the first play says it.
    let mut again = kept((Some((1, 2)), None));
    assert_eq!(held(&mut again, &WANT), strayed("played again after a reset", 2));
    assert_eq!(again.asked, ["start", "play 5", "reset", "play 5"]);
    assert_eq!(held(&mut kept((None, Some(2))), &WANT), strayed("after a seek back to step 2", 2));
    assert_eq!(held(&mut kept((None, Some(0))), &WANT), strayed("after a seek back to step 0", 0));
    assert_eq!(held(&mut kept((None, Some(5))), &WANT), strayed("after a seek on to step 5", 5));
}

#[test]
fn a_game_not_played_in_a_browser_or_with_no_recorded_run_is_never_counted_as_passed() {
    assert_eq!(summary(3, 0, 0, 0), "all passed");
    assert_eq!(summary(2, 0, 1, 0), "2 pass, 1 has no recorded run");
    assert_eq!(summary(0, 0, 2, 0), "2 have no recorded run");
    assert_eq!(summary(1, 2, 1, 0), "2 failed, 1 has no recorded run");
    assert_eq!(summary(0, 0, 0, 3), "3 not played in a browser");
    assert_eq!(summary(1, 1, 0, 1), "1 failed, 1 not played in a browser");
}

#[test]
fn the_option_takes_a_route_and_refuses_what_belongs_to_another_test() {
    let args = |line: &str| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
    let said = test(&args("--exported --write")).unwrap_err().to_string();
    assert!(
        said.starts_with("E0501: `--write` does not go with `--exported`.") && said.ends_with(USAGE),
        "{said}"
    );
}

#[test]
fn the_frame_coder_writes_and_reads_the_rfcs_own_frames() {
    use chrome::{port_in, read_frame, text_frame};
    // RFC 6455 section 5.7: "Hello", masked with 37 fa 21 3d, and unmasked, and in two frames.
    assert_eq!(
        text_frame(b"Hello", [0x37, 0xfa, 0x21, 0x3d]),
        [0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58]
    );
    assert_eq!(read_frame(&mut &[0x81u8, 0x05, 0x48, 0x65, 0x6c, 0x6c, 0x6f][..]).unwrap(), b"Hello");
    let halves = [0x01u8, 0x03, 0x48, 0x65, 0x6c, 0x80, 0x02, 0x6c, 0x6f];
    assert_eq!(read_frame(&mut &halves[..]).unwrap(), b"Hello");
    let long = vec![b'a'; 256];
    let frame = text_frame(&long, [0; 4]);
    assert_eq!(frame[..4], [0x81, 0x80 | 126, 0x01, 0x00]);
    assert_eq!(read_frame(&mut &[0x88u8, 0x00][..]).unwrap_err(), "the browser closed the connection");
    assert!(read_frame(&mut &[0x81u8][..]).unwrap_err().contains("did not answer in time"));
    assert_eq!(port_in("DevTools listening on ws://127.0.0.1:53211/devtools/browser/0b1c"), Some(53211));
    assert_eq!(port_in("[123:INFO:CONSOLE:1] \"hello\""), None);
}

/// A browser asked to close is given its time to go by itself, which is how it cleans up
/// after itself, and only one that stays is killed.
#[cfg(unix)] // Windows has no `sleep`, and a killed program there has an exit code.
#[test]
fn a_program_that_ends_by_itself_is_not_killed_and_one_that_stays_is() {
    use std::process::Command;
    use std::time::Duration;
    let mut goes = Command::new("sleep").arg("0.05").spawn().unwrap();
    assert!(chrome::end(&mut goes, Duration::from_secs(10)), "it was given ten seconds");
    assert_eq!(goes.wait().unwrap().code(), Some(0), "it ended by itself");
    let mut stays = Command::new("sleep").arg("30").spawn().unwrap();
    assert!(!chrome::end(&mut stays, Duration::from_millis(50)));
    assert_eq!(stays.wait().unwrap().code(), None, "it was killed");
}
