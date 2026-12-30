use std::{env, path::Path};

fn main() {
    let root = env::var("CARGO_MANIFEST_DIR").unwrap();
    let root = Path::new(&root);

    // LibOVR (Oculus runtime), prebuilt static library.
    println!(
        "cargo:rustc-link-search=native={}",
        root.join("libovr/lib").display()
    );
    println!("cargo:rustc-link-lib=static=LibOVR");

    generate_bindings(
        bindgen::Builder::default().header(path(&root.join("libovr/headers/wrapper.h"))),
        "ovr_bindings.rs",
    );

    // OpenVR (SteamVR) loader, built from source so there is no DLL to ship.
    let src = root.join("openvr/src");
    let headers = root.join("openvr/headers");

    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .warnings(false)
        // CMake sets WIN32 by itself, and the sources rely on it
        .define("WIN32", None)
        .define("WIN64", None)
        .define("VR_API_PUBLIC", None)
        .define("OPENVR_BUILD_STATIC", None)
        .define("VRCORE_NO_PLATFORM", None)
        .define("_CRT_SECURE_NO_WARNINGS", None)
        .include(&src)
        .include(src.join("vrcore"))
        .include(&headers)
        .files(
            [
                "openvr_api_public.cpp",
                "jsoncpp.cpp",
                "vrcore/dirtools_public.cpp",
                "vrcore/envvartools_public.cpp",
                "vrcore/hmderrors_public.cpp",
                "vrcore/pathtools_public.cpp",
                "vrcore/sharedlibtools_public.cpp",
                "vrcore/strtools_public.cpp",
                "vrcore/vrpathregistry_public.cpp",
            ]
            .map(|file| src.join(file)),
        )
        .compile("openvr_api");

    println!("cargo:rustc-link-lib=shell32");
    println!("cargo:rerun-if-changed=openvr");

    generate_bindings(
        bindgen::Builder::default()
            .header(path(&headers.join("openvr_capi.h")))
            .clang_arg("-DOPENVR_API_NODLL")
            .prepend_enum_name(false)
            .allowlist_type("VR_IVR(System|Input)_FnTable|VREvent_t|EVR.*")
            .allowlist_var("IVR(System|Input)_Version|k_unTrackedDeviceIndex_Hmd"),
        "openvr_bindings.rs",
    );
}

fn generate_bindings(builder: bindgen::Builder, output: &str) {
    builder
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
        .generate()
        .unwrap_or_else(|error| panic!("unable to generate {output}: {error}"))
        .write_to_file(Path::new(&env::var("OUT_DIR").unwrap()).join(output))
        .unwrap_or_else(|error| panic!("unable to write {output}: {error}"));
}

fn path(path: &Path) -> &str {
    path.to_str().expect("path is not valid UTF-8")
}
