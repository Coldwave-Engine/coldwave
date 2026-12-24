//! A played session's input written back as the `recording` of a project file.

/// A stretch to write: its steps, its values, and whether the pad was used, the pointer held
/// and a person there, where that is worth saying.
type Written = (u64, Vec<f32>, (bool, bool, Option<bool>));

/// A played session's input in the form `recording` is written in under `[input]`: one
/// line per stretch, each player's stretches in order. `history` is the input of every
/// step so far as runs of equal steps: how many, and each player's value for each action.
/// Player 0's stretches cover every step, so the text says how long the session was; a
/// later player's stretches stop after the last one that holds anything. `persons` says
/// whom a person plays by the game's bindings (`Marks::persons`): what else is said.
pub(crate) fn recording_text(
    history: &crate::runs::Runs,
    actions: &[String],
    players: u8,
    persons: u16,
) -> String {
    let mut text = String::from("recording = [\n");
    for player in 0..usize::from(players) {
        let of_player =
            |values: &[f32]| values[player * actions.len()..(player + 1) * actions.len()].to_vec();
        // Runs that differ only in another player's input are one stretch for this one.
        let plain = (false, false, None);
        let mut stretches: Vec<Written> = Vec::new();
        for (steps, values, marks) in history.iter() {
            let held = of_player(values);
            let bit = 1 << player;
            let person = ((marks.persons ^ persons) & bit != 0).then_some(marks.persons & bit != 0);
            let pad = (marks.pads & bit != 0, marks.captured & bit != 0, person);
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
        if player > 0 && !stretches.iter().any(|(_, _, device)| *device != plain) {
            let used = stretches.iter().rposition(|(_, held, device)| {
                *device != plain || held.iter().any(|value| value.to_bits() != 0)
            });
            stretches.truncate(used.map_or(0, |last| last + 1));
        }
        for (steps, held, (pad, captured, person)) in stretches {
            text += "    { ";
            let device = if pad { "pad" } else { "keys" };
            if captured || pad || person.is_some() {
                let captured = if captured { ", captured = true" } else { "" };
                let person = person.map(|person| format!(", person = {person}")).unwrap_or_default();
                text += &format!("player = {{ id = {player}, device = \"{device}\"{captured}{person} }}, ");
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
