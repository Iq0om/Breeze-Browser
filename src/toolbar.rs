use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::collections::BTreeMap;
use std::path::Path;

pub const MDM: &str = "oogbclbbninliongijffeeggalppliok";
type Catalog = BTreeMap<String, (String, PathBuf, bool)>;
pub struct Button {
    pub id: String,
    pub name: String,
    pub icon: Option<HICON>,
    pub popup: Option<String>,
    pub side: Option<String>,
    pub options: Option<String>,
}
impl Drop for Button {
    fn drop(&mut self) {
        if let Some(icon) = self.icon {
            unsafe {
                let _ = DestroyIcon(icon);
            }
        }
    }
}
fn manifest(path: &Path) -> Option<serde_json::Value> {
    if !path.is_absolute() {
        return None;
    }
    let file = path.join("manifest.json");
    if fs::metadata(&file).ok()?.len() > 1024 * 1024 {
        return None;
    }
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}
fn local_resource(root: &Path, relative: &str) -> Option<PathBuf> {
    let canonical = root.canonicalize().ok()?;
    let path = canonical
        .join(relative.trim_start_matches('/'))
        .canonicalize()
        .ok()?;
    (path.is_file() && path.starts_with(&canonical)).then_some(path)
}
fn read_icon(root: &Path, icons: &serde_json::Value) -> Option<HICON> {
    let path = icons.as_str().or_else(|| {
        ["32", "24", "20", "48", "16", "64", "128"]
            .iter()
            .find_map(|k| icons[*k].as_str())
    })?;
    let path = local_resource(root, path)?;
    if fs::metadata(&path).ok()?.len() > 2_000_000 {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.len() < 24 {
        return None;
    }
    for i in [16, 20] {
        if u32::from_be_bytes(bytes[i..i + 4].try_into().ok()?) > 1024 {
            return None;
        }
    }
    unsafe { CreateIconFromResourceEx(&bytes, true, 0x30000, 20, 20, LR_DEFAULTCOLOR).ok() }
}
fn button(id: String, name: String, folder: PathBuf) -> Button {
    let json = manifest(&folder).unwrap_or_default();
    let action = if json["action"].is_object() {
        &json["action"]
    } else {
        &json["browser_action"]
    };
    let icon =
        read_icon(&folder, &action["default_icon"]).or_else(|| read_icon(&folder, &json["icons"]));
    let page = |value: &serde_json::Value| {
        let relative = value.as_str()?;
        let base = url::Url::parse(&format!("chrome-extension://{id}/")).ok()?;
        let url = base.join(relative).ok()?;
        if url.scheme() != base.scheme()
            || url.host_str() != base.host_str()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.port().is_some()
        {
            return None;
        }
        let decoded = url::form_urlencoded::parse(
            format!("p={}", url.path().replace('+', "%2B").replace('&', "%26")).as_bytes(),
        )
        .next()?
        .1
        .into_owned();
        if decoded.contains(['\\', ':', '\0']) || decoded.split('/').any(|c| c == ".." || c == ".")
        {
            return None;
        }
        local_resource(&folder, &decoded)?;
        Some(url.to_string())
    };
    let popup = page(&action["default_popup"]);
    let side = page(&json["side_panel"]["default_path"]);
    let options = page(&json["options_page"]).or_else(|| page(&json["options_ui"]["page"]));
    Button {
        id,
        name,
        icon,
        popup,
        side,
        options,
    }
}
fn catalog(folder: &Path) -> Catalog {
    serde_json::from_slice(&fs::read(folder.join("toolbar.json")).unwrap_or_default())
        .unwrap_or_default()
}
pub fn load(folder: &Path) -> Vec<Button> {
    let mut items = Vec::new();
    if crate::mdm::exe().is_file() {
        items.push(button(
            MDM.into(),
            "Mister Download Manager".into(),
            crate::mdm::extension(),
        ));
    }
    for (id, (name, dir, enabled)) in catalog(folder) {
        if !enabled || !store::valid_id(&id) {
            continue;
        }
        if id == MDM {
            items.retain(|item| item.id != MDM);
        }
        items.push(button(id, name, dir));
    }
    items
}
pub unsafe fn remember(
    b: &Browser,
    item: &ICoreWebView2BrowserExtension,
    dir: PathBuf,
) -> Fallible<()> {
    let mut ptr = PWSTR::null();
    item.Id(&mut ptr)?;
    let id = take_pwstr(ptr);
    item.Name(&mut ptr)?;
    let name = take_pwstr(ptr);
    let mut catalog = catalog(&b.folder);
    catalog.insert(id, (name, dir, true));
    save(b, catalog)
}
fn save(b: &Browser, data: Catalog) -> Fallible<()> {
    let path = b.folder.join("toolbar.json");
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temp, serde_json::to_vec(&data)?)?;
    fs::rename(temp, path)?;
    b.buttons.replace(load(&b.folder));
    unsafe {
        b.layout();
    }
    Ok(())
}
pub unsafe fn sync(b: &Browser, profile: &ICoreWebView2Profile7) -> Fallible<()> {
    let mut previous = catalog(&b.folder);
    let mut next = Catalog::new();
    for item in extensions::list(profile.clone())? {
        let mut ptr = PWSTR::null();
        item.Id(&mut ptr)?;
        let id = take_pwstr(ptr);
        item.Name(&mut ptr)?;
        let name = take_pwstr(ptr);
        let mut enabled = BOOL::default();
        item.IsEnabled(&mut enabled)?;
        let dir = previous
            .remove(&id)
            .map(|v| v.1)
            .or_else(|| {
                if id == MDM {
                    return Some(mdm::extension());
                }
                fs::read_dir(b.folder.join("StoreExtensions"))
                    .ok()?
                    .flatten()
                    .find_map(|e| {
                        let dir = e.path();
                        let key = STANDARD.decode(manifest(&dir)?["key"].as_str()?).ok()?;
                        let hash = ring::digest::digest(&ring::digest::SHA256, &key);
                        (store::extension_id(hash.as_ref()) == id).then_some(dir)
                    })
            })
            .unwrap_or_default();
        next.insert(id, (name, dir, enabled.as_bool()));
    }
    if next != catalog(&b.folder) {
        save(b, next)?;
    }
    Ok(())
}
pub fn has_tabs(folder: &Path, id: &str) -> bool {
    catalog(folder)
        .get(id)
        .filter(|x| x.2)
        .and_then(|x| manifest(&x.1))
        .is_some_and(|m| {
            m["permissions"]
                .as_array()
                .is_some_and(|a| a.iter().any(|p| p == "tabs"))
        })
}
pub fn enabled(folder: &Path, id: &str) -> bool {
    catalog(folder).get(id).is_some_and(|v| v.2)
}
pub unsafe fn click(b: &Browser, index: usize, context: bool) -> Fallible<()> {
    if b.page().private {
        return Ok(());
    }
    let (id, name, popup, options, side) = {
        let buttons = b.buttons.borrow();
        let Some(item) = buttons.get(index) else {
            return Ok(());
        };
        (
            item.id.clone(),
            item.name.clone(),
            item.popup.clone(),
            item.options.clone(),
            item.side.clone(),
        )
    };
    if id == MDM && mdm::exe().is_file() {
        return mdm::menu(b, popup);
    }
    if !context {
        if let Some(address) = popup.as_ref().or(side.as_ref()).or(options.as_ref()) {
            return panel::open(b, &name, address);
        }
    }
    let mut labels = vec![
        name.clone(),
        crate::lang::pick("إدارة الإضافات", "Manage extensions").to_owned(),
    ];
    if options.is_some() {
        labels.push(crate::lang::pick("خيارات الإضافة", "Extension options").to_owned());
    }
    let side_index = labels.len() + 1;
    if side.is_some() {
        labels.push(crate::lang::pick("فتح اللوحة الجانبية", "Open sidebar").into());
    }
    match extensions::choose(b.hwnd, &labels)? {
        n if n == side_index && side.is_some() => {
            panel::open(b, &name, side.as_deref().unwrap())?;
        }
        1 => {
            if let Some(address) = popup.as_ref().or(side.as_ref()).or(options.as_ref()) {
                panel::open(b, &name, address)?;
            } else {
                extensions::manage(b)?;
            }
        }
        2 => extensions::manage(b)?,
        3 => {
            if let Some(address) = options {
                panel::open(b, &name, &address)?;
            }
        }
        _ => {}
    }
    Ok(())
}
