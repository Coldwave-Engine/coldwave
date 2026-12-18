//! A played session's input written back as the `recording` of a project file.

/// A played session's input in the form `recording` is written in under `[input]`: one
/// line per stretch, each player's stretches in order. `history` is the input of every
/// step so far as runs of equal steps: how many, and each player's value for each action.
/// Player 0's stretches cover every step, so the text says how long the session was; a
/// later player's stretches stop after the last one that holds anything.
pub(crate) fn recording_text(history: &[crate::game::InputRun], actions: &[String], players: u8) -> String {
    let mut text = String::from("recording = [\n");
    for player in 0..usize::from(players) {
        let of_player =
            |values: &[f32]| values[player * actions.len()..(player + 1) * actions.len()].to_vec();
        // Runs that differ only in another player's input are one stretch for this one.
        let mut stretches: Vec<(u64, Vec<f32>, (bool, bool))> = Vec::new();
        for (steps, values, pads, captured) in history {
            let held = of_player(values);
            let pad = (pads & (1 << player) != 0, captured & (1 << player) != 0);
            match stretches.last_mut() {
                Some((last, same, same_pad))
                    if *same_pad == pad
                        && same.iter().zip(&held).all(|(one, other)| one.to_bits() == other.to_bits()) =>
                {
                    *last += steps;
                }
                _ => stretches.push((*steps, held, pad)),
            }
        }
        if player > 0 && !stretches.iter().any(|(_, _, device)| *device != (false, false)) {
            let used = stretches.iter().rposition(|(_, held, device)| {
                *device != (false, false) || held.iter().any(|value| value.to_bits() != 0)
            });
            stretches.truncate(used.map_or(0, |last| last + 1));
        }
        for (steps, held, (pad, captured)) in stretches {
            text += "    { ";
            let device = if pad { "pad" } else { "keys" };
            if captured {
                text += &format!("player = {{ id = {player}, device = \"{device}\", captured = true }}, ");
            } else if pad {
                text += &format!("player = {{ id = {player}, device = \"pad\" }}, ");
            } else if player > 0 {
                text += &format!("player = {player}, ");
            }
            text += &format!("steps = {steps}");
            for (action, value) in actions.iter().zip(held).filter(|(_, value)| value.to_bits() != 0) {
                // TOML's integer -0 loses its sign; write a floating zero explicitly.
                let value = if value == 0.0 { "-0.0".to_owned() } else { value.to_string() };
                // Quoted when the name is not a bare TOML key.
                let bare =
                    action.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
                match bare && !action.is_empty() {
                    true => text += &format!(", {action} = {value}"),
                    false => text += &format!(", {action:?} = {value}"),
                }
            }
            text += " },\n";
        }
    }
    text + "]\n"
}
