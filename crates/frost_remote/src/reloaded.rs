//! Script reloads are part of a run, as its input is: each one made while the game runs is
//! written into the recording `input.history` answers (`reloads`, with the step it was made
//! after, the script and its whole new code), and a recording that has them swaps the same
//! code in before the same step when it is played, so a run made while a person or an
//! agent edits replays to the same checksum. A recording with none plays as it always did.

/// One reload: the steps the game had run when the code was swapped (it first runs in the
/// next), the script's name, and its code.
pub(crate) type Reload = (u64, String, String);

/// The reloads a recording plays, and those made in this run so far.
#[derive(Clone, Debug, Default)]
pub(crate) struct Reloaded {
    /// What the recording the game is stepped on swaps, in step order.
    pub(crate) recorded: Vec<Reload>,
    /// What was swapped in this run, played or made live, in order.
    pub(crate) history: Vec<Reload>,
}

impl Reloaded {
    /// The recorded reloads due before the step that follows `steps` steps.
    pub(crate) fn due(&self, steps: u64) -> impl Iterator<Item = &Reload> {
        self.recorded.iter().filter(move |(at, ..)| *at == steps)
    }

    /// The run's reloads as a recording writes them: `reloads = [...]`, or nothing.
    pub(crate) fn text(&self) -> String {
        if self.history.is_empty() {
            return String::new();
        }
        let mut text = String::from("reloads = [\n");
        for (step, script, source) in &self.history {
            text += &format!("    {{ step = {step}, script = ");
            crate::saves::quoted(script, &mut text);
            text += ", source = ";
            crate::saves::quoted(source, &mut text);
            text += " },\n";
        }
        text + "]\n"
    }
}
