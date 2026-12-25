use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
pub const APP_ID: windows::core::PCWSTR = windows::core::w!("Iq0om.Breeze.Browser");
pub fn version(s: &str) -> Option<[u16; 3]> {
    let mut parts = s.split('.');
    let mut out = [0u16; 3];
    for item in &mut out {
        let p = parts.next()?;
        *item = p.parse().ok()?;
        if p != item.to_string() {
            return None;
        }
    }
    parts.next().is_none().then_some(out)
}
pub fn target(root: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(root.join("current.txt")).ok()?;
    let v = text.trim();
    version(v)?;
    let dir = root.join(v);
    let exe = dir.join("Breeze.exe");
    (exe.is_file() && dir.join("WebView2Loader.dll").is_file()).then_some(exe)
}
pub fn launch(exe: &Path) -> std::io::Result<()> {
    Command::new(exe)
        .args(std::env::args_os().skip(1))
        .spawn()
        .map(|_| ())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn follows_installed_marker() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for v in ["0.9.3", "0.9.4", "0.10.0"] {
            let dir = root.join(v);
            fs::create_dir(&dir).unwrap();
            fs::write(root.join("current.txt"), v).unwrap();
            fs::write(dir.join("Breeze.exe"), []).unwrap();
            assert!(target(root).is_none());
            fs::write(dir.join("WebView2Loader.dll"), []).unwrap();
            assert_eq!(target(root).unwrap(), dir.join("Breeze.exe"));
        }
        for s in [
            "",
            "..",
            "0.9.3\\..",
            "0.9.3/../0.9.4",
            "0.09.4",
            "9.4",
            "x.y.z",
        ] {
            assert!(version(s).is_none())
        }
    }
}
