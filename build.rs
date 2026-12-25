use std::{path::PathBuf, process::Command};
fn main() {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    if std::env::var("TARGET").unwrap() == "x86_64-pc-windows-gnu" {
        println!("cargo:rerun-if-changed=breeze.ico");
        println!("cargo:rerun-if-changed=breeze.rc");
        let icon = out.join("icon.o");
        assert!(Command::new("windres")
            .args(["breeze.rc", "-O", "coff", "-o"])
            .arg(&icon)
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-arg={}", icon.display());
    }
    let mut filters = adblock::lists::FilterSet::new(false);
    for path in ["easylist.txt", "easyprivacy.txt"] {
        println!("cargo:rerun-if-changed={path}");
        let text = std::fs::read_to_string(path).unwrap();
        let version = text
            .lines()
            .find_map(|line| line.strip_prefix("! Version: "))
            .unwrap();
        let key = if path == "easylist.txt" {
            "EASY_VERSION"
        } else {
            "PRIVACY_VERSION"
        };
        println!("cargo:rustc-env={key}={version}");
        filters.add_filter_list(text, Default::default());
    }
    let engine = adblock::Engine::new_with_filter_set(filters);
    std::fs::write(out.join("filters.dat"), engine.serialize()).unwrap();
}
