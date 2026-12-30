OpenVR SDK 2.5.1, copied unmodified from https://github.com/ValveSoftware/openvr
(`src/`, `headers/openvr.h`, `headers/openvr_capi.h`, `LICENSE`) and linked
statically by `build.rs`.

This is deliberately not the newest SDK. The SDK version decides which interface
versions the app asks SteamVR for, and new SteamVR releases keep supporting the
old ones but not the other way round. 2.5.1 asks for `IVRSystem_022` and
`IVRInput_010`, so SteamVR installs that are a few years old work too.
