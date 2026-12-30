//! Controller input, independent of the VR runtime it comes from.

mod openvr;
mod ovr;

use std::{fmt, time::Duration};

/// Physical inputs on one controller. Each hand gets its own set of bits in
/// [`Inputs`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// A or X
    Primary,
    /// B or Y
    Secondary,
    Thumb,
    Trackpad,
    Trigger,
    Grip,
    Menu,
    Bumper,
    /// Face buttons beyond the first two (Steam Frame)
    Extra1,
    Extra2,
}

impl Input {
    /// In the order they are listed in a binding.
    pub const ALL: [Self; 10] = [
        Self::Trigger,
        Self::Grip,
        Self::Primary,
        Self::Secondary,
        Self::Extra1,
        Self::Extra2,
        Self::Thumb,
        Self::Trackpad,
        Self::Bumper,
        Self::Menu,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hand {
    Left,
    Right,
}

impl Hand {
    pub const BOTH: [Self; 2] = [Self::Left, Self::Right];
}

/// A set of inputs across both controllers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Inputs(u32);

impl Inputs {
    pub const NONE: Self = Self(0);

    pub const fn of(hand: Hand, input: Input) -> Self {
        Self(1 << (hand as u32 * 16 + input as u32))
    }

    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn iter(self) -> impl Iterator<Item = (Hand, Input)> {
        Input::ALL
            .into_iter()
            .flat_map(|input| Hand::BOTH.map(|hand| (hand, input)))
            .filter(move |&(hand, input)| self.contains(Self::of(hand, input)))
    }
}

pub const DEFAULT_BINDING: Inputs =
    Inputs::of(Hand::Left, Input::Thumb).with(Inputs::of(Hand::Right, Input::Thumb));

#[derive(Debug, Clone)]
pub struct InputError(pub String);

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

pub type Result<T> = std::result::Result<T, InputError>;

/// A connection to a VR runtime. Dropping it closes the connection.
pub trait Runtime: Send + Sync {
    fn headset(&self) -> String;

    /// Windows audio endpoint ID of the headset's microphone, if known.
    fn microphone_id(&self) -> Option<String> {
        None
    }

    fn poll_interval(&self) -> Duration;

    /// Everything currently held down.
    fn poll(&mut self) -> Result<Inputs>;

    fn input_name(&self, hand: Hand, input: Input) -> String {
        default_name(hand, input).to_string()
    }
}

/// Connects to SteamVR if it is running, otherwise to the Oculus runtime.
///
/// SteamVR goes first because an Oculus headset can be used through it, while
/// the Oculus runtime being installed says nothing about the headset in use.
pub fn connect() -> Result<Box<dyn Runtime>> {
    let steamvr = match openvr::OpenVr::new() {
        Ok(runtime) => return Ok(Box::new(runtime)),
        Err(error) => error,
    };

    let oculus = match ovr::Ovr::new() {
        Ok(runtime) => return Ok(Box::new(runtime)),
        Err(error) => error,
    };

    Err(InputError(format!(
        "Couldn't connect to a headset. Start SteamVR or the Meta/Oculus app, then retry.\n\n\
         SteamVR: {steamvr}\n\n\
         Oculus: {oculus}"
    )))
}

fn default_name(hand: Hand, input: Input) -> &'static str {
    match (hand, input) {
        (Hand::Left, Input::Primary) => "X",
        (Hand::Right, Input::Primary) => "A",
        (Hand::Left, Input::Secondary) => "Y",
        (Hand::Right, Input::Secondary) => "B",
        (Hand::Left, Input::Thumb) => "L Thumb",
        (Hand::Right, Input::Thumb) => "R Thumb",
        (Hand::Left, Input::Trackpad) => "L Trackpad",
        (Hand::Right, Input::Trackpad) => "R Trackpad",
        (Hand::Left, Input::Trigger) => "L Index Trigger",
        (Hand::Right, Input::Trigger) => "R Index Trigger",
        (Hand::Left, Input::Grip) => "L Hand Trigger",
        (Hand::Right, Input::Grip) => "R Hand Trigger",
        (Hand::Left, Input::Menu) => "L Menu",
        (Hand::Right, Input::Menu) => "R Menu",
        (Hand::Left, Input::Bumper) => "L Bumper",
        (Hand::Right, Input::Bumper) => "R Bumper",
        (Hand::Left, Input::Extra1) => "L Extra 1",
        (Hand::Right, Input::Extra1) => "R Extra 1",
        (Hand::Left, Input::Extra2) => "L Extra 2",
        (Hand::Right, Input::Extra2) => "R Extra 2",
    }
}
