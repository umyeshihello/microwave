//! Oculus runtime (LibOVR) input.

mod bindings {
    #![allow(warnings)]
    include!(concat!(env!("OUT_DIR"), "/ovr_bindings.rs"));
}

use std::{ffi::c_char, time::Duration};

use bindings::*;

use super::{Hand, Input, InputError, Inputs, Result, Runtime};

const BUTTONS: [(ovrButton_, Hand, Input); 7] = [
    (ovrButton__ovrButton_A, Hand::Right, Input::Primary),
    (ovrButton__ovrButton_B, Hand::Right, Input::Secondary),
    (ovrButton__ovrButton_X, Hand::Left, Input::Primary),
    (ovrButton__ovrButton_Y, Hand::Left, Input::Secondary),
    (ovrButton__ovrButton_LThumb, Hand::Left, Input::Thumb),
    (ovrButton__ovrButton_RThumb, Hand::Right, Input::Thumb),
    (ovrButton__ovrButton_Enter, Hand::Left, Input::Menu),
];

// Separate thresholds so a trigger resting near one of them doesn't flicker.
const TRIGGER_PRESS: f32 = 0.85;
const TRIGGER_RELEASE: f32 = 0.75;

pub struct Ovr {
    session: ovrSession,
    headset: String,
    refresh_rate: f32,
    held: Inputs,
}

// The session isn't tied to the thread that created it, and it is only used
// through `&mut self`.
unsafe impl Send for Ovr {}
unsafe impl Sync for Ovr {}

impl Ovr {
    pub fn new() -> Result<Self> {
        unsafe {
            let params = ovrInitParams {
                Flags: ovrInitFlags__ovrInit_Invisible as u32,
                ..std::mem::zeroed()
            };

            check(ovr_Initialize(&params))?;

            let mut session: ovrSession = std::ptr::null_mut();
            let mut luid: ovrGraphicsLuid = std::mem::zeroed();

            // Reads the error before `ovr_Shutdown` discards it
            if let Err(error) = check(ovr_Create(&mut session, &mut luid)) {
                ovr_Shutdown();
                return Err(error);
            }

            let desc = ovr_GetHmdDesc(session);

            Ok(Self {
                session,
                headset: string_from(&desc.ProductName),
                refresh_rate: desc.DisplayRefreshRate,
                held: Inputs::NONE,
            })
        }
    }
}

impl Runtime for Ovr {
    fn headset(&self) -> String {
        self.headset.clone()
    }

    fn poll_interval(&self) -> Duration {
        // The refresh rate is 0 while no headset is attached
        let rate = if self.refresh_rate >= 1.0 {
            self.refresh_rate
        } else {
            90.0
        };

        Duration::from_secs_f32(1.0 / rate)
    }

    fn poll(&mut self) -> Result<Inputs> {
        let state = unsafe {
            let mut state: ovrInputState = std::mem::zeroed();
            check(ovr_GetInputState(
                self.session,
                ovrControllerType__ovrControllerType_Touch,
                &mut state,
            ))?;
            state
        };

        let mut held = Inputs::NONE;

        for (button, hand, input) in BUTTONS {
            if state.Buttons & button as u32 != 0 {
                held = held.with(Inputs::of(hand, input));
            }
        }

        for (values, input) in [
            (state.IndexTrigger, Input::Trigger),
            (state.HandTrigger, Input::Grip),
        ] {
            for (value, hand) in values.into_iter().zip(Hand::BOTH) {
                let trigger = Inputs::of(hand, input);
                let threshold = if self.held.contains(trigger) {
                    TRIGGER_RELEASE
                } else {
                    TRIGGER_PRESS
                };

                if value > threshold {
                    held = held.with(trigger);
                }
            }
        }

        self.held = held;

        Ok(held)
    }

    fn input_name(&self, hand: Hand, input: Input) -> String {
        // Touch controllers only have one menu button
        if input == Input::Menu {
            "Menu".to_string()
        } else {
            super::default_name(hand, input).to_string()
        }
    }
}

impl Drop for Ovr {
    fn drop(&mut self) {
        unsafe {
            ovr_Destroy(self.session);
            ovr_Shutdown();
        }
    }
}

fn check(result: ovrResult) -> Result<()> {
    if result >= 0 {
        return Ok(());
    }

    let info = unsafe {
        let mut info: ovrErrorInfo = std::mem::zeroed();
        ovr_GetLastErrorInfo(&mut info);
        info
    };

    let reason = string_from(&info.ErrorString);

    Err(InputError(if reason.is_empty() {
        format!("error {result}")
    } else {
        format!("{reason} (error {result})")
    }))
}

fn string_from(chars: &[c_char]) -> String {
    let bytes: Vec<u8> = chars
        .iter()
        .map(|&c| c as u8)
        .take_while(|&c| c != 0)
        .collect();

    String::from_utf8_lossy(&bytes).into_owned()
}
