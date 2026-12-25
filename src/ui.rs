use super::*;
pub const NEW: i32 = 1;
pub const PRIVATE: i32 = 2;
pub const NORMAL: i32 = 3;
pub const NEXT: i32 = 4;
pub const PREV: i32 = 5;
pub const CLOSE: i32 = 6;
pub const FOCUS: i32 = 7;
pub const SLEEP: i32 = 8;
pub const KEEP: i32 = 9;
pub const MENU: i32 = 10;
pub const HISTORY: i32 = 11;
pub const BOOKMARKS: i32 = 12;
pub const SHIELD: i32 = 13;
pub const CLEAR: i32 = 14;
pub const STAR: i32 = 15;
pub const BACK: i32 = 16;
pub const FORWARD: i32 = 17;
pub const RELOAD: i32 = 18;
pub const STORE_PAGE: i32 = 24;
pub const ALL_ADDONS: i32 = 26;
pub const INSTALL: i32 = 25;
pub const ECO: i32 = 23;
pub const EXTENSIONS: i32 = 22;
pub const TOGGLE: i32 = 21;
pub const REFRESH: i32 = 20;
pub const RELEASE: i32 = 19;
pub const ADDON: i32 = 40;
pub const ABOUT: i32 = 20111;
pub const DEFAULT_BROWSER: i32 = 29;
pub const LINK: i32 = 30;
pub const TAB: i32 = 100;
pub const LINKS: [(&str, &str); 4] = [
    ("Google", "https://www.google.com/"),
    ("YouTube", "https://www.youtube.com/"),
    ("GitHub", "https://github.com/"),
    ("Wikipedia", "https://ar.wikipedia.org/"),
];

const BG: u32 = 0x13151c;
const SURFACE: u32 = 0x252834;
const INPUT: u32 = 0x161822;
const LIGHT: u32 = 0xe9edf5;
const MUTED: u32 = 0xb6b4c9;
const MINT: u32 = 0xff8455;
const VIOLET: u32 = 0xc1a0ff;
const HOVER: u32 = 0x413e53;
pub const TOP: i32 = 92;
fn color(rgb: u32) -> COLORREF {
    COLORREF((rgb >> 16) | ((rgb & 255) << 16) | (rgb & 0xff00))
}
fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
unsafe fn font(size: i32, bold: bool, icons: bool) -> HFONT {
    CreateFontW(
        -size,
        0,
        0,
        0,
        if bold { 600 } else { 400 },
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY,
        0,
        if icons {
            w!("Segoe MDL2 Assets")
        } else {
            w!("Segoe UI")
        },
    )
}
pub unsafe fn create_edit(hwnd: HWND) -> Result<HWND> {
    use windows::Win32::Graphics::Dwm::*;
    let enabled = 1i32;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &enabled as *const _ as _,
        4,
    );
    let caption = color(BG);
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, &caption as *const _ as _, 4);
    let edit = CreateWindowExW(
        Default::default(),
        w!("EDIT"),
        w!(""),
        WS_VISIBLE | WS_CHILD | WINDOW_STYLE(128),
        0,
        0,
        1,
        1,
        Some(hwnd),
        Some(HMENU(4 as _)),
        None,
        None,
    )?;
    SendMessageW(
        edit,
        WM_SETFONT,
        Some(WPARAM(font(16, false, false).0 as usize)),
        None,
    );
    SendMessageW(edit, 0x00c5, Some(WPARAM(32768)), None);
    Ok(edit)
}
pub unsafe fn edit_color(dc: HDC) -> LRESULT {
    SetTextColor(dc, color(LIGHT));
    SetBkColor(dc, color(INPUT));
    SetDCBrushColor(dc, color(INPUT));
    LRESULT(GetStockObject(DC_BRUSH).0 as _)
}
pub unsafe fn load_icon() -> HICON {
    let module = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default();
    LoadIconW(Some(HINSTANCE(module.0)), PCWSTR(1 as _)).unwrap_or_default()
}
struct Canvas(HDC);
impl Canvas {
    unsafe fn panel(&self, r: RECT, bg: u32, radius: i32) {
        SelectObject(self.0, GetStockObject(DC_BRUSH));
        SelectObject(self.0, GetStockObject(NULL_PEN));
        SetDCBrushColor(self.0, color(bg));
        let _ = RoundRect(
            self.0,
            r.left,
            r.top,
            r.right + 1,
            r.bottom + 1,
            radius * 2,
            radius * 2,
        );
    }
    unsafe fn label(&self, mut r: RECT, text: &str, size: i32, fg: u32, bold: bool, center: bool) {
        let icon = text
            .chars()
            .next()
            .is_some_and(|c| ('\u{e000}'..='\u{f8ff}').contains(&c));
        let f = font(size, bold, icon);
        let old = SelectObject(self.0, f.into());
        SetTextColor(self.0, color(fg));
        SetBkMode(self.0, TRANSPARENT);
        let mut s: Vec<u16> = text.encode_utf16().collect();
        DrawTextW(
            self.0,
            &mut s,
            &mut r,
            DT_VCENTER
                | DT_SINGLELINE
                | DT_END_ELLIPSIS
                | DT_NOPREFIX
                | if center { DT_CENTER } else { DT_LEFT },
        );
        SelectObject(self.0, old);
        let _ = DeleteObject(f.into());
    }
    unsafe fn mark(&self, x: i32, y: i32, scale: i32, tint: u32) {
        for (row, offset, width) in [(0, 6, 23), (1, 0, 33), (2, 4, 17)] {
            self.panel(
                rect(
                    x + offset * scale,
                    y + row * 9 * scale,
                    width * scale,
                    5 * scale,
                ),
                tint,
                3 * scale,
            );
        }
    }
}
impl Browser {
    unsafe fn size(&self) -> (i32, i32) {
        let mut r = RECT::default();
        let _ = GetClientRect(self.hwnd, &mut r);
        (r.right, r.bottom)
    }
    pub unsafe fn focus(&self) {
        self.editing.set(true);
        let _ = SetFocus(Some(self.edit));
        SendMessageW(self.edit, 0xb1, Some(WPARAM(0)), Some(LPARAM(-1)));
    }
    fn installable(&self) -> bool {
        let page = self.page();
        !page.private && crate::store::detail(&page.url.borrow()).is_some()
    }
    fn visible_icons(&self, width: i32) -> i32 {
        if self.page().private {
            return 0;
        }
        let available = (width - 524 - if self.installable() { 148 } else { 0 }).max(34);
        (self.buttons.borrow().len() as i32).min((available / 34).min(9))
    }
    pub unsafe fn layout(&self) {
        let (w, h) = self.size();
        if self.restore.get().is_some() {
            if let Some(c) = self.controller() {
                let _ = c.SetBounds(rect(0, 0, w, h));
            }
            return;
        }
        let _ = MoveWindow(
            self.edit,
            168,
            55,
            (w - 374 - self.visible_icons(w) * 34 - if self.installable() { 148 } else { 0 })
                .max(40),
            23,
            true,
        );
        if let Some(c) = self.controller() {
            let dock = panel::layout(w, h);
            let _ = c.SetBounds(rect(0, TOP, (w - dock).max(1), (h - TOP).max(1)));
        }
        redraw(self.hwnd);
    }
    unsafe fn elements(&self, mut emit: impl FnMut(i32, RECT)) {
        let (w, h) = self.size();
        let n = self.tabs.borrow().len();
        if n == 0 {
            return;
        }
        let cap = ((w - 201) / 138).max(1) as usize;
        let i = self.index.get();
        let begin = self
            .first
            .get()
            .min(i)
            .max((i + 1).saturating_sub(cap))
            .min(n.saturating_sub(cap));
        self.first.set(begin);
        let width = ((w - 201) / (n.min(cap) as i32)).min(232);
        let mut x = 9;
        for j in begin..n.min(begin + cap) {
            emit(TAB + j as i32 * 2, rect(x, 5, width - 33, 34));
            emit(TAB + j as i32 * 2 + 1, rect(x + width - 33, 5, 29, 34));
            x += width;
        }
        emit(NEW, rect(x + 4, 5, 32, 34));
        if n > cap {
            emit(PREV, rect(w - 150, 5, 30, 34));
            emit(NEXT, rect(w - 117, 5, 30, 34));
        }
        emit(SLEEP, rect(w - 45, 5, 35, 34));
        let icons = self.visible_icons(w);
        for i in 0..icons {
            emit(ADDON + i, rect(w - 163 - 34 * (icons - i), 49, 32, 34));
        }
        for (id, x) in [
            (BACK, 8),
            (FORWARD, 46),
            (RELOAD, 84),
            (FOCUS, 127),
            (STAR, w - 201 - icons * 34),
            (MENU, w - 45),
        ] {
            emit(id, rect(x, 49, 34, 34));
        }
        if self.installable() {
            emit(INSTALL, rect(w - 350 - icons * 34, 51, 142, 30));
        }
        if !self.page().private {
            emit(ALL_ADDONS, rect(w - 160, 49, 32, 34));
            emit(HISTORY, rect(w - 89, 5, 32, 34));
        }
        emit(SHIELD, rect(w - 123, 49, 70, 34));
        if self.controller().is_none() {
            let y = (h + TOP) / 2 - 22;
            emit(FOCUS, rect(w / 2 - 260, y, 520, 54));
            for k in 0..4 {
                emit(LINK + k, rect(w / 2 - 260 + k * 132, y + 80, 124, 52));
            }
        }
    }
    pub unsafe fn hit(&self, x: i32, y: i32) -> i32 {
        if self.restore.get().is_some() {
            return 0;
        }
        let mut found = 0;
        self.elements(|id, r| {
            if x >= r.left && x < r.right && y >= r.top && y < r.bottom {
                found = id;
            }
        });
        found
    }
    pub unsafe fn paint(&self) {
        let mut ps = PAINTSTRUCT::default();
        let screen = BeginPaint(self.hwnd, &mut ps);
        let (w, h) = self.size();
        if w > 0 && h > 0 && !self.tabs.borrow().is_empty() {
            let height = if self.controller().is_some() { TOP } else { h };
            let dc = CreateCompatibleDC(Some(screen));
            let bmp = CreateCompatibleBitmap(screen, w, height);
            let prev = SelectObject(dc, bmp.into());
            let c = Canvas(dc);
            c.panel(rect(0, 0, w, height), BG, 0);
            c.panel(rect(0, 41, w, 51), SURFACE, 0);
            c.panel(
                rect(124, 48, w - 285 - self.visible_icons(w) * 34, 36),
                INPUT,
                18,
            );
            let p = self.page();
            let tint = if p.private { VIOLET } else { MINT };
            if self.controller().is_none() {
                let y = (h + TOP) / 2 - 22;
                let hsky = (h - TOP).max(1);
                let rgb = |a: u32, b: u32, t: i32| -> u32 {
                    let mut result = 0;
                    for shift in [0, 8, 16] {
                        let x = ((a >> shift) & 255) as i32;
                        let z = ((b >> shift) & 255) as i32;
                        result |= ((x + (z - x) * t / 100) as u32) << shift;
                    }
                    result
                };
                let sky = if p.private {
                    [0x100e25, 0x302555, 0x965c9a]
                } else {
                    [0x0d152e, 0x34305c, 0xc27179]
                };
                for j in 0..150 {
                    let shade = if j < 65 {
                        rgb(sky[0], sky[1], j * 100 / 65)
                    } else {
                        rgb(sky[1], sky[2], (j - 65) * 100 / 85)
                    };
                    c.panel(
                        rect(0, TOP + j * hsky / 150, w, (hsky / 150 + 1).max(1)),
                        shade,
                        0,
                    );
                }
                for j in 0..88 {
                    let x = (j * 1787 + 317) % w;
                    let dy = (j * j * 331 + 29) % ((hsky * 4 / 9).max(1));
                    c.panel(
                        rect(x, TOP + dy, 1 + j % 2, 1 + j % 2),
                        if j % 6 == 0 { 0xb9b5d7 } else { 0x635e85 },
                        0,
                    );
                }
                let d = (hsky / 7).min(w / 9);
                if w >= 870 {
                    c.panel(
                        rect(w * 83 / 100 - d / 2, TOP + hsky * 59 / 100, d, d),
                        if p.private { 0xd5c4ff } else { 0xffc194 },
                        d / 2,
                    );
                }
                for (k, tone) in [0x5c4670, 0x393456, 0x282942, 0x161b30, 0x101425]
                    .iter()
                    .enumerate()
                {
                    let mut points = vec![POINT { x: 0, y: h }];
                    for step in 0..=64 {
                        let t = step as f64 / 64.0;
                        let layer = k as f64;
                        let ridge = 0.66
                            + 0.07 * layer
                            + 0.068 * (t * 9.0 + 1.6 * layer).sin()
                            + 0.027 * (t * 21.0 + layer).sin()
                            + 0.01 * (t * 79.0 + layer).cos();
                        points.push(POINT {
                            x: w * step / 64,
                            y: TOP + (hsky as f64 * ridge) as i32,
                        });
                    }
                    points.push(POINT { x: w, y: h });
                    SetDCBrushColor(dc, color(*tone));
                    let _ = Polygon(dc, &points);
                }
                if h >= 605 {
                    let tabs = self.tabs.borrow();
                    let group = || tabs.iter().filter(|t| t.page.private == p.private);
                    let counts = [
                        group().map(|t| t.page.blocked.get()).sum::<u64>(),
                        group()
                            .filter(|t| t.page.sleeping.get() || t.page.discarded.get())
                            .count() as u64,
                        group().count() as u64,
                    ];
                    for (i, n) in counts.iter().enumerate() {
                        let x = 24 + 137 * i as i32;
                        c.label(
                            rect(x, TOP + 21, 132, 40),
                            &n.to_string(),
                            33,
                            [0xff976b, 0x80ded7, 0xc7b6ff][i],
                            true,
                            true,
                        );
                        c.label(
                            rect(x, TOP + 64, 132, 20),
                            ["طلبات محجوبة", "تبويبات نائمة", "تبويبات مفتوحة"][i],
                            14,
                            0xe0e0f4,
                            false,
                            true,
                        );
                    }
                    let mut local = windows::Win32::Foundation::SYSTEMTIME::default();
                    #[link(name = "kernel32")]
                    extern "system" {
                        fn GetLocalTime(lp: *mut windows::Win32::Foundation::SYSTEMTIME);
                    }
                    GetLocalTime(&mut local);
                    c.label(
                        rect(w - 202, TOP + 15, 180, 61),
                        &format!("{:02}:{:02}", local.wHour, local.wMinute),
                        50,
                        LIGHT,
                        false,
                        true,
                    );
                    c.label(
                        rect(w - 202, TOP + 73, 180, 22),
                        &format!("{:02} / {:02} / {}", local.wDay, local.wMonth, local.wYear),
                        14,
                        0xc6c8df,
                        false,
                        true,
                    );
                }
                c.mark(w / 2 - 106, y - 76, 2, tint);
                c.label(
                    rect(w / 2 - 29, y - 92, 192, 64),
                    "Breeze",
                    46,
                    LIGHT,
                    true,
                    false,
                );
                c.label(
                    rect(0, h - 44, w, 26),
                    if p.private {
                        "تصفّح خاص"
                    } else if self.eco.get() {
                        "توفير الذاكرة المكثّف مفعّل"
                    } else {
                        "BREEZE     /     DUSK"
                    },
                    13,
                    MUTED,
                    false,
                    true,
                );
            }
            self.elements(|id, r| {
                let hover = self.hover.get() == id;
                let x = r.left;
                let y = r.top;
                let mut fg = if hover { LIGHT } else { MUTED };
                if id >= TAB {
                    let j = ((id - TAB) / 2) as usize;
                    let page = self.tabs.borrow()[j].page.clone();
                    let active = j == self.index.get();
                    let accent = if page.private { VIOLET } else { MINT };
                    if id % 2 == 0 {
                        if active || hover {
                            c.panel(
                                rect(x, y, r.right - x + 29, 36),
                                if active { SURFACE } else { HOVER },
                                9,
                            );
                        }
                        if active {
                            c.panel(rect(x, 31, r.right - x + 29, 11), SURFACE, 0);
                            c.panel(rect(x + 14, 5, r.right - x + 1, 2), accent, 1);
                        }
                        let symbol = if page.discarded.get() {
                            "\u{e72c}"
                        } else if page.sleeping.get() {
                            "\u{e708}"
                        } else if page.keep.get() {
                            "\u{e718}"
                        } else if page.private {
                            "\u{e72e}"
                        } else if page.loading.get() {
                            "\u{e895}"
                        } else {
                            "\u{e774}"
                        };
                        c.label(
                            rect(x + 6, y, 26, 34),
                            symbol,
                            14,
                            if active || page.private {
                                accent
                            } else {
                                MUTED
                            },
                            false,
                            true,
                        );
                        let title = page.title.borrow();
                        c.label(
                            rect(x + 36, y, r.right - x - 38, 34),
                            if title.is_empty() {
                                if page.private {
                                    "تبويب خاص"
                                } else {
                                    "تبويب جديد"
                                }
                            } else {
                                &title
                            },
                            14,
                            if active { LIGHT } else { MUTED },
                            active,
                            false,
                        );
                    } else {
                        if hover {
                            c.panel(rect(x + 2, y + 5, 24, 24), HOVER, 6);
                        }
                        c.label(r, "\u{e711}", 11, fg, false, true);
                    }
                    return;
                }
                if id >= ADDON {
                    if hover {
                        c.panel(r, HOVER, 8);
                    }
                    let items = self.buttons.borrow();
                    let item = &items[(id - ADDON) as usize];
                    if let Some(icon) = item.icon {
                        let _ = DrawIconEx(dc, x + 6, y + 7, icon, 20, 20, 0, None, DI_NORMAL);
                    } else {
                        let label = item.name.chars().next().unwrap_or('+').to_string();
                        c.panel(rect(x + 5, y + 6, 22, 22), 0x254346, 7);
                        c.label(r, &label, 15, MINT, true, true);
                    }
                    return;
                }
                if id >= LINK {
                    let k = (id - LINK) as usize;
                    c.panel(r, if hover { HOVER } else { SURFACE }, 13);
                    c.label(
                        rect(x + 10, y, 24, 52),
                        ["G", "▶", "⌘", "W"][k],
                        18,
                        [0x82b4ff, 0xff858c, MINT, 0xd4c8ff][k],
                        true,
                        true,
                    );
                    c.label(rect(x + 36, y, 82, 52), LINKS[k].0, 14, LIGHT, true, true);
                    return;
                }
                if id == FOCUS && y > TOP {
                    c.panel(
                        rect(x - 1, y - 1, 522, 56),
                        if hover { tint } else { 0x54506a },
                        28,
                    );
                    c.panel(r, 0x1f2131, 26);
                    c.label(rect(x + 14, y, 40, 54), "\u{e721}", 19, tint, false, true);
                    c.label(
                        r,
                        match self.engine.get() {
                            1 => "ابحث في Brave أو اكتب عنوانًا",
                            2 => "ابحث في Google أو اكتب عنوانًا",
                            _ => "ابحث في DuckDuckGo أو اكتب عنوانًا",
                        },
                        18,
                        LIGHT,
                        false,
                        true,
                    );
                    c.label(
                        rect(r.right - 82, y, 68, 54),
                        "Ctrl + L",
                        13,
                        MUTED,
                        false,
                        true,
                    );
                    return;
                }
                if hover {
                    c.panel(r, HOVER, 10);
                }
                if id == INSTALL {
                    c.panel(r, if hover { 0xffbea2 } else { MINT }, 15);
                    c.label(
                        r,
                        if crate::store::busy() {
                            "جارٍ التحقّق…"
                        } else {
                            "تثبيت في Breeze"
                        },
                        14,
                        INPUT,
                        true,
                        true,
                    );
                    return;
                }
                if id == SHIELD {
                    c.panel(r, if hover { 0x643c32 } else { 0x49312e }, 16);
                    c.label(
                        rect(x + 4, y, 28, 34),
                        "\u{ea18}",
                        17,
                        if p.exempt(&p.url.borrow()) {
                            0xffba66
                        } else {
                            MINT
                        },
                        false,
                        true,
                    );
                    c.label(
                        rect(x + 31, y, 35, 34),
                        &p.blocked.get().to_string(),
                        14,
                        MINT,
                        true,
                        true,
                    );
                    return;
                }
                let glyph = match id {
                    NEW => "\u{e710}",
                    PREV => "\u{e76b}",
                    NEXT => "\u{e76c}",
                    SLEEP => {
                        fg = MINT;
                        "\u{e708}"
                    }
                    BACK => "\u{e72b}",
                    FORWARD => "\u{e72a}",
                    RELOAD => {
                        if p.loading.get() {
                            "\u{e711}"
                        } else {
                            "\u{e72c}"
                        }
                    }
                    ALL_ADDONS => {
                        if quality::busy() {
                            fg = MINT;
                            "\u{e895}"
                        } else {
                            "\u{e74c}"
                        }
                    }
                    HISTORY => "\u{e81c}",
                    MENU => "\u{e700}",
                    STAR => {
                        if self.stars.borrow().contains(&*p.url.borrow()) {
                            fg = 0xffcf71;
                            "\u{e735}"
                        } else {
                            "\u{e734}"
                        }
                    }
                    FOCUS => {
                        if p.url.borrow().starts_with("https://") {
                            fg = tint;
                            "\u{e72e}"
                        } else if p.url.borrow().starts_with("http://") {
                            fg = 0xffba66;
                            "\u{e7ba}"
                        } else {
                            "\u{e721}"
                        }
                    }
                    _ => "",
                };
                c.label(r, glyph, 16, fg, false, true);
            });
            let _ = BitBlt(screen, 0, 0, w, height, Some(dc), 0, 0, SRCCOPY);
            SelectObject(dc, prev);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(dc);
        }
        let _ = EndPaint(self.hwnd, &ps);
    }
    pub unsafe fn menu(&self, id: i32) -> Fallible<()> {
        let m = CreatePopupMenu()?;
        let add = |key: i32, s: &str| {
            AppendMenuW(
                m,
                MF_STRING,
                key as usize,
                &HSTRING::from(s.replace('&', "&&")),
            )
        };
        let sep = || AppendMenuW(m, MF_SEPARATOR, 0, None);
        let p = self.page();
        let list = match id {
            HISTORY => self.history.borrow().clone(),
            BOOKMARKS => self.stars.borrow().clone(),
            _ => Vec::new(),
        };
        if id == HISTORY || id == BOOKMARKS {
            if list.is_empty() {
                AppendMenuW(m, MF_DISABLED, 0, w!("لا توجد صفحات"))?;
            }
            for (i, url) in list.iter().enumerate() {
                let name = url.chars().take(82).collect::<String>();
                add(1000 + i as i32, &name)?;
            }
            if id == HISTORY && !list.is_empty() {
                sep()?;
                add(CLEAR, "مسح سجل Breeze")?;
            }
        } else if id == SHIELD {
            AppendMenuW(
                m,
                MF_DISABLED,
                0,
                &HSTRING::from(format!("طلبات محجوبة في التبويب   {}", p.blocked.get())),
            )?;
            AppendMenuW(m, MF_DISABLED, 0, w!("EasyList + EasyPrivacy"))?;
            let exempt = p.exempt(&p.url.borrow());
            if !exempt {
                AppendMenuW(
                    m,
                    MF_DISABLED,
                    0,
                    w!("حماية البصمة • Canvas و WebGL و Web Audio"),
                )?;
            }
            if guard::permitted(&p.url.borrow()) {
                add(
                    TOGGLE,
                    if exempt {
                        "استئناف الحجب وحماية البصمة للموقع"
                    } else {
                        "إيقاف الحجب وحماية البصمة للموقع في هذا التبويب"
                    },
                )?;
            }
            sep()?;
            let status = self
                .runtime
                .borrow()
                .as_ref()
                .map(|(_, m)| m.status.borrow().clone())
                .unwrap_or_else(|| "القوائم المدمجة".into());
            AppendMenuW(m, MF_DISABLED, 0, &HSTRING::from(status))?;
            add(REFRESH, "التحقق من تحديث القوائم الآن")?;
        } else {
            add(NORMAL, "تبويب عادي")?;
            add(PRIVATE, "تبويب خاص\tCtrl+Shift+N")?;
            sep()?;
            if !p.private {
                add(ENGINE, "محرك البحث…")?;
                add(STORE_PAGE, "متجر كروم")?;
                add(EXTENSIONS, "الإضافات")?;
            }
            add(FIND_TAB, "التبويبات المفتوحة\tCtrl+Shift+A")?;
            if !p.private {
                if !self.closed.borrow().is_empty() {
                    add(REOPEN, "إعادة فتح آخر تبويب مغلق\tCtrl+Shift+T")?;
                }
                add(READ, "قائمة القراءة")?;
                if guard::permitted(&p.url.borrow()) {
                    add(
                        SAVE,
                        if load(self.folder.join("reading.txt")).contains(&*p.url.borrow()) {
                            "إزالة من قائمة القراءة\tCtrl+Shift+D"
                        } else {
                            "إضافة إلى قائمة القراءة\tCtrl+Shift+D"
                        },
                    )?;
                }
            }
            if guard::permitted(&p.url.borrow()) {
                add(DUP, "فتح نسخة من الصفحة")?;
            }
            if library::clean(&p.url.borrow()).is_some() {
                add(CLEAN, "فتح الرابط بدون معاملات التتبع")?;
            }
            if self.controller().is_some() {
                add(ZOOM_IN, "تكبير\tCtrl +")?;
                add(ZOOM_OUT, "تصغير\tCtrl −")?;
                add(RESET_ZOOM, "الحجم الأصلي\tCtrl+0")?;
            }
            add(DEFAULT_BROWSER, "تعيين Breeze متصفحًا افتراضيًا…")?;
            add(BOOKMARKS, "المفضلة")?;
            add(HISTORY, "السجل\tCtrl+H")?;
            sep()?;
            let sleeping = self
                .tabs
                .borrow()
                .iter()
                .filter(|t| t.page.sleeping.get())
                .count();
            add(
                SLEEP,
                &format!("تعليق الخاملة الآن (تلقائي بعد ١٠–١٥ ثانية)   •   {sleeping} معلّق"),
            )?;
            add(
                ECO,
                if self.eco.get() {
                    "إيقاف توفير الذاكرة المكثّف"
                } else {
                    "تشغيل توفير الذاكرة المكثّف…"
                },
            )?;
            add(RELEASE, "تحرير ذاكرة المعلّقة وإعادة تحميلها لاحقًا…")?;
            add(
                KEEP,
                if p.keep.get() {
                    "السماح بتعليق هذا التبويب"
                } else {
                    "إبقاء هذا التبويب نشطًا"
                },
            )?;
            sep()?;
            add(ABOUT, "حول Breeze")?;
            add(CLOSE, "إغلاق التبويب\tCtrl+W")?;
        }
        let mut bounds = RECT::default();
        GetWindowRect(self.hwnd, &mut bounds)?;
        let pt = POINT {
            x: bounds.right - 24,
            y: bounds.top + 124,
        };
        let choice = TrackPopupMenu(
            m,
            TPM_RETURNCMD | TPM_RIGHTALIGN,
            pt.x,
            pt.y,
            None,
            self.hwnd,
            None,
        )
        .0;
        DestroyMenu(m)?;
        if matches!(id, HISTORY | BOOKMARKS) && choice >= 1000 {
            if let Some(url) = list.get((choice - 1000) as usize) {
                self.visit(url)?;
            }
        } else if choice > 0 {
            queue(self.hwnd, Action::Click(choice));
        }
        Ok(())
    }
}
