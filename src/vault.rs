use super::Fallible;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{fs, io::Write, path::Path};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::{LocalFree, HLOCAL},
        Security::Cryptography::*,
    },
};

const HISTORY: &[u8] = b"Breeze/history/v1";
const TABS: &[u8] = b"Breeze/tabs/v1";
const LIMIT: u64 = 8 * 1024 * 1024;
fn protect(input: &[u8], context: &[u8], encrypt: bool) -> Fallible<Vec<u8>> {
    let blob = |bytes: &[u8]| CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr().cast_mut(),
    };
    if input.is_empty() || input.len() as u64 > LIMIT {
        return Err("invalid protected data size".into());
    }
    let extra = blob(context);
    let mut out = CRYPT_INTEGER_BLOB::default();
    // Current user only. Do not prompt or fall back to plaintext.
    unsafe {
        if encrypt {
            CryptProtectData(
                &blob(input),
                PCWSTR::null(),
                Some(&extra),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )?;
        } else {
            CryptUnprotectData(
                &blob(input),
                None,
                Some(&extra),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )?;
        }
        if out.pbData.is_null() {
            return Err("empty DPAPI output".into());
        }
        let bytes = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let result = bytes.to_vec();
        if !encrypt {
            for b in bytes {
                std::ptr::write_volatile(b, 0)
            }
        }
        let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
        Ok(result)
    }
}
pub fn seal_tabs(json: &str) -> Fallible<String> {
    Ok(STANDARD.encode(protect(json.as_bytes(), TABS, true)?))
}
pub fn open_tabs(encoded: &str) -> Fallible<String> {
    Ok(String::from_utf8(protect(
        &STANDARD.decode(encoded)?,
        TABS,
        false,
    )?)?)
}
fn bounded(path: &Path) -> Fallible<Vec<u8>> {
    use std::io::Read;
    let mut data = Vec::new();
    fs::File::open(path)?
        .take(LIMIT + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > LIMIT {
        return Err("history too large".into());
    }
    Ok(data)
}
pub fn clean(raw: &str) -> Option<String> {
    if !super::guard::permitted(raw) {
        return None;
    }
    let mut u = url::Url::parse(raw).ok()?;
    u.set_query(None);
    u.set_fragment(None);
    (u.as_str().len() <= 8192).then(|| u.into())
}
pub enum Change<'a> {
    Load,
    Record(&'a str),
    Remove(&'a str),
    Clear,
}
pub fn history(dir: &Path, change: Change<'_>) -> Fallible<Vec<String>> {
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("history.lock"))?;
    lock.try_lock()?;
    let path = dir.join("history.dpapi");
    let legacy = dir.join("history.txt");
    let migrate = legacy.try_exists()?;
    let clear = matches!(change, Change::Clear);
    let mut entries: Vec<String> = if !clear && path.try_exists()? {
        serde_json::from_slice(&protect(&bounded(&path)?, HISTORY, false)?)?
    } else {
        Vec::new()
    };
    if migrate && !clear {
        for item in std::str::from_utf8(&bounded(&legacy)?)?
            .lines()
            .filter_map(clean)
        {
            if !entries.contains(&item) {
                entries.push(item)
            }
            if entries.len() >= 150 {
                break;
            }
        }
    }
    let before = entries.clone();
    match change {
        Change::Record(raw) => {
            if let Some(url) = clean(raw) {
                entries.retain(|u| *u != url);
                entries.insert(0, url)
            }
        }
        Change::Remove(raw) => entries.retain(|u| u != raw),
        Change::Clear | Change::Load => {}
    }
    entries.truncate(150);
    if migrate || clear || entries != before {
        let bytes = serde_json::to_vec(&entries)?;
        let encrypted = protect(&bytes, HISTORY, true)?;
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        temp.write_all(&encrypted)?;
        temp.as_file().sync_all()?;
        if protect(&bounded(temp.path())?, HISTORY, false)? != bytes {
            return Err("history verification failed".into());
        }
        temp.persist(&path)?;
        if migrate {
            fs::remove_file(legacy)?
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_and_deletion() -> Fallible<()> {
        let tmp = tempfile::tempdir()?;
        let d = tmp.path();
        fs::write(
            d.join("history.txt"),
            "https://example.org/a?token=123#secret\nfile:///bad\n",
        )?;
        assert_eq!(history(d, Change::Load)?, ["https://example.org/a"]);
        assert!(!d.join("history.txt").exists());
        let data = fs::read(d.join("history.dpapi"))?;
        assert!(!String::from_utf8_lossy(&data).contains("example.org"));
        assert!(protect(&data, TABS, false).is_err());
        history(d, Change::Record("https://example.net/?code=secret"))?;
        assert_eq!(
            history(d, Change::Remove("https://example.org/a"))?,
            ["https://example.net/"]
        );
        history(d, Change::Clear)?;
        assert!(history(d, Change::Load)?.is_empty());
        Ok(())
    }
    #[test]
    fn fail_closed() -> Fallible<()> {
        let tmp = tempfile::tempdir()?;
        let d = tmp.path();
        fs::write(d.join("history.dpapi"), b"bad")?;
        fs::write(d.join("history.txt"), "https://example.com")?;
        assert!(history(d, Change::Record("https://example.org")).is_err());
        assert_eq!(fs::read(d.join("history.dpapi"))?, b"bad");
        assert!(d.join("history.txt").exists());
        let text = "https://example.org/?token=test";
        let sealed = seal_tabs(text)?;
        assert_ne!(sealed, text);
        assert_eq!(open_tabs(&sealed)?, text);
        assert!(open_tabs(text).is_err());
        Ok(())
    }
}
