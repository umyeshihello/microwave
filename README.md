# Microwave

<div align="center">
  <p>
    Control your microphone anywhere in VR, with SteamVR or Oculus/Meta headsets
  </p>
  <p>
    <img src="https://github.com/user-attachments/assets/44ca0938-7471-423f-9664-a0be33f3caa4" />
  </p>
  <a href="https://github.com/umyeshihello/microwave/releases/latest">Download here</a>
</div>

A fork of [skearya/microwave](https://github.com/skearya/microwave) that adds SteamVR support.

## Usage

1. Start SteamVR, or the Meta/Oculus app if you don't use SteamVR.
2. Start Microwave. If both are running, it uses SteamVR.
3. Pick **Mute / Unmute** or **Push To Talk**, then press both thumbsticks. **Set Bind** changes the buttons.

On Vive wands, press the trackpads instead of the thumbsticks.

## Controllers

These have default SteamVR bindings:

- Meta/Oculus Touch
- Valve Index
- Steam Frame
- HTC Vive wands, Vive Cosmos, Vive Focus 3/XR Elite
- Windows Mixed Reality, HP Reverb G2
- Pico
- PlayStation VR2 Sense
- Trackers set to a hand role

For anything else, bind the buttons yourself in SteamVR's controller binding settings while Microwave is running. The system button can't be used, because SteamVR reserves it.

## Building

On Windows, install [Rust](https://rustup.rs) with the MSVC toolchain and [LLVM](https://github.com/llvm/llvm-project/releases) (for bindgen), then run:

```
cargo build --profile release-opt
```

## Credits

Originally made by [skearya](https://github.com/skearya). Includes the [OpenVR SDK](https://github.com/ValveSoftware/openvr) ([license](openvr/LICENSE)) and LibOVR.
