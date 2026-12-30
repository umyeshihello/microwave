use std::fmt;

use windows::{
    core::{Result, GUID},
    Win32::{
        Devices::Properties::DEVPKEY_Device_FriendlyName,
        Foundation::PROPERTYKEY,
        Media::Audio::{
            eCapture, eConsole, Endpoints::IAudioEndpointVolume, IMMDevice, IMMDeviceEnumerator,
            MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
        },
        System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ},
    },
};

#[derive(Clone)]
pub struct Microphone {
    pub info: Info,
    pub muted: bool,
    volume: IAudioEndpointVolume,
}

/// Identifies a microphone. Names alone aren't unique.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub id: String,
    pub name: String,
}

impl fmt::Display for Info {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

impl Microphone {
    pub fn set_mute(&mut self, mute: bool) -> Result<()> {
        unsafe { self.volume.SetMute(mute, &GUID::zeroed())? };
        self.muted = mute;

        Ok(())
    }

    /// Picks up mute changes made outside of the app.
    pub fn refresh(&mut self) -> Result<()> {
        self.muted = unsafe { self.volume.GetMute()?.as_bool() };

        Ok(())
    }

    fn from_device(device: &IMMDevice) -> Result<Self> {
        unsafe {
            let volume = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)?;

            Ok(Self {
                info: Info {
                    id: device_id(device)?,
                    name: device
                        .OpenPropertyStore(STGM_READ)?
                        .GetValue(&PROPERTYKEY {
                            fmtid: DEVPKEY_Device_FriendlyName.fmtid,
                            pid: DEVPKEY_Device_FriendlyName.pid,
                        })?
                        .to_string(),
                },
                muted: volume.GetMute()?.as_bool(),
                volume,
            })
        }
    }
}

/// All usable microphones.
pub fn active() -> Result<Vec<Microphone>> {
    unsafe {
        let collection = enumerator()?.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;

        // A device can be unplugged halfway through, which shouldn't hide the rest
        Ok((0..collection.GetCount()?)
            .filter_map(|i| Microphone::from_device(&collection.Item(i).ok()?).ok())
            .collect())
    }
}

/// ID of the microphone Windows uses by default.
pub fn default_id() -> Result<String> {
    unsafe { device_id(&enumerator()?.GetDefaultAudioEndpoint(eCapture, eConsole)?) }
}

fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

fn device_id(device: &IMMDevice) -> Result<String> {
    unsafe {
        let id = device.GetId()?;
        let string = id.to_string();
        CoTaskMemFree(Some(id.0.cast_const().cast()));

        Ok(string?)
    }
}
