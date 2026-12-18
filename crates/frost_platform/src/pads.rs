//! Gamepads on a desktop. Everything that touches `gilrs` lives in this file, behind the
//! `pads` feature: a game that binds no pad is built without it.
//!
//! `gilrs` reads the system's pads (and carries the SDL controller database, so a pad it
//! knows is laid out the same whatever its maker); this file puts each in the web's
//! standard layout, which is what a [`Pad`] is everywhere, and gives each a seat.

use gilrs::{Axis, Button, GamepadId, Gilrs};

use crate::keys::Pad;

/// The standard layout's sixteen buttons, in its order: bit n of a [`Pad`]'s buttons.
const BUTTONS: [Button; 16] = [
    Button::South,
    Button::East,
    Button::West,
    Button::North,
    Button::LeftTrigger,
    Button::RightTrigger,
    Button::LeftTrigger2,
    Button::RightTrigger2,
    Button::Select,
    Button::Start,
    Button::LeftThumb,
    Button::RightThumb,
    Button::DPadUp,
    Button::DPadDown,
    Button::DPadLeft,
    Button::DPadRight,
];

/// Which pad is which player's. A pad keeps its seat for as long as it is plugged in: one
/// that is taken out leaves its seat empty and moves nobody, and one that is plugged in
/// takes the lowest empty seat. A fifth pad has none until one frees.
#[derive(Debug)]
struct Seats<I> {
    held: [Option<I>; 4],
}

impl<I: Copy + PartialEq> Seats<I> {
    const EMPTY: Self = Self { held: [None; 4] };

    /// The four seats' pads now, given every pad that is `there`. An empty seat is a pad
    /// at rest.
    fn seat(&mut self, there: &[(I, Pad)]) -> [Pad; 4] {
        for seat in &mut self.held {
            *seat = seat.filter(|held| there.iter().any(|(id, _)| id == held));
        }
        for (id, _) in there {
            if !self.held.contains(&Some(*id)) {
                if let Some(free) = self.held.iter_mut().find(|seat| seat.is_none()) {
                    *free = Some(*id);
                }
            }
        }
        self.held.map(|seat| {
            let pad = there.iter().find(|(id, _)| Some(*id) == seat);
            pad.map_or(Pad::REST, |(_, pad)| *pad)
        })
    }
}

/// The system's gamepads.
pub(crate) struct Pads {
    /// `None` on a system whose pads cannot be read: every seat is then at rest.
    source: Option<Gilrs>,
    seats: Seats<GamepadId>,
    /// The pads that are plugged in, kept between frames so that reading allocates
    /// nothing once the most pads seen at once have been seen.
    there: Vec<(GamepadId, Pad)>,
}

impl Pads {
    /// Starts reading the system's pads. Where that cannot be done it says so once, on
    /// standard error, and the game goes on with none.
    pub(crate) fn open() -> Self {
        let source = Gilrs::new()
            .map_err(|error| eprintln!("gamepads are not read on this system: {error}. The keys still work."))
            .ok();
        Self { source, seats: Seats::EMPTY, there: Vec::new() }
    }

    /// What the four seats' pads hold now.
    pub(crate) fn read(&mut self) -> [Pad; 4] {
        let Some(source) = &mut self.source else { return [Pad::REST; 4] };
        // Taking the events is what brings the pads' state up to date, and what notices
        // one plugged in or taken out.
        while source.next_event().is_some() {}
        self.there.clear();
        for (id, pad) in source.gamepads() {
            let held =
                |bits, (at, button): (usize, &Button)| bits | (u32::from(pad.is_pressed(*button)) << at);
            let buttons = BUTTONS.iter().enumerate().fold(0, held);
            // A stick pushed up reads 1 here and -1 in the standard layout.
            let axes = [
                pad.value(Axis::LeftStickX),
                -pad.value(Axis::LeftStickY),
                pad.value(Axis::RightStickX),
                -pad.value(Axis::RightStickY),
            ];
            self.there.push((id, Pad::standard(buttons, axes)));
        }
        self.seats.seat(&self.there)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pad with one button down, to tell pads apart.
    fn pad(button: u32) -> Pad {
        Pad::standard(1 << button, [0.0; 4])
    }

    #[test]
    fn a_pad_keeps_its_seat_while_others_come_and_go() {
        let mut seats = Seats::<u8>::EMPTY;
        assert_eq!(seats.seat(&[]), [Pad::REST; 4], "no pad: every seat at rest");
        // Two pads, in the order the system lists them.
        assert_eq!(seats.seat(&[(7, pad(0)), (9, pad(1))]), [pad(0), pad(1), Pad::REST, Pad::REST]);
        // The first is pulled out in the middle of the game: the second stays player 1.
        assert_eq!(seats.seat(&[(9, pad(1))]), [Pad::REST, pad(1), Pad::REST, Pad::REST]);
        // A new one takes the empty seat, whatever the order they are listed in.
        assert_eq!(seats.seat(&[(3, pad(2)), (9, pad(1))]), [pad(2), pad(1), Pad::REST, Pad::REST]);
        // The one that left comes back as a new pad and sits behind them.
        assert_eq!(seats.seat(&[(3, pad(2)), (7, pad(0)), (9, pad(1))]), [pad(2), pad(1), pad(0), Pad::REST]);
        // A fifth waits for a seat, and gets the first that frees.
        let five = [(3, pad(2)), (7, pad(0)), (9, pad(1)), (4, pad(3)), (5, pad(4))];
        assert_eq!(seats.seat(&five), [pad(2), pad(1), pad(0), pad(3)]);
        assert_eq!(seats.seat(&five[1..]), [pad(4), pad(1), pad(0), pad(3)]);
        // All gone at once: every seat at rest again, and nothing left held down.
        assert_eq!(seats.seat(&[]), [Pad::REST; 4]);
    }
}
