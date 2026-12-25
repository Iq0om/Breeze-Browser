use super::*;
pub struct Data {
    pub html: String,
    pub mode: i32,
    pub keys: Vec<String>,
}
pub fn make(b: &Browser, mode: i32) -> Fallible<Data> {
    if mode == ABOUT {
        return Ok(Data {
            mode,
            keys: vec![],
            html: include_str!("about.html")
                .replace("__VERSION__", env!("CARGO_PKG_VERSION"))
                .replace("__STATE__", &upgrade::state()),
        });
    }
    let mut keys = Vec::new();
    let mut rows = Vec::new();
    if mode == ALL_ADDONS {
        for t in b.buttons.borrow().iter() {
            let desc = if t.id == toolbar::MDM {
                "إدارة التنزيلات والفيديو"
            } else if t.side.is_some() {
                "لوحة جانبية"
            } else if t.popup.is_some() {
                "لوحة الإضافة"
            } else if t.options.is_some() {
                "إعدادات الإضافة"
            } else {
                "تعمل في الخلفية"
            };
            keys.push(t.id.clone());
            rows.push((t.name.clone(), desc.to_string()));
        }
    } else {
        for u in if mode == HISTORY {
            &b.history
        } else {
            &b.stars
        }
        .borrow()
        .iter()
        .take(500)
        {
            if u.len() > 8192 {
                continue;
            }
            if let Ok(url) = url::Url::parse(u) {
                rows.push((
                    if mode == BOOKMARKS {
                        b.marks.name(u)
                    } else {
                        url.host_str().unwrap_or("").to_string()
                    },
                    u.chars().take(512).collect(),
                ));
                keys.push(u.clone());
            }
        }
    }
    let label = if mode == HISTORY {
        "history"
    } else if mode == BOOKMARKS {
        "stars"
    } else {
        "apps"
    };
    let data = serde_json::to_string(&(label, rows))?
        .replace('<', "\\u003c")
        .replace('>', "\\u003e");
    Ok(Data {
        html: include_str!("hub.html").replace("__DATA__", &data),
        mode,
        keys,
    })
}
pub unsafe fn dispatch(b: &Browser, mode: i32, cmd: String, key: String) -> Fallible<()> {
    if mode == ABOUT {
        match cmd.as_str() {
            "check" => upgrade::manual(),
            "restart" => upgrade::restart(b)?,
            "release" => b.open(
                false,
                "https://github.com/Iq0om/Breeze-Browser/releases/latest",
            )?,
            _ => {}
        }
        return Ok(());
    }
    if b.page().private {
        return Ok(());
    }
    panel::close();
    match cmd.as_str() {
        "apps" => panel::hub(b, ALL_ADDONS)?,
        "history" => panel::hub(b, HISTORY)?,
        "stars" => panel::hub(b, BOOKMARKS)?,
        "store" => b.open(false, store::HOME)?,
        "manage" => extensions::manage(b)?,
        "clear" if mode == HISTORY => {
            if MessageBoxW(
                Some(b.hwnd),
                w!("مسح قائمة سجل Breeze والتبويبات المغلقة؟ لا تتأثر بيانات تسجيل الدخول."),
                w!("Breeze"),
                MB_YESNO | MB_DEFBUTTON2,
            ) == IDYES
            {
                b.handle(Action::Click(CLEAR))?;
            }
            panel::hub(b, HISTORY)?;
        }
        "open" | "options" if mode == ALL_ADDONS => {
            let i = b.buttons.borrow().iter().position(|x| x.id == key);
            if let Some(i) = i {
                toolbar::click(b, i, cmd == "options")?
            }
        }
        "open" if guard::permitted(&key) => b.open(false, &key)?,
        "remove" if mode == HISTORY || mode == BOOKMARKS => {
            let (list, file) = if mode == HISTORY {
                (&b.history, "history.txt")
            } else {
                (&b.stars, "stars.txt")
            };
            let mut next = list.borrow().clone();
            next.retain(|s| *s != key);
            if mode == BOOKMARKS {
                b.store_marks(next)?;
            } else {
                fs::write(b.folder.join(file), next.join("\n"))?;
                list.replace(next);
            }
            if mode == HISTORY {
                b.closed.borrow_mut().retain(|s| *s != key);
            }
            redraw(b.hwnd);
            panel::hub(b, mode)?;
        }
        _ => {}
    }
    Ok(())
}
