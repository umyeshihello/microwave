//! Turns raw input states into press/release events for the chosen button combo.

use crate::input::{Inputs, DEFAULT_BINDING};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Pressed,
    Released,
    /// The combo being recorded grew.
    Updated,
    /// Recording finished.
    Set,
}

#[derive(Debug)]
pub struct Binding {
    pub inputs: Inputs,
    recording: bool,
    pressed: bool,
}

impl Default for Binding {
    fn default() -> Self {
        Self {
            inputs: DEFAULT_BINDING,
            recording: false,
            pressed: false,
        }
    }
}

impl Binding {
    /// Starts recording a new combo. Releases the old one if it was held, so
    /// push to talk can't get stuck open.
    pub fn record(&mut self) -> Option<Change> {
        self.inputs = Inputs::NONE;
        self.recording = true;

        std::mem::take(&mut self.pressed).then_some(Change::Released)
    }

    pub fn update(&mut self, held: Inputs) -> Option<Change> {
        if self.recording {
            let inputs = self.inputs.with(held);

            if inputs != self.inputs {
                self.inputs = inputs;
                return Some(Change::Updated);
            }

            if !inputs.is_empty() && !held.intersects(inputs) {
                self.recording = false;
                return Some(Change::Set);
            }

            return None;
        }

        let pressed = held.contains(self.inputs);

        if pressed == self.pressed {
            return None;
        }

        self.pressed = pressed;

        Some(if pressed {
            Change::Pressed
        } else {
            Change::Released
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Hand, Input};

    const A: Inputs = Inputs::of(Hand::Right, Input::Primary);
    const GRIP: Inputs = Inputs::of(Hand::Left, Input::Grip);

    #[test]
    fn default_needs_both_thumbs() {
        let mut binding = Binding::default();

        assert_eq!(binding.update(Inputs::of(Hand::Left, Input::Thumb)), None);
        assert_eq!(
            binding.update(DEFAULT_BINDING.with(A)),
            Some(Change::Pressed)
        );
        assert_eq!(binding.update(DEFAULT_BINDING), None);
        assert_eq!(
            binding.update(Inputs::of(Hand::Right, Input::Thumb)),
            Some(Change::Released)
        );
        assert_eq!(binding.update(Inputs::NONE), None);
    }

    #[test]
    fn records_a_combo() {
        let mut binding = Binding::default();

        assert_eq!(binding.record(), None);
        assert_eq!(binding.update(Inputs::NONE), None);
        assert_eq!(binding.update(A), Some(Change::Updated));
        assert_eq!(binding.update(A.with(GRIP)), Some(Change::Updated));
        assert_eq!(binding.update(GRIP), None);
        assert_eq!(binding.update(Inputs::NONE), Some(Change::Set));
        assert_eq!(binding.inputs, A.with(GRIP));

        assert_eq!(binding.update(A), None);
        assert_eq!(binding.update(A.with(GRIP)), Some(Change::Pressed));
    }

    #[test]
    fn recording_releases_a_held_combo() {
        let mut binding = Binding::default();

        assert_eq!(binding.update(DEFAULT_BINDING), Some(Change::Pressed));
        assert_eq!(binding.record(), Some(Change::Released));
    }
}
