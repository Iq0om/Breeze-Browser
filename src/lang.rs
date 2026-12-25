use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
pub const AR: i32 = 20141;
pub const EN: i32 = 20142;
static ENGLISH: AtomicBool = AtomicBool::new(false);
pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}
pub fn pick<T>(ar: T, en: T) -> T {
    if english() {
        en
    } else {
        ar
    }
}
pub fn load(dir: &Path) {
    ENGLISH.store(read(dir), Ordering::Relaxed)
}
fn read(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("language")).is_ok_and(|s| s.trim() == "en")
}
fn save(dir: &Path, en: bool) -> std::io::Result<()> {
    std::fs::write(dir.join("language"), if en { "en" } else { "ar" })
}
pub fn select(dir: &Path, id: i32) -> std::io::Result<()> {
    save(dir, id == EN)?;
    ENGLISH.store(id == EN, Ordering::Relaxed);
    Ok(())
}
#[test]
fn persistence() {
    let d = tempfile::tempdir().unwrap();
    assert!(!read(d.path()));
    for en in [true, false] {
        save(d.path(), en).unwrap();
        assert_eq!(read(d.path()), en);
    }
}
