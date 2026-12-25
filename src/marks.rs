use super::*;
use std::collections::HashMap;
pub const BAR: i32 = 20112;
pub const MORE: i32 = 20113;
pub const EXIT: i32 = 20114;
pub const WINDOW: i32 = 20115;
pub const PRINT: i32 = 20116;
pub const DOWNLOADS: i32 = 20117;
pub const EXTRA: i32 = 20118;

struct Icon(HICON);
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}
pub struct Marks {
    pub hidden: Cell<bool>,
    names: RefCell<HashMap<String, String>>,
    icons: RefCell<HashMap<String, Option<Icon>>>,
}
fn stem(u: &str) -> String {
    let h = ring::digest::digest(&ring::digest::SHA256, u.as_bytes());
    h.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}
fn fallback(u: &str) -> String {
    url::Url::parse(u)
        .ok()
        .and_then(|x| {
            x.host_str()
                .map(|h| h.trim_start_matches("www.").to_owned())
        })
        .unwrap_or_else(|| crate::lang::pick("موقع", "Site").into())
}
fn decode(bytes: &[u8]) -> Option<Icon> {
    if bytes.len() < 24 || bytes.len() > 262144 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    for i in [16, 20] {
        if !(1..=512).contains(&u32::from_be_bytes(bytes[i..i + 4].try_into().ok()?)) {
            return None;
        }
    }
    unsafe {
        CreateIconFromResourceEx(bytes, true, 0x30000, 16, 16, LR_DEFAULTCOLOR)
            .ok()
            .map(Icon)
    }
}
impl Marks {
    pub fn load(folder: &std::path::Path) -> Self {
        let names = fs::read(folder.join("star-names.json"))
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        Self {
            hidden: Cell::new(folder.join("hide-bar").exists()),
            names: RefCell::new(names),
            icons: Default::default(),
        }
    }
    pub fn name(&self, u: &str) -> String {
        self.names
            .borrow()
            .get(u)
            .cloned()
            .unwrap_or_else(|| fallback(u))
    }
    pub fn icon(&self, b: &Browser, u: &str) -> Option<HICON> {
        let mut cache = self.icons.borrow_mut();
        cache
            .entry(u.to_owned())
            .or_insert_with(|| {
                fs::read(b.folder.join("star-icons").join(stem(u)))
                    .ok()
                    .and_then(|v| decode(&v))
            })
            .as_ref()
            .map(|i| i.0)
    }
}
impl Browser {
    pub fn reload_marks(&self) {
        let urls = load(self.folder.join("stars.txt"));
        if *self.stars.borrow() != urls {
            self.stars.replace(urls);
            self.marks
                .names
                .replace(Marks::load(&self.folder).names.into_inner());
            self.marks.icons.borrow_mut().clear();
            redraw(self.hwnd);
        }
    }
    pub fn top(&self) -> i32 {
        if self.marks.hidden.get() || self.page().private {
            92
        } else {
            126
        }
    }
    pub unsafe fn toggle_bar(&self) -> Fallible<()> {
        let path = self.folder.join("hide-bar");
        let hide = !self.marks.hidden.get();
        if hide {
            fs::write(path, "1")?
        } else if path.exists() {
            fs::remove_file(path)?
        }
        self.marks.hidden.set(hide);
        self.layout();
        Ok(())
    }
    pub fn store_marks(&self, urls: Vec<String>) -> Fallible<()> {
        fs::write(self.folder.join("stars.txt"), urls.join("\n"))?;
        let mut names = self.marks.names.borrow_mut();
        for u in self.stars.borrow().iter().filter(|u| !urls.contains(u)) {
            names.remove(u);
            self.marks.icons.borrow_mut().remove(u);
            let _ = fs::remove_file(self.folder.join("star-icons").join(stem(u)));
        }
        self.stars.replace(urls);
        fs::write(
            self.folder.join("star-names.json"),
            serde_json::to_vec(&*names)?,
        )?;
        redraw(self.hwnd);
        Ok(())
    }
    pub unsafe fn bookmark(&self) -> Fallible<()> {
        let p = self.page();
        if p.private {
            return Ok(());
        }
        let u = p.url.borrow().clone();
        if !guard::permitted(&u) {
            return panel::hub(self, BOOKMARKS);
        }
        let mut list = self.stars.borrow().clone();
        if list.contains(&u) {
            list.retain(|s| s != &u);
            return self.store_marks(list);
        }
        list.insert(0, u.clone());
        let title = p.title.borrow().trim().to_string();
        if !title.is_empty() {
            self.marks.names.borrow_mut().insert(u.clone(), title);
        }
        self.store_marks(list)?;
        if let Some(c) = self.controller() {
            if let Ok(v) = c.CoreWebView2()?.cast::<ICoreWebView2_15>() {
                let _ = v.GetFavicon(
                    COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,
                    &GetFaviconCompletedHandler::create(Box::new(move |result, stream| {
                        if let (Ok(()), Some(stream), Some(b)) = (result, stream, app()) {
                            if !b.stars.borrow().contains(&u) {
                                return Ok(());
                            }
                            let mut bytes = vec![0u8; 262145];
                            let mut n = 0;
                            if stream
                                .Read(bytes.as_mut_ptr().cast(), bytes.len() as u32, Some(&mut n))
                                .is_ok()
                            {
                                bytes.truncate(n as usize);
                                if let Some(icon) = decode(&bytes) {
                                    let dir = b.folder.join("star-icons");
                                    let _ = fs::create_dir_all(&dir);
                                    let _ = fs::write(dir.join(stem(&u)), bytes);
                                    b.marks.icons.borrow_mut().insert(u, Some(icon));
                                    redraw(b.hwnd);
                                }
                            }
                        }
                        Ok(())
                    })),
                );
            }
        }
        Ok(())
    }
    pub unsafe fn mark_action(&self, index: usize, context: bool) -> Fallible<()> {
        if self.page().private {
            return Ok(());
        }
        let mut list = self.stars.borrow().clone();
        let Some(u) = list.get(index).cloned() else {
            return Ok(());
        };
        if !context {
            return self.visit(&u);
        }
        let menu = CreatePopupMenu()?;
        for (i, text) in [
            crate::lang::pick("فتح في تبويب جديد", "Open in new tab"),
            crate::lang::pick("نقل إلى البداية", "Move to start"),
            crate::lang::pick("إزالة من المفضلة", "Remove bookmark"),
        ]
        .iter()
        .enumerate()
        {
            AppendMenuW(menu, MF_STRING, i + 1, &HSTRING::from(*text))?;
        }
        let mut pt = POINT::default();
        GetCursorPos(&mut pt)?;
        let choice = TrackPopupMenu(menu, TPM_RETURNCMD, pt.x, pt.y, None, self.hwnd, None).0;
        DestroyMenu(menu)?;
        match choice {
            1 => self.open(false, &u)?,
            2 | 3 => {
                list.remove(index);
                if choice == 2 {
                    list.insert(0, u)
                }
                self.store_marks(list)?
            }
            _ => {}
        }
        Ok(())
    }
}
#[test]
fn legacy_names() {
    assert_eq!(fallback("https://www.example.org/abc"), "example.org");
    assert!(decode(b"invalid").is_none());
}
