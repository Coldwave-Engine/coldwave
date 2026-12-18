//! The order of one fixed step, declared once. Every program that steps a game steps it
//! through [`ORDER`], so a recording plays back the same wherever it runs.
//!
//! Each stage sees what the stages before it did in the same step: the interface turns
//! this step's input into what was pressed, physics moves bodies on that input, scripts read where physics left them and the contacts it sent,
//! animation shows what scripts decided, the interface is laid out again so that a menu a
//! script showed is in this step's picture with its focus, and what the step asked of
//! the outside (sounds, another scene) is done last, when nothing else will run.

/// One part of a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    /// This step's input is taken, live or recorded, and written down; the events of the
    /// step before are dropped.
    Input,
    /// Menus and controls are laid out and used, and say so with events.
    Ui,
    /// Cell residency, before any bodies move.
    Stream,
    /// Bodies move and collide, and say so with events.
    Physics,
    /// Each script's `step`, in the order the project lists them.
    Scripts,
    /// Clips and tweens write the fields they drive.
    Animation,
    /// The interface takes in what scripts and animation changed: nodes are laid out
    /// and the focus given, and no input is read.
    Layout,
    /// What the step asked for is done: sounds are requested and a scene a script loaded
    /// is started and filled.
    Events,
}

impl Stage {
    /// The stage's name in a profile: the span that times it in every step.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Stage::Input => "input",
            Stage::Stream => "stream",
            Stage::Ui => "ui",
            Stage::Physics => "physics",
            Stage::Scripts => "scripts",
            Stage::Animation => "animation",
            Stage::Layout => "layout",
            Stage::Events => "events",
        }
    }
}

/// The stages of a step, in the order they run.
pub(crate) const ORDER: [Stage; 8] = [
    Stage::Input,
    Stage::Stream,
    Stage::Ui,
    Stage::Physics,
    Stage::Scripts,
    Stage::Animation,
    Stage::Layout,
    Stage::Events,
];
