use super::*;
pub const ENGINE: i32 = 20107;
pub const ZOOM_IN: i32 = 20108;
pub const ZOOM_OUT: i32 = 20109;
pub const RESET_ZOOM: i32 = 20110;
pub const READ: i32 = 20101;
pub const SAVE: i32 = 20102;
pub const REOPEN: i32 = 20103;
pub const DUP: i32 = 20104;
pub const FIND_TAB: i32 = 20105;
pub const CLEAN: i32 = 20106;
pub fn clean(raw: &str) -> Option<String> {
    if !guard::permitted(raw) {
        return None;
    }
    let u = url::Url::parse(raw).ok()?;
    let q = u.query()?;
    let mut kept = Vec::new();
    for part in q.split('&') {
        let k = part.split('=').next()?.to_ascii_lowercase();
        if matches!(
            k.as_str(),
            "signature" | "sig" | "x-amz-signature" | "x-goog-signature" | "token" | "access_token"
        ) {
            return None;
        }
        if !k.starts_with("utm_")
            && !matches!(
                k.as_str(),
                "fbclid"
                    | "gclid"
                    | "dclid"
                    | "msclkid"
                    | "mc_eid"
                    | "mc_cid"
                    | "igshid"
                    | "twclid"
                    | "ttclid"
                    | "gbraid"
                    | "wbraid"
            )
        {
            kept.push(part)
        }
    }
    let new = kept.join("&");
    if new == q {
        return None;
    }
    let mut result = u.clone();
    result.set_query((!new.is_empty()).then_some(&new));
    Some(result.into())
}
impl Browser {
    pub unsafe fn tools(&self, id: i32) -> Fallible<()> {
        let page = self.page();
        let current = page.url.borrow().clone();
        match id {
            ENGINE if !page.private => {
                let engines = ["DuckDuckGo", "Brave Search", "Google"];
                let labels = engines
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        if i == self.engine.get() {
                            format!("✓ {v}")
                        } else {
                            v.to_string()
                        }
                    })
                    .collect::<Vec<_>>();
                let n = extensions::choose(self.hwnd, &labels)?;
                if (1..=engines.len()).contains(&n) {
                    fs::write(self.folder.join("engine.txt"), (n - 1).to_string())?;
                    self.engine.set(n - 1);
                }
            }
            ZOOM_IN | ZOOM_OUT | RESET_ZOOM => {
                if let Some(c) = self.controller() {
                    let mut z = 1.0;
                    c.ZoomFactor(&mut z)?;
                    let target = match id {
                        ZOOM_IN => z * 1.1,
                        ZOOM_OUT => z / 1.1,
                        _ => 1.0,
                    };
                    c.SetZoomFactor(target.clamp(0.25, 5.0))?;
                }
            }
            READ if !page.private => {
                let list = load(self.folder.join("reading.txt"));
                if list.is_empty() {
                    MessageBoxW(
                        Some(self.hwnd),
                        crate::lang::pick(
                            w!("أضف صفحة إلى قائمة القراءة باستخدام Ctrl+Shift+D"),
                            w!("Add a page with Ctrl+Shift+D"),
                        ),
                        w!("Breeze"),
                        MB_OK,
                    );
                    return Ok(());
                }
                let n = extensions::choose(self.hwnd, &list)?;
                if let Some(u) = list.get(n.wrapping_sub(1)) {
                    self.open(false, u)?
                }
            }
            SAVE if !page.private && guard::permitted(&current) => {
                let path = self.folder.join("reading.txt");
                let mut list = load(path.clone());
                if list.contains(&current) {
                    list.retain(|s| s != &current)
                } else {
                    list.insert(0, current)
                }
                fs::write(path, list.join("\n"))?;
            }
            REOPEN if !page.private => {
                let link = self.closed.borrow_mut().pop();
                if let Some(u) = link {
                    self.open(false, &u)?;
                }
            }
            DUP if guard::permitted(&current) => self.open(page.private, &current)?,
            CLEAN => {
                if let Some(link) = clean(&current) {
                    self.open(page.private, &link)?;
                }
            }
            FIND_TAB => {
                let rows: Vec<_> = self
                    .tabs
                    .borrow()
                    .iter()
                    .filter(|t| t.page.private == page.private)
                    .map(|t| {
                        let title = t.page.title.borrow();
                        let name = if title.is_empty() {
                            crate::lang::pick("تبويب جديد", "New tab").to_owned()
                        } else {
                            title.chars().take(95).collect()
                        };
                        (t.page.clone(), name)
                    })
                    .collect();
                let n = extensions::choose(
                    self.hwnd,
                    &rows.iter().map(|r| r.1.clone()).collect::<Vec<_>>(),
                )?;
                if let Some((p, _)) = rows.get(n.wrapping_sub(1)) {
                    let i = self
                        .tabs
                        .borrow()
                        .iter()
                        .position(|t| Rc::ptr_eq(&t.page, p));
                    if let Some(i) = i {
                        self.activate(i)?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}
#[test]
fn tracking_links() {
    assert_eq!(
        clean("https://example.org/a?utm_source=y&x=a%20b&fbclid=z&x=c#part").as_deref(),
        Some("https://example.org/a?x=a%20b&x=c#part")
    );
    assert_eq!(
        clean("https://a.com/?gclid=b").as_deref(),
        Some("https://a.com/")
    );
    assert!(clean("https://a.com/?X-Amz-Signature=q&utm_source=x").is_none());
    assert!(clean("javascript:alert(1)?utm_medium=b").is_none());
}
