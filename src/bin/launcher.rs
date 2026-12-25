#![windows_subsystem = "windows"]
#[path = "../routing.rs"]
mod routing;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use windows::{
    core::{w, Interface, HSTRING},
    Win32::{
        Foundation::PROPERTYKEY,
        System::{
            Com::{StructuredStorage::PROPVARIANT, *},
            Variant::VT_LPWSTR,
        },
        UI::{
            Shell::{PropertiesSystem::IPropertyStore, *},
            WindowsAndMessaging::*,
        },
    },
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn ours(root: &Path, target: &Path) -> bool {
    let Some(dir) = target.parent() else {
        return false;
    };
    let equal = |a: &Path, b: &Path| a.as_os_str().eq_ignore_ascii_case(b.as_os_str());
    if equal(target, &root.join("BreezeLauncher.exe")) {
        return true;
    }
    if !target
        .file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case("Breeze.exe"))
    {
        return false;
    }
    equal(dir, root)
        || (dir.parent().is_some_and(|p| equal(p, root))
            && dir
                .file_name()
                .and_then(|s| s.to_str())
                .and_then(routing::version)
                .is_some())
}
unsafe fn update_link(file: &Path, root: &Path) -> Result<bool> {
    if fs::symlink_metadata(file)?.file_type().is_symlink() {
        return Ok(false);
    }
    let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
    let storage: IPersistFile = link.cast()?;
    let filename = HSTRING::from(file.as_os_str());
    storage.Load(&filename, STGM_READWRITE)?;
    let mut buf = [0u16; 32768];
    link.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
    let dest = String::from_utf16(&buf[..buf.iter().position(|v| *v == 0).unwrap_or(buf.len())])?;
    if !ours(root, Path::new(&dest)) {
        return Ok(false);
    }
    let exe = HSTRING::from(root.join("BreezeLauncher.exe").as_os_str());
    link.SetPath(&exe)?;
    link.SetWorkingDirectory(&HSTRING::from(root.as_os_str()))?;
    link.SetIconLocation(&exe, 0)?;
    let props: IPropertyStore = link.cast()?;
    let key = PROPERTYKEY {
        fmtid: windows::core::GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
        pid: 5,
    };
    let mut value = PROPVARIANT::default();
    let inner = &mut *value.Anonymous.Anonymous;
    inner.vt = VT_LPWSTR;
    inner.Anonymous.pwszVal = SHStrDupW(routing::APP_ID)?;
    props.SetValue(&key, &value)?;
    props.Commit()?;
    storage.Save(&filename, true)?;
    SHChangeNotify(
        SHCNE_UPDATEITEM,
        SHCNF_PATHW,
        Some(filename.as_ptr().cast()),
        None,
    );
    Ok(true)
}
unsafe fn folder(id: &windows::core::GUID) -> Result<PathBuf> {
    let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
    let text = path.to_string();
    CoTaskMemFree(Some(path.0.cast()));
    Ok(text?.into())
}
unsafe fn migrate(root: &Path) {
    if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
        return;
    }
    for id in [&FOLDERID_Desktop, &FOLDERID_Programs] {
        if let Ok(dir) = folder(id) {
            let _ = update_link(&dir.join("Breeze.lnk"), root);
        }
    }
    if let Ok(pin) = folder(&FOLDERID_UserPinned) {
        if let Ok(entries) = fs::read_dir(pin.join("TaskBar")) {
            for f in entries.flatten() {
                let p = f.path();
                if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                    let _ = update_link(&p, root);
                }
            }
        }
    }
    CoUninitialize();
}
fn run() -> Result<()> {
    let exe = std::env::current_exe()?;
    let root = exe.parent().ok_or("missing install folder")?;
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new("--finish-breeze-install"))
    {
        let v = env!("CARGO_PKG_VERSION");
        if !root.join(v).join("Breeze.exe").is_file()
            || !root.join(v).join("WebView2Loader.dll").is_file()
        {
            return Err("missing browser files".into());
        }
        let mut file = tempfile::NamedTempFile::new_in(root)?;
        file.write_all(v.as_bytes())?;
        file.as_file().sync_all()?;
        file.persist(root.join("current.txt"))?;
        unsafe { migrate(root) }
        return Ok(());
    }
    routing::launch(&routing::target(root).ok_or("invalid release")?)?;
    Ok(())
}
fn main() {
    if run().is_err() {
        if std::env::args_os().nth(1).as_deref()
            != Some(std::ffi::OsStr::new("--finish-breeze-install"))
        {
            unsafe {
                MessageBoxW(
                    None,
                    w!("تعذّر فتح Breeze. أعد تثبيت أحدث نسخة من المتصفح."),
                    w!("Breeze"),
                    MB_ICONERROR,
                );
            }
        }
        std::process::exit(1);
    }
}
#[test]
fn scope() {
    let r = Path::new(r"C:\Users\Test\Programs\Breeze");
    for s in [
        r"0.9.1\Breeze.exe",
        r"0.9.3\breeze.exe",
        "Breeze.exe",
        "BreezeLauncher.exe",
    ] {
        assert!(ours(r, &r.join(s)))
    }
    for s in [
        r"Elsewhere\Breeze.exe",
        r"0.9.3\Other.exe",
        r"C:\Other\0.9.1\Breeze.exe",
    ] {
        assert!(!ours(r, &r.join(s)))
    }
}

#[test]
fn migration_preserves_args() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        for (name, target, expect) in [
            ("Renamed.lnk", "0.9.1\\Breeze.exe", true),
            ("Breeze.lnk", "Other.exe", false),
        ] {
            let file = root.join(name);
            let path = HSTRING::from(file.as_os_str());
            let app = root.join(target);
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(app.as_os_str()))?;
            link.SetArguments(w!("https://example.org/page?q=test"))?;
            link.cast::<IPersistFile>()?.Save(&path, true)?;
            assert_eq!(update_link(&file, root)?, expect);
            let read: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            read.cast::<IPersistFile>()?.Load(&path, STGM_READ)?;
            let mut buf = [0u16; 1024];
            read.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
            let dest = String::from_utf16(&buf[..buf.iter().position(|c| *c == 0).unwrap()])?;
            assert_eq!(
                PathBuf::from(dest),
                if expect {
                    root.join("BreezeLauncher.exe")
                } else {
                    app
                }
            );
            read.GetArguments(&mut buf)?;
            assert_eq!(
                String::from_utf16(&buf[..buf.iter().position(|c| *c == 0).unwrap()])?,
                "https://example.org/page?q=test"
            );
        }
        CoUninitialize();
    }
    Ok(())
}
