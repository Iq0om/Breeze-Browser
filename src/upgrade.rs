use super::{updates::download, Fallible};
use base64::{engine::general_purpose::STANDARD, Engine};
use ring::{digest, signature};
use std::{
    fs,
    io::{Read, Write},
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    path::Path,
    process::Command,
    time::Duration,
};

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const KEY: &str =
    "BGGIpimNatjLjDijJViSl3T4TF4k8/hlcIcI105KHFn7Bip4Ujjj+MQ31mWwQMDMG3av2OOAx/GTsRVEvCW57zU=";
const REPO: &str = "Iq0om/Breeze-Browser";
const LIMIT: usize = 64 * 1024 * 1024;

fn version(s: &str) -> Fallible<[u16; 3]> {
    let mut v = [0; 3];
    let mut it = s.split('.');
    for n in &mut v {
        let part = it.next().ok_or("missing component")?;
        *n = part.parse()?;
        if n.to_string() != part {
            return Err("invalid version".into());
        }
    }
    if it.next().is_some() {
        return Err("invalid tag".into());
    }
    Ok(v)
}
fn verify(v: &str, bytes: &[u8], sig: &[u8]) -> Fallible<()> {
    let hash = digest::digest(&digest::SHA256, bytes);
    let msg = format!("Breeze/windows-x64/{v}/{}", STANDARD.encode(hash.as_ref()));
    signature::UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_FIXED, STANDARD.decode(KEY)?)
        .verify(msg.as_bytes(), sig)
        .map_err(|_| "update signature mismatch".into())
}
fn latest() -> Fallible<String> {
    let data = download(
        "api.github.com",
        &format!("/repos/{REPO}/releases/latest"),
        1024 * 1024,
        false,
    )?;
    let r: serde_json::Value = serde_json::from_slice(&data)?;
    if r["draft"] != false || r["prerelease"] != false {
        return Err("not stable".into());
    }
    let v = r["tag_name"]
        .as_str()
        .and_then(|s| s.strip_prefix('v'))
        .ok_or("tag")?;
    version(v)?;
    Ok(v.into())
}
fn fetch(v: &str) -> Fallible<(Vec<u8>, Vec<u8>)> {
    version(v)?;
    let path = format!("/{REPO}/releases/download/v{v}/Breeze-Setup-{v}-x64.exe");
    let sig = download("github.com", &format!("{path}.sig"), 64, true)?;
    if sig.len() != 64 {
        return Err("invalid signature size".into());
    }
    let bytes = download("github.com", &path, LIMIT, true)?;
    verify(v, &bytes, &sig)?;
    Ok((bytes, sig))
}
fn active(root: &Path) -> bool {
    fs::read_to_string(root.join("current.txt")).is_ok_and(|s| s.trim() == CURRENT)
}
fn check(root: &Path, manual: bool) -> Fallible<()> {
    let _lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .share_mode(0)
        .open(root.join("update.lock"))?;
    if !active(root) {
        return Ok(());
    }
    let stamp = root.join("last-check");
    if !manual
        && fs::metadata(&stamp)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age < Duration::from_secs(6 * 3600))
    {
        return Ok(());
    }
    let v = latest()?;
    if version(&v)? > version(CURRENT)? {
        if manual {
            *STATE.lock().unwrap() = (
                "busy",
                local_format!(
                    "جارٍ تنزيل الإصدار {v} والتحقق من توقيعه…",
                    "Downloading {v} and verifying signature…"
                ),
            );
        }
        let (bytes, sig) = fetch(&v)?;
        let dir = tempfile::tempdir_in(root)?;
        let file = dir.path().join("setup.exe");
        fs::File::create_new(&file)?.write_all(&bytes)?;
        drop(bytes);
        // Deny writes and replacement while verifying and launching the staged file.
        let mut pinned = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&file)?;
        let mut disk = Vec::new();
        (&mut pinned)
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut disk)?;
        verify(&v, &disk, &sig)?;
        drop(disk);
        if !active(root) {
            return Ok(());
        }
        let status = Command::new(&file)
            .current_dir(dir.path())
            .arg("/S")
            .creation_flags(0x08000000)
            .status()?;
        if !status.success() || fs::read_to_string(root.join("current.txt"))?.trim() != v {
            return Err("installation failed".into());
        }
    }
    fs::write(stamp, v)?;
    Ok(())
}
pub fn start() {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let root = Path::new(&local).join("Programs\\Breeze");
    if std::env::current_exe().ok().as_deref()
        != Some(root.join(CURRENT).join("Breeze.exe").as_path())
    {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(5));
        while active(&root) {
            let _ = check(&root, false);
            std::thread::sleep(Duration::from_secs(3600));
        }
    });
}
static STATE: std::sync::Mutex<(&str, String)> = std::sync::Mutex::new(("idle", String::new()));
pub fn installed() -> Option<std::path::PathBuf> {
    let root = Path::new(&std::env::var_os("LOCALAPPDATA")?).join("Programs\\Breeze");
    (std::env::current_exe().ok()? == root.join(CURRENT).join("Breeze.exe")).then_some(root)
}
fn pending(root: &Path) -> Option<String> {
    let s = fs::read_to_string(root.join("current.txt")).ok()?;
    let v = s.trim();
    (version(v).ok()? > version(CURRENT).ok()? && root.join(v).join("Breeze.exe").is_file())
        .then(|| v.to_string())
}
pub fn state() -> String {
    let mut value = STATE.lock().unwrap().clone();
    if value.0 != "busy" {
        if let Some(v) = installed().and_then(|root| pending(&root)) {
            value = (
                "ready",
                local_format!("الإصدار {v} جاهز للتشغيل", "Version {v} is ready"),
            );
        } else if value.0 == "idle" {
            value.1 = crate::lang::pick("تحديثات المتصفح", "Browser updates").into();
        }
    }
    serde_json::to_string(&value).unwrap()
}
pub fn manual() {
    let mut s = STATE.lock().unwrap();
    if s.0 == "busy" {
        return;
    }
    *s = (
        "busy",
        crate::lang::pick("جارٍ البحث عن تحديثات…", "Checking for updates…").into(),
    );
    drop(s);
    std::thread::spawn(|| {
        let result = (|| -> Fallible<(&'static str, String)> {
            if let Some(root) = installed() {
                if pending(&root).is_none() {
                    if !active(&root) {
                        return Err("missing installation".into());
                    }
                    check(&root, true)?;
                }
            } else {
                let v = latest()?;
                if version(&v)? > version(CURRENT)? {
                    return Ok((
                        "portable",
                        local_format!(
                            "يتوفر الإصدار {v} للتحميل اليدوي للنسخة المحمولة",
                            "Version {v} is available for manual download"
                        ),
                    ));
                }
            }
            Ok((
                "current",
                crate::lang::pick("أنت تستخدم أحدث إصدار من Breeze", "Breeze is up to date").into(),
            ))
        })();
        *STATE.lock().unwrap() = result.unwrap_or_else(|_| {
            (
                "error",
                crate::lang::pick(
                    "تعذّر إكمال التحديث. تحقق من الاتصال أو أعد المحاولة بعد انتهاء الفحص التلقائي.",
                    "Update failed. Check your connection or retry after the automatic check.",
                )
                .into(),
            )
        });
    });
}
#[cfg(test)]
#[test]
fn restart_only_for_new_installed_version() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    for tag in [CURRENT, "0.1.0", "../outside", "99.1.0"] {
        fs::write(root.join("current.txt"), tag).unwrap();
        assert!(pending(root).is_none());
    }
    fs::create_dir(root.join("99.1.0")).unwrap();
    fs::write(root.join("99.1.0/Breeze.exe"), []).unwrap();
    assert_eq!(pending(root).as_deref(), Some("99.1.0"));
}
pub unsafe fn restart(b: &super::Browser) -> Fallible<()> {
    use super::*;
    let root = installed().ok_or(crate::lang::pick(
        "هذه النسخة غير مثبّتة",
        "This copy is not installed",
    ))?;
    let v = pending(&root).ok_or(crate::lang::pick("التحديث غير جاهز", "Update not ready"))?;
    if MessageBoxW(Some(b.hwnd),crate::lang::pick(w!("هل تريد إعادة تشغيل Breeze؟ ستُفتح روابط التبويبات العادية مجددًا. احفظ عملك أولًا، فالتبويبات الخاصة والملفات المحلية والنماذج غير المحفوظة لن تُستعاد."),w!("Restart Breeze? Save your work first. Regular tab URLs will reopen. Private tabs, local files and unsaved forms will not be restored.")),w!("Breeze"),MB_YESNO|MB_DEFBUTTON2)!=IDYES{return Ok(())}
    let mut urls = Vec::new();
    let mut selected = 0;
    for (i, t) in b.tabs.borrow().iter().enumerate() {
        let p = &t.page;
        let url = p.url.borrow();
        if !p.private && guard::permitted(&url) && (p.safe_get.get() || p.discarded.get()) {
            if i == b.index.get() {
                selected = urls.len()
            }
            urls.push(url.clone());
        }
    }
    let data = vault::seal_tabs(&serde_json::to_string(&(selected, urls))?)?;
    if data.encode_utf16().count() > 32000 {
        return Err(crate::lang::pick(
            "روابط التبويبات طويلة جدًا. أغلق بعض التبويبات ثم أعد المحاولة.",
            "Tab URLs are too long. Close some tabs and retry.",
        )
        .into());
    }
    let mut child = Command::new(root.join(v).join("Breeze.exe"))
        .env("BREEZE_PROTECTED_TABS", data)
        .spawn()?;
    if child.try_wait()?.is_some() {
        return Err(
            crate::lang::pick("تعذر تشغيل النسخة الجديدة", "Could not start new version").into(),
        );
    }
    panel::close();
    PostMessageW(Some(b.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_versions() {
        assert!(version("0.10.0").unwrap() > version("0.9.9").unwrap());
        for s in [
            "1.0",
            "1.0.0-beta",
            "1.0.0/../",
            "01.0.0",
            "v1.0.0",
            "1.0.0.1",
        ] {
            assert!(version(s).is_err())
        }
    }
    #[test]
    fn reject_unsigned() {
        assert!(verify(CURRENT, b"exe", &[0; 64]).is_err())
    }
    #[test]
    #[ignore]
    fn signed_package() {
        let path = format!("dist/Breeze-Setup-{CURRENT}-x64.exe");
        let sig = fs::read(format!("{path}.sig")).unwrap();
        let mut bytes = fs::read(path).unwrap();
        verify(CURRENT, &bytes, &sig).unwrap();
        assert!(verify("9.9.9", &bytes, &sig).is_err());
        bytes[0] ^= 1;
        assert!(verify(CURRENT, &bytes, &sig).is_err());
    }
    #[test]
    #[ignore]
    fn public_release() {
        let v = latest().unwrap();
        assert_eq!(v, CURRENT);
        fetch(&v).unwrap();
    }
}

#[test]
#[ignore]
fn manual_network_check() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("current.txt"), CURRENT).unwrap();
    fs::write(root.join("last-check"), "cached").unwrap();
    check(root, false).unwrap();
    assert_eq!(
        fs::read_to_string(root.join("last-check")).unwrap(),
        "cached"
    );
    // Never install future releases from a test.
    let remote = latest().unwrap();
    assert!(version(&remote).unwrap() <= version(CURRENT).unwrap());
    check(root, true).unwrap();
    assert_eq!(fs::read_to_string(root.join("last-check")).unwrap(), remote);
}
