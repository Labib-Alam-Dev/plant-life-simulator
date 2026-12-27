//! Builds the Blood package in `sim/` into a shared library and tells the crate where it is.

use std::{env, path::PathBuf, process::Command};

fn main() {
    let sim = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../sim");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let blood = env::var("BLOOD").unwrap_or_else(|_| "blood".into());
    println!("cargo:rerun-if-changed={}", sim.display());
    println!("cargo:rerun-if-env-changed=BLOOD");

    let name = match env::var("CARGO_CFG_TARGET_OS").unwrap().as_str() {
        "windows" => "plantsim.dll",
        "macos" => "libplantsim.dylib",
        _ => "libplantsim.so",
    };
    let library = out_dir.join(name);
    let status = Command::new(&blood)
        .current_dir(&sim)
        .args(["build", "plantsim", "--emit", "cdylib", "-o"])
        .arg(&library)
        .status()
        .unwrap_or_else(|e| panic!("could not run `{blood}`: {e}. Install Blood, or set BLOOD to its path"));
    assert!(status.success(), "the Blood build failed");
    println!("cargo:rustc-env=PLANTSIM_LIBRARY={}", library.display());
}
