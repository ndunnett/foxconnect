use std::{env, path::PathBuf, process::Command};

fn main() {
    for path in [
        "../fc-app",
        "../fc-core",
        "../../Cargo.toml",
        "../../Cargo.lock",
    ] {
        println!("cargo::rerun-if-changed={path}");
    }

    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("dist");
    let status = Command::new("trunk")
        .current_dir("../fc-app")
        .env("CARGO_TARGET_DIR", "../../target/frontend")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .args(["build", "--skip-version-check", "--dist"])
        .arg(out)
        .status()
        .expect("failed to call Trunk");

    assert!(status.success(), "Trunk build failed");
}
