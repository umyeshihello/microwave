//! Default SteamVR bindings, written to disk because SteamVR only loads them
//! from files.

use std::{env, fs, io, path::PathBuf};

use serde_json::{json, Value};

use crate::input::Input;

pub const ACTION_SET: &str = "/actions/main";

pub fn action_path(input: Input) -> String {
    format!("{ACTION_SET}/in/{}", action(input).0)
}

/// Action name and its label in SteamVR's binding UI.
fn action(input: Input) -> (&'static str, &'static str) {
    match input {
        Input::Primary => ("primary", "A / X"),
        Input::Secondary => ("secondary", "B / Y"),
        Input::Thumb => ("thumb", "Thumbstick click"),
        Input::Trackpad => ("trackpad", "Trackpad press"),
        Input::Trigger => ("trigger", "Trigger"),
        Input::Grip => ("grip", "Grip"),
        Input::Menu => ("menu", "Menu"),
        Input::Bumper => ("bumper", "Bumper"),
        Input::Extra1 => ("extra1", "Extra button 1"),
        Input::Extra2 => ("extra2", "Extra button 2"),
    }
}

#[derive(Clone, Copy)]
enum Mode {
    Button,
    /// Analog trigger or grip
    Trigger,
    /// Grip that reads fully pulled while the controller is simply held, so only
    /// squeezing it should count
    Squeeze,
    Joystick,
    Trackpad,
}

use Mode::*;

type Source = (Input, &'static str, Mode);

struct Controller {
    controller_type: &'static str,
    both: &'static [Source],
    left: &'static [Source],
    right: &'static [Source],
}

const XY: &[Source] = &[
    (Input::Primary, "x", Button),
    (Input::Secondary, "y", Button),
];
const AB: &[Source] = &[
    (Input::Primary, "a", Button),
    (Input::Secondary, "b", Button),
];

/// Trigger, analog grip and a clickable stick, as on Touch controllers.
const STANDARD: &[Source] = &[
    (Input::Trigger, "trigger", Trigger),
    (Input::Grip, "grip", Trigger),
    (Input::Thumb, "joystick", Joystick),
];

/// No stick, so the trackpad stands in for it.
const VIVE_WAND: &[Source] = &[
    (Input::Trigger, "trigger", Trigger),
    (Input::Grip, "grip", Button),
    (Input::Thumb, "trackpad", Trackpad),
    (Input::Menu, "application_menu", Button),
];

// Input names come from the controller profiles and bindings that ship with
// SteamVR. The system button is left out because SteamVR uses it itself.
const CONTROLLERS: &[Controller] = &[
    // Meta / Oculus Touch
    Controller {
        controller_type: "oculus_touch",
        both: STANDARD,
        left: XY,
        right: AB,
    },
    // Valve Index
    Controller {
        controller_type: "knuckles",
        both: &[
            (Input::Trigger, "trigger", Trigger),
            (Input::Grip, "grip", Squeeze),
            (Input::Primary, "a", Button),
            (Input::Secondary, "b", Button),
            (Input::Thumb, "thumbstick", Joystick),
            (Input::Trackpad, "trackpad", Button),
        ],
        left: &[],
        right: &[],
    },
    // Steam Frame, with a d-pad on the left and four face buttons on the right
    Controller {
        controller_type: "frame_controller",
        both: &[
            (Input::Trigger, "trigger", Trigger),
            (Input::Grip, "grip", Trigger),
            (Input::Thumb, "thumbstick", Joystick),
            (Input::Bumper, "bumper", Button),
        ],
        left: &[
            (Input::Primary, "dpad_down", Button),
            (Input::Secondary, "dpad_right", Button),
            (Input::Extra1, "dpad_left", Button),
            (Input::Extra2, "dpad_up", Button),
            (Input::Menu, "view", Button),
        ],
        right: &[
            (Input::Primary, "a", Button),
            (Input::Secondary, "b", Button),
            (Input::Extra1, "x", Button),
            (Input::Extra2, "y", Button),
            (Input::Menu, "menu", Button),
        ],
    },
    Controller {
        controller_type: "vive_controller",
        both: VIVE_WAND,
        left: &[],
        right: &[],
    },
    // Trackers in a hand role, with buttons wired to their pogo pins
    Controller {
        controller_type: "vive_tracker_handed",
        both: &[
            (Input::Trigger, "trigger", Trigger),
            (Input::Grip, "grip", Button),
            (Input::Thumb, "thumb", Button),
            (Input::Menu, "application_menu", Button),
        ],
        left: &[],
        right: &[],
    },
    Controller {
        controller_type: "vive_cosmos_controller",
        both: STANDARD,
        left: XY,
        right: AB,
    },
    // Vive Focus 3 / XR Elite
    Controller {
        controller_type: "vive_focus3_controller",
        both: STANDARD,
        left: XY,
        right: AB,
    },
    // Windows Mixed Reality
    Controller {
        controller_type: "holographic_controller",
        both: &[
            (Input::Trigger, "trigger", Trigger),
            (Input::Grip, "grip", Button),
            (Input::Thumb, "joystick", Joystick),
            (Input::Trackpad, "trackpad", Trackpad),
            (Input::Menu, "application_menu", Button),
        ],
        left: &[],
        right: &[],
    },
    // HP Reverb G2
    Controller {
        controller_type: "hpmotioncontroller",
        both: STANDARD,
        left: XY,
        right: AB,
    },
    Controller {
        controller_type: "pico_controller",
        both: STANDARD,
        left: XY,
        right: AB,
    },
    Controller {
        controller_type: "playstation_vr2_sense",
        both: &[
            (Input::Trigger, "trigger_sensor", Trigger),
            (Input::Grip, "grip_sensor", Trigger),
            (Input::Thumb, "joystick", Joystick),
        ],
        left: &[
            (Input::Primary, "square", Button),
            (Input::Secondary, "triangle", Button),
            (Input::Menu, "create", Button),
        ],
        right: &[
            (Input::Primary, "cross", Button),
            (Input::Secondary, "circle", Button),
            (Input::Menu, "options", Button),
        ],
    },
];

fn action_manifest() -> Value {
    let mut localization = json!({
        "language_tag": "en_us",
        ACTION_SET: "Microphone controls",
    });

    for input in Input::ALL {
        localization[action_path(input)] = action(input).1.into();
    }

    json!({
        "default_bindings": CONTROLLERS.iter().map(|controller| json!({
            "controller_type": controller.controller_type,
            "binding_url": binding_file(controller),
        })).collect::<Vec<_>>(),
        "actions": Input::ALL.map(|input| json!({
            "name": action_path(input),
            "type": "boolean",
            "requirement": "optional",
        })),
        "action_sets": [{ "name": ACTION_SET, "usage": "leftright" }],
        "localization": [localization],
    })
}

fn binding_file(controller: &Controller) -> String {
    format!("bindings_{}.json", controller.controller_type)
}

fn bindings(controller: &Controller) -> Value {
    let hand = |name, own: &[Source]| -> Vec<Value> {
        controller
            .both
            .iter()
            .chain(own)
            .map(|&input| source(name, input))
            .collect()
    };

    let sources = [
        hand("left", controller.left),
        hand("right", controller.right),
    ]
    .concat();

    json!({
        "action_manifest_version": 0,
        "controller_type": controller.controller_type,
        "name": "Microwave default",
        "description": "Lets Microwave see every button",
        "bindings": {
            ACTION_SET: { "sources": sources },
        },
    })
}

fn source(hand: &str, (input, name, mode): Source) -> Value {
    // Button bindings vibrate the controller on every click unless told not to
    let (mode, parameters) = match mode {
        Button => ("button", json!({ "haptic_amplitude": "0" })),
        Trigger => (
            "button",
            json!({
                "haptic_amplitude": "0",
                "click_activate_threshold": "0.85",
                "click_deactivate_threshold": "0.75",
            }),
        ),
        Squeeze => (
            "button",
            json!({
                "haptic_amplitude": "0",
                "force_input": "force",
                "click_activate_threshold": "0.5",
                "click_deactivate_threshold": "0.4",
            }),
        ),
        Joystick => ("joystick", json!({})),
        Trackpad => ("trackpad", json!({})),
    };

    json!({
        "path": format!("/user/hand/{hand}/input/{name}"),
        "mode": mode,
        "parameters": parameters,
        "inputs": { "click": { "output": action_path(input) } },
    })
}

/// Writes the manifest and bindings, returning the path of the manifest.
pub fn write() -> io::Result<PathBuf> {
    let dir = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("Microwave")
        .join("steamvr");

    fs::create_dir_all(&dir)?;

    for controller in CONTROLLERS {
        fs::write(
            dir.join(binding_file(controller)),
            format!("{:#}", bindings(controller)),
        )?;
    }

    let manifest = dir.join("actions.json");
    fs::write(&manifest, format!("{:#}", action_manifest()))?;

    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn default_binding_works_on_every_controller() {
        for controller in CONTROLLERS {
            assert!(
                controller.both.iter().any(|s| s.0 == Input::Thumb),
                "{} can't use the default binding",
                controller.controller_type
            );
        }
    }

    #[test]
    fn inputs_are_bound_once_per_hand() {
        for controller in CONTROLLERS {
            for own in [controller.left, controller.right] {
                let mut inputs = HashSet::new();
                let mut paths = HashSet::new();

                for &(input, path, _) in controller.both.iter().chain(own) {
                    assert!(inputs.insert(action_path(input)));
                    assert!(paths.insert(path));
                }
            }
        }
    }
}
