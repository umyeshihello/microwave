//! SteamVR (OpenVR) input.
//!
//! Every button is exposed to SteamVR as an action with default bindings for the
//! controllers in [`manifest`], so SteamVR handles the differences between
//! controllers and users can remap anything in its binding UI.

mod manifest;

mod bindings {
    #![allow(warnings)]
    include!(concat!(env!("OUT_DIR"), "/openvr_bindings.rs"));
}

use std::{
    collections::HashMap,
    ffi::{c_char, c_void, CStr, CString},
    mem::size_of,
    time::Duration,
};

use bindings::*;

use super::{default_name, Hand, Input, InputError, Inputs, Result, Runtime};

// Defined by the loader in `openvr/src`. The C header has these commented out.
extern "C" {
    fn VR_InitInternal2(
        error: *mut EVRInitError,
        application_type: EVRApplicationType,
        startup_info: *const c_char,
    ) -> u32;
    fn VR_ShutdownInternal();
    fn VR_GetGenericInterface(version: *const c_char, error: *mut EVRInitError) -> *mut c_void;
    fn VR_GetVRInitErrorAsEnglishDescription(error: EVRInitError) -> *const c_char;
}

/// Shuts OpenVR down when dropped, including when connecting fails halfway.
struct Session;

impl Drop for Session {
    fn drop(&mut self) {
        unsafe { VR_ShutdownInternal() }
    }
}

pub struct OpenVr {
    system: &'static VR_IVRSystem_FnTable,
    input: &'static VR_IVRInput_FnTable,
    action_set: VRActionSetHandle_t,
    actions: Vec<(Input, VRActionHandle_t)>,
    hands: [(Hand, VRInputValueHandle_t); 2],
    held: Inputs,
    /// What SteamVR calls the inputs that have been pressed so far.
    names: HashMap<(u8, u8), String>,
    _session: Session,
}

impl OpenVr {
    pub fn new() -> Result<Self> {
        let session = unsafe {
            let mut error = EVRInitError_VRInitError_None;

            // Background apps connect to a running SteamVR but never start it
            VR_InitInternal2(
                &mut error,
                EVRApplicationType_VRApplication_Background,
                std::ptr::null(),
            );
            check_init(error)?;

            Session
        };

        let system: &VR_IVRSystem_FnTable = unsafe { interface(IVRSystem_Version)? };
        let input: &VR_IVRInput_FnTable = unsafe { interface(IVRInput_Version)? };

        let manifest = manifest::write()
            .map_err(|error| InputError(format!("couldn't write input bindings: {error}")))?;
        let manifest = c_string(&manifest.to_string_lossy());

        check("loading input bindings", unsafe {
            input.SetActionManifestPath.unwrap()(manifest.as_ptr().cast_mut())
        })?;

        let action_set = handle(manifest::ACTION_SET, input.GetActionSetHandle.unwrap())?;

        let actions = Input::ALL
            .into_iter()
            .map(|action| {
                let path = manifest::action_path(action);
                Ok((action, handle(&path, input.GetActionHandle.unwrap())?))
            })
            .collect::<Result<_>>()?;

        let hand = |path| handle(path, input.GetInputSourceHandle.unwrap());

        Ok(Self {
            system,
            input,
            action_set,
            actions,
            hands: [
                (Hand::Left, hand("/user/hand/left")?),
                (Hand::Right, hand("/user/hand/right")?),
            ],
            held: Inputs::NONE,
            names: HashMap::new(),
            _session: session,
        })
    }

    fn headset_property(&self, property: ETrackedDeviceProperty) -> Option<String> {
        let mut buffer = [0u8; 1024];
        let mut error = ETrackedPropertyError_TrackedProp_Success;

        unsafe {
            self.system.GetStringTrackedDeviceProperty.unwrap()(
                k_unTrackedDeviceIndex_Hmd,
                property,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut error,
            );
        }

        (error == ETrackedPropertyError_TrackedProp_Success)
            .then(|| string_from(&buffer))
            .filter(|value| !value.is_empty())
    }

    fn check_events(&self) -> Result<()> {
        unsafe {
            let mut event: VREvent_t = std::mem::zeroed();

            while self.system.PollNextEvent.unwrap()(&mut event, size_of::<VREvent_t>() as u32) {
                if event.eventType == EVREventType_VREvent_Quit as u32 {
                    // SteamVR kills apps that don't disconnect in time
                    self.system.AcknowledgeQuit_Exiting.unwrap()();

                    return Err(InputError("SteamVR was closed".to_string()));
                }
            }
        }

        Ok(())
    }

    fn origin_name(&self, origin: VRInputValueHandle_t) -> Option<String> {
        let mut buffer = [0u8; 256];

        let error = unsafe {
            self.input.GetOriginLocalizedName.unwrap()(
                origin,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                EVRInputStringBits_VRInputString_Hand
                    | EVRInputStringBits_VRInputString_InputSource,
            )
        };

        (error == EVRInputError_VRInputError_None)
            .then(|| readable(&string_from(&buffer)))
            .filter(|name| !name.is_empty())
    }
}

/// SteamVR has no proper names for some inputs and returns their path instead,
/// e.g. "Right Hand /input/grip_sensor" on PS VR2 controllers.
fn readable(name: &str) -> String {
    let Some((hand, input)) = name.split_once("/input/") else {
        return name.to_string();
    };

    let words = input
        .trim_end_matches("_sensor")
        .split('_')
        .filter_map(|word| {
            let mut chars = word.chars();
            Some(chars.next()?.to_uppercase().chain(chars).collect())
        });

    hand.split_whitespace()
        .map(String::from)
        .chain(words)
        .collect::<Vec<String>>()
        .join(" ")
}

impl Runtime for OpenVr {
    fn headset(&self) -> String {
        let maker = self.headset_property(ETrackedDeviceProperty_Prop_ManufacturerName_String);
        let model = self.headset_property(ETrackedDeviceProperty_Prop_ModelNumber_String);

        match (maker, model) {
            (Some(maker), Some(model)) if !model.starts_with(&maker) => format!("{maker} {model}"),
            (_, Some(model)) => model,
            (Some(maker), None) => maker,
            (None, None) => "SteamVR".to_string(),
        }
    }

    fn microphone_id(&self) -> Option<String> {
        self.headset_property(ETrackedDeviceProperty_Prop_Audio_DefaultRecordingDeviceId_String)
    }

    fn poll_interval(&self) -> Duration {
        Duration::from_millis(11)
    }

    fn poll(&mut self) -> Result<Inputs> {
        self.check_events()?;

        let mut active: VRActiveActionSet_t = unsafe { std::mem::zeroed() };
        active.ulActionSet = self.action_set;

        check("reading controllers", unsafe {
            self.input.UpdateActionState.unwrap()(
                &mut active,
                size_of::<VRActiveActionSet_t>() as u32,
                1,
            )
        })?;

        let mut held = Inputs::NONE;

        for &(input, action) in &self.actions {
            for (hand, device) in self.hands {
                let mut data: InputDigitalActionData_t = unsafe { std::mem::zeroed() };

                // Fails while the controller is off, which isn't fatal
                let error = unsafe {
                    self.input.GetDigitalActionData.unwrap()(
                        action,
                        &mut data,
                        size_of::<InputDigitalActionData_t>() as u32,
                        device,
                    )
                };

                if error != EVRInputError_VRInputError_None || !data.bActive || !data.bState {
                    continue;
                }

                let pressed = Inputs::of(hand, input);

                if !self.held.contains(pressed) {
                    if let Some(name) = self.origin_name(data.activeOrigin) {
                        self.names.insert((hand as u8, input as u8), name);
                    }
                }

                held = held.with(pressed);
            }
        }

        self.held = held;

        Ok(held)
    }

    fn input_name(&self, hand: Hand, input: Input) -> String {
        self.names
            .get(&(hand as u8, input as u8))
            .cloned()
            .unwrap_or_else(|| default_name(hand, input).to_string())
    }
}

/// `T` must be the function table type for `version`.
unsafe fn interface<T>(version: &[u8]) -> Result<&'static T> {
    let version = string_from(version);
    let name = c_string(&format!("FnTable:{version}"));
    let mut error = EVRInitError_VRInitError_None;
    let table = VR_GetGenericInterface(name.as_ptr(), &mut error);

    check_init(error)?;

    // The tables live inside SteamVR's client library, which stays loaded until
    // `Session` is dropped
    table
        .cast::<T>()
        .as_ref()
        .ok_or_else(|| InputError(format!("{version} is not available")))
}

fn handle(
    path: &str,
    get: unsafe extern "C" fn(*mut c_char, *mut u64) -> EVRInputError,
) -> Result<u64> {
    let mut handle = 0;
    let c_path = c_string(path);

    check(path, unsafe {
        get(c_path.as_ptr().cast_mut(), &mut handle)
    })?;

    Ok(handle)
}

fn check(context: &str, error: EVRInputError) -> Result<()> {
    if error == EVRInputError_VRInputError_None {
        Ok(())
    } else {
        Err(InputError(format!("{context} failed (error {error})")))
    }
}

fn check_init(error: EVRInitError) -> Result<()> {
    if error == EVRInitError_VRInitError_None {
        return Ok(());
    }

    if error == EVRInitError_VRInitError_Init_NoServerForBackgroundApp {
        return Err(InputError("not running".to_string()));
    }

    let description = unsafe { CStr::from_ptr(VR_GetVRInitErrorAsEnglishDescription(error)) };

    Err(InputError(description.to_string_lossy().into_owned()))
}

fn c_string(string: &str) -> CString {
    CString::new(string).expect("string contains a NUL byte")
}

fn string_from(buffer: &[u8]) -> String {
    CStr::from_bytes_until_nul(buffer)
        .map(|string| string.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::readable;

    #[test]
    fn cleans_up_raw_input_paths() {
        assert_eq!(readable("Left Hand X Button"), "Left Hand X Button");
        assert_eq!(readable("Right Hand /input/cross"), "Right Hand Cross");
        assert_eq!(readable("Left Hand /input/grip_sensor"), "Left Hand Grip");
        assert_eq!(readable("Left Hand /input/dpad_up"), "Left Hand Dpad Up");
    }
}
