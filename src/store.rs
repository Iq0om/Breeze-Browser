use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use prost::Message;
use ring::{digest, signature};
use std::io::{Cursor, Read, Write};
use tempfile::TempDir;

pub const HOME: &str = "https://chromewebstore.google.com/category/extensions";
pub fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}
pub fn detail(address: &str) -> Option<String> {
    let u = url::Url::parse(address).ok()?;
    if u.scheme() != "https"
        || u.host_str() != Some("chromewebstore.google.com")
        || u.port().is_some()
    {
        return None;
    }
    let path = u.path().trim_end_matches('/').strip_prefix("/detail/")?;
    let id = path.rsplit('/').next()?;
    valid_id(id).then(|| id.to_owned())
}

// CRX3 wire fields from Chromium components/crx_file/crx3.proto.
#[derive(Message)]
struct Header {
    #[prost(message, repeated, tag = "2")]
    rsa: Vec<Proof>,
    #[prost(message, repeated, tag = "3")]
    ecdsa: Vec<Proof>,
    #[prost(bytes = "vec", tag = "10000")]
    signed: Vec<u8>,
}
#[derive(Message)]
struct Proof {
    #[prost(bytes = "vec", tag = "1")]
    key: Vec<u8>,
    #[prost(bytes = "vec", tag = "2")]
    sig: Vec<u8>,
}
#[derive(Message)]
struct SignedData {
    #[prost(bytes = "vec", tag = "1")]
    id: Vec<u8>,
}
// Production publisher pin from Chromium components/crx_file/crx_verifier.cc.
const PUBLISHER: [u8; 32] = [
    0x61, 0xf7, 0xf2, 0xa6, 0xbf, 0xcf, 0x74, 0xcd, 0x0b, 0xc1, 0xfe, 0x24, 0x97, 0xcc, 0x9b, 0x04,
    0x25, 0x4c, 0x65, 0x8f, 0x79, 0xf2, 0x14, 0x53, 0x92, 0x86, 0x7e, 0xa8, 0x36, 0x63, 0x67, 0xcf,
];
pub fn extension_id(hash: &[u8]) -> String {
    hash[..16]
        .iter()
        .flat_map(|b| [(b'a' + (b >> 4)) as char, (b'a' + (b & 15)) as char])
        .collect()
}
fn verify<'a>(file: &'a [u8], id: &str) -> Fallible<(&'a [u8], Vec<u8>)> {
    if file.len() < 12 || &file[..8] != b"Cr24\x03\0\0\0" {
        return Err("Invalid CRX3".into());
    }
    let end = 12 + u32::from_le_bytes(file[8..12].try_into()?) as usize;
    if end > file.len() || end > 1024 * 1024 {
        return Err("Invalid CRX3 header".into());
    }
    let header = Header::decode(&file[12..end])?;
    let signed = SignedData::decode(header.signed.as_slice())?;
    if signed.id.len() != 16
        || extension_id(&signed.id) != id
        || header.rsa.len() + header.ecdsa.len() > 16
    {
        return Err("Extension ID mismatch".into());
    }
    let zip = &file[end..];
    let mut message = Vec::with_capacity(file.len() + 32);
    message.extend_from_slice(b"CRX3 SignedData\0");
    message.extend_from_slice(&(header.signed.len() as u32).to_le_bytes());
    message.extend_from_slice(&header.signed);
    message.extend_from_slice(zip);
    // Some older listings still carry a legacy developer signature.
    // An independent, pinned P-256 Web Store signature is always required.
    let mut developer = None;
    let mut publisher = false;
    for (proofs, algo) in [
        (
            &header.rsa,
            &signature::RSA_PKCS1_1024_8192_SHA256_FOR_LEGACY_USE_ONLY
                as &dyn signature::VerificationAlgorithm,
        ),
        (&header.ecdsa, &signature::ECDSA_P256_SHA256_ASN1),
    ] {
        for proof in proofs {
            let hash = digest::digest(&digest::SHA256, &proof.key);
            let public = spki::SubjectPublicKeyInfoRef::try_from(proof.key.as_slice())
                .map_err(|_| "Invalid signature metadata")?;
            let key = public
                .subject_public_key
                .as_bytes()
                .ok_or("Invalid public key")?;
            signature::UnparsedPublicKey::new(algo, key)
                .verify(&message, &proof.sig)
                .map_err(|_| "Invalid CRX3 signature")?;
            if hash.as_ref() == PUBLISHER {
                publisher = true;
            }
            if extension_id(hash.as_ref()) == id {
                developer = Some(proof.key.clone());
            }
        }
    }
    if !publisher {
        return Err("Chrome Web Store publisher proof missing".into());
    }
    Ok((zip, developer.ok_or("Extension developer proof missing")?))
}
fn safe_part(s: &str) -> bool {
    let base = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    !s.is_empty()
        && !s.ends_with(['.', ' '])
        && !s.contains([':', '\\', '\0'])
        && !matches!(
            base.as_str(),
            "CON" | "AUX" | "NUL" | "PRN" | "CONIN$" | "CONOUT$"
        )
        && !(base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit())
}
pub fn extract(data: &[u8], folder: &std::path::Path) -> Fallible<()> {
    let mut archive = zip::ZipArchive::new(Cursor::new(data))?;
    if archive.len() > 20000 {
        return Err("Too many files".into());
    }
    let mut remaining = 200 * 1024 * 1024u64;
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        let raw_name = entry.name()?;
        let name = raw_name.trim_end_matches('/');
        if entry.is_symlink() || entry.enclosed_name().is_none() || !name.split('/').all(safe_part)
        {
            return Err("Invalid extension path".into());
        }
        if name == "_metadata" || name.starts_with("_metadata/") {
            continue;
        }
        let path = folder.join(name);
        if entry.is_dir() {
            fs::create_dir_all(path)?;
            continue;
        }
        if entry.size() > remaining {
            return Err("Oversized extension".into());
        }
        fs::create_dir_all(path.parent().ok_or("Invalid path")?)?;
        let mut dest = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)?;
        let expected = entry.size();
        let count = std::io::copy(&mut entry.take(expected + 1), &mut dest)?;
        if count != expected {
            return Err("Size mismatch".into());
        }
        remaining -= count;
    }
    Ok(())
}
fn unpack(data: &[u8], folder: &std::path::Path, key: &[u8]) -> Fallible<()> {
    extract(data, folder)?;
    let path = folder.join("manifest.json");
    if fs::metadata(&path)?.len() > 1024 * 1024 {
        return Err("Invalid manifest".into());
    }
    let mut manifest: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
    if manifest["manifest_version"] != 3 || manifest["theme"].is_object() {
        return Err(crate::lang::pick(
            "يدعم Breeze إضافات Manifest V3 المتوافقة فقط",
            "Breeze supports compatible Manifest V3 extensions only",
        )
        .into());
    }
    if let Some(k) = manifest["key"].as_str() {
        let normalized: String = k.chars().filter(|c| !c.is_whitespace()).collect();
        if STANDARD.decode(normalized)? != key {
            return Err("Manifest key mismatch".into());
        }
    } else {
        // Preserve the signed extension identity when WebView2 loads the unpacked files.
        manifest["key"] = serde_json::Value::String(STANDARD.encode(key));
        fs::File::create(path)?.write_all(&serde_json::to_vec_pretty(&manifest)?)?;
    }
    Ok(())
}
pub fn fetch(id: &str, root: PathBuf) -> Fallible<TempDir> {
    if !valid_id(id) {
        return Err("Invalid store ID".into());
    }
    let query=format!("/service/update2/crx?response=redirect&prodversion=159.0.0.0&acceptformat=crx3&x=id%3D{id}%26installsource%3Dondemand%26uc");
    let file = updates::download("clients2.google.com", &query, 48 * 1024 * 1024, true)?;
    let (archive, key) = verify(&file, id)?;
    fs::create_dir_all(&root)?;
    let stage = tempfile::Builder::new().prefix("addon-").tempdir_in(root)?;
    unpack(archive, stage.path(), &key)?;
    Ok(stage)
}
struct Pending {
    id: String,
    rx: mpsc::Receiver<std::result::Result<TempDir, String>>,
}
thread_local! {static PENDING:RefCell<Option<Pending>>=const{RefCell::new(None)};}
pub fn busy() -> bool {
    PENDING.with(|slot| slot.borrow().is_some())
}
pub unsafe fn start(b: &Browser) {
    if busy() || b.page().private {
        return;
    }
    let Some(id) = detail(&b.page().url.borrow()) else {
        return;
    };
    let root = b.folder.join("StoreExtensions");
    let (tx, rx) = mpsc::channel();
    PENDING.with(|slot| slot.replace(Some(Pending { id: id.clone(), rx })));
    std::thread::spawn(move || {
        let _ = tx.send(fetch(&id, root).map_err(|e| e.to_string()));
    });
    SetTimer(Some(b.hwnd), 2, 350, None);
    redraw(b.hwnd);
}
pub unsafe fn poll(b: &Browser) -> Fallible<()> {
    let ready = PENDING.with(|slot| {
        let state = slot.borrow();
        let job = state.as_ref()?;
        let result = match job.rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(_) => Err(
                crate::lang::pick("تعذّر إكمال تحميل الإضافة", "Could not load extension")
                    .to_string(),
            ),
        };
        Some((job.id.clone(), result))
    });
    let Some((id, result)) = ready else {
        return Ok(());
    };
    PENDING.with(|slot| slot.take());
    let _ = KillTimer(Some(b.hwnd), 2);
    redraw(b.hwnd);
    if b.page().private || detail(&b.page().url.borrow()).as_ref() != Some(&id) {
        return Ok(());
    }
    let stage = result.map_err(|e| {
        local_format!(
            "تعذّر تثبيت الإضافة من المتجر\n{e}",
            "Store installation failed\n{e}"
        )
    })?;
    let view = b.controller().ok_or("Missing tab")?.CoreWebView2()?;
    let profile = view
        .cast::<ICoreWebView2_13>()?
        .Profile()?
        .cast::<ICoreWebView2Profile7>()?;
    for item in extensions::list(profile.clone())? {
        let mut p = PWSTR::null();
        item.Id(&mut p)?;
        if take_pwstr(p) == id {
            return Err(crate::lang::pick(
                "الإضافة مثبتة بالفعل. يمكنك إدارتها من قائمة إضافات كروم.",
                "Already installed. Manage it in the extensions menu.",
            )
            .into());
        }
    }
    if !extensions::confirm(b.hwnd, &stage.path().join("manifest.json"), Some(&id))? {
        return Ok(());
    }
    let item = extensions::add(profile, stage.path().to_owned())?;
    let mut ptr = PWSTR::null();
    item.Id(&mut ptr)?;
    if take_pwstr(ptr) != id {
        extensions::remove(item)?;
        return Err("Installed extension identity mismatch".into());
    }
    let dir = stage.keep();
    toolbar::remember(b, &item, dir)?;
    MessageBoxW(
        Some(b.hwnd),
        crate::lang::pick(
            w!("تم تثبيت الإضافة. أعد تحميل الصفحات المفتوحة لتطبيقها."),
            w!("Extension installed. Reload open pages to apply."),
        ),
        w!("Breeze"),
        MB_OK,
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extension_archive() -> Fallible<()> {
        use std::io::Write;
        let dir = tempfile::tempdir()?;
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        archive.start_file(
            "folder/manifest.json",
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )?;
        archive.write_all(b"{}")?;
        let data = archive.finish()?.into_inner();
        extract(&data, dir.path())?;
        assert_eq!(fs::read(dir.path().join("folder/manifest.json"))?, b"{}");
        assert!(extract(&data, dir.path()).is_err());
        Ok(())
    }
    #[test]
    fn restrict_origin() {
        let id = "eimadpbcbfnmbkopoojfekhnkhdbieeh";
        assert_eq!(
            detail(&format!(
                "https://chromewebstore.google.com/detail/dark-reader/{id}?hl=ar"
            ))
            .as_deref(),
            Some(id)
        );
        assert!(detail(&format!("https://example.org/detail/x/{id}")).is_none());
        for part in ["..", "NUL.txt", "dir\\file", "a:stream", "test."] {
            assert!(!safe_part(part));
        }
    }
}
