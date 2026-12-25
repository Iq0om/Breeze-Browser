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

fn mapped(rgb: u32) -> u32 {
    if !theme::light() {
        return rgb;
    }
    match rgb {
        BG => 0xe6ebf3,
        0x303442 => 0xffffff,
        0x222632 => 0xd8e0ed,
        SURFACE => 0xf5f7fb,
        INPUT => 0xffffff,
        LIGHT => 0x14233b,
        MUTED => 0x495975,
        MINT => 0xb44117,
        VIOLET => 0x6639b8,
        HOVER => 0xdce5f2,
        0x1d1e24 => 0xffffff,
        0x393b44 => 0xd9e0eb,
        0x1f2131 => 0xffffff,
        0x54506a => 0xb1bfd4,
        0x49312e => 0xffe6d8,
        0x643c32 => 0xffd7c2,
        0xffba66 | 0xffcf71 => 0x915300,
        0x354654 | 0x254346 => 0xffe8de,
        0xff976b => 0xb33d15,
        0x80ded7 => 0x00615d,
        0xc7b6ff => 0x5730a0,
        0x82b4ff => 0x2051a4,
        0xff858c => 0xb81636,
        0xd4c8ff => 0x5730a0,
        0xe0e0f4 | 0xc6c8df => 0x30405a,
        0x635e85 | 0xb9b5d7 => 0xffffff,
        0xffbea2 => 0x95351a,
        0x5c4670 => 0xc8c7dd,
        0x393456 => 0xb9bdd6,
        0x282942 => 0xaeb7d3,
        0x161b30 => 0xa1b2d0,
        0x101425 => 0x93a9cb,
        _ => rgb,
    }
}
fn color(rgb: u32) -> COLORREF {
    let rgb = mapped(rgb);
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
struct Face(HFONT);
impl Drop for Face {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.0.into());
        }
    }
}
thread_local! {
 static FACES:RefCell<std::collections::HashMap<(i32,bool,bool),Face>>=RefCell::new(std::collections::HashMap::new());
}
unsafe fn font(size: i32, bold: bool, icons: bool) -> HFONT {
    let size = if !icons && (13..=15).contains(&size) {
        size + 1
    } else {
        size
    };
    FACES.with(|cache| {
        cache
            .borrow_mut()
            .entry((size, bold, icons))
            .or_insert_with(|| Face(make_font(size, bold, icons)))
            .0
    })
}
pub const PLEX: &[u8] = include_bytes!("../fonts/IBMPlexSansArabic-Regular.ttf");
const PLEX_BOLD: &[u8] = include_bytes!("../fonts/IBMPlexSansArabic-Bold.ttf");
fn has_plex() -> bool {
    static LOADED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *LOADED.get_or_init(|| {
        [PLEX, PLEX_BOLD].iter().all(|data| {
            let mut count = 0;
            let handle = unsafe {
                AddFontMemResourceEx(
                    data.as_ptr().cast(),
                    data.len() as u32,
                    None,
                    &raw mut count,
                )
            };
            !handle.is_invalid() && count > 0
        })
    })
}
#[test]
fn bundled_font() {
    unsafe {
        assert!(has_plex());
        let dc = CreateCompatibleDC(None);
        for bold in [false, true] {
            let old = SelectObject(dc, font(16, bold, false).into());
            let mut face = [0u16; 64];
            GetTextFaceW(dc, Some(&mut face));
            assert_eq!(
                String::from_utf16_lossy(&face).trim_end_matches(char::from(0)),
                "IBM Plex Sans Arabic"
            );
            SelectObject(dc, old);
        }
        let _ = DeleteDC(dc);
    }
}
unsafe fn make_font(size: i32, bold: bool, icons: bool) -> HFONT {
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
        } else if has_plex() {
            w!("IBM Plex Sans Arabic")
        } else {
            w!("Segoe UI")
        },
    )
}
pub unsafe fn caption(hwnd: HWND) {
    use windows::Win32::Graphics::Dwm::*;
    let enabled = i32::from(!theme::light());
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &enabled as *const _ as _,
        4,
    );
    let caption = color(BG);
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, &caption as *const _ as _, 4);
}
pub unsafe fn create_edit(hwnd: HWND) -> Result<HWND> {
    caption(hwnd);
    let edit = CreateWindowExW(
        Default::default(),
        w!("EDIT"),
        w!(""),
        WS_VISIBLE | WS_CHILD | WINDOW_STYLE(128 | 256),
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
        Some(WPARAM(font(17, false, false).0 as usize)),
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
fn clock_text(hour: u16, minute: u16) -> (String, &'static str) {
    let h = match hour % 12 {
        0 => 12,
        n => n,
    };
    (
        format!("{h}:{minute:02}"),
        if hour < 12 {
            crate::lang::pick("ص", "AM")
        } else {
            crate::lang::pick("م", "PM")
        },
    )
}
fn riyadh_time() -> SYSTEMTIME {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemTimeAsFileTime(time: *mut FILETIME);
    }
    let mut utc = FILETIME::default();
    unsafe { GetSystemTimeAsFileTime(&mut utc) };
    saudi_time(utc)
}
fn saudi_time(utc: FILETIME) -> SYSTEMTIME {
    // Riyadh observes UTC+03:00 year round. Shift the date and time together.
    let ticks = ((u64::from(utc.dwHighDateTime) << 32) | u64::from(utc.dwLowDateTime))
        + 3 * 3600 * 10_000_000;
    let shifted = FILETIME {
        dwHighDateTime: (ticks >> 32) as u32,
        dwLowDateTime: ticks as u32,
    };
    let mut out = SYSTEMTIME::default();
    #[link(name = "kernel32")]
    extern "system" {
        fn FileTimeToSystemTime(time: *const FILETIME, out: *mut SYSTEMTIME) -> BOOL;
    }
    unsafe {
        let _ = FileTimeToSystemTime(&shifted, &mut out);
    }
    out
}
#[test]
fn saudi_clock() {
    for (hour, minute, time, period) in [
        (0, 0, "12:00", crate::lang::pick("ص", "AM")),
        (9, 5, "9:05", crate::lang::pick("ص", "AM")),
        (11, 59, "11:59", crate::lang::pick("ص", "AM")),
        (12, 0, "12:00", crate::lang::pick("م", "PM")),
        (13, 7, "1:07", crate::lang::pick("م", "PM")),
        (23, 59, "11:59", crate::lang::pick("م", "PM")),
    ] {
        assert_eq!(clock_text(hour, minute), (time.to_owned(), period));
    }
    let ticks = 21u64 * 3600 * 10_000_000;
    let t = saudi_time(FILETIME {
        dwHighDateTime: (ticks >> 32) as u32,
        dwLowDateTime: ticks as u32,
    });
    assert_eq!((t.wDay, t.wHour), (2, 0));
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
        let rtl = !icon
            && text
                .chars()
                .find(|c| c.is_alphabetic())
                .is_some_and(|c| matches!(c as u32, 0x590..=0x8ff));
        let f = font(if rtl { size.max(16) } else { size }, bold, icon);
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
                | if rtl { DT_RTLREADING } else { DT_LEFT }
                | if center {
                    DT_CENTER
                } else if rtl {
                    DT_RIGHT
                } else {
                    DT_LEFT
                },
        );
        SelectObject(self.0, old);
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
            (w - 338 - self.visible_icons(w) * 34 - if self.installable() { 148 } else { 0 })
                .max(40),
            23,
            true,
        );
        if let Some(c) = self.controller() {
            let dock = panel::layout(w, h, self.top());
            let _ = c.SetBounds(rect(
                0,
                self.top(),
                (w - dock).max(1),
                (h - self.top()).max(1),
            ));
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
            emit(ADDON + i, rect(w - 127 - 34 * (icons - i), 49, 32, 34));
        }
        for (id, x) in [
            (BACK, 8),
            (FORWARD, 46),
            (RELOAD, 84),
            (FOCUS, 127),
            (STAR, w - 165 - icons * 34),
            (MENU, w - 45),
        ] {
            emit(id, rect(x, 49, 34, 34));
        }
        if self.installable() {
            emit(INSTALL, rect(w - 314 - icons * 34, 51, 142, 30));
        }
        if !self.page().private {
            emit(ALL_ADDONS, rect(w - 124, 49, 32, 34));
            emit(HISTORY, rect(w - 89, 5, 32, 34));
        }
        if self.top() > 92 {
            emit(BOOKMARKS, rect(7, 93, 32, 28));
            let mut x = 47;
            let stars = self.stars.borrow();
            for (i, u) in stars.iter().enumerate() {
                let name = self.marks.name(u);
                let width = (name
                    .chars()
                    .take(22)
                    .map(|ch| if ch.is_ascii() { 8 } else { 10 })
                    .sum::<i32>()
                    + 42)
                    .clamp(62, 174);
                if x + width > w - 42 {
                    emit(MORE, rect(w - 38, 93, 31, 28));
                    break;
                }
                emit(-1 - i as i32, rect(x, 93, width, 28));
                x += width + 3;
            }
        }
        emit(SHIELD, rect(w - 87, 49, 34, 34));
        if self.controller().is_none() {
            let y = (h + self.top()) / 2 - 22;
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
            let height = if self.controller().is_some() {
                self.top()
            } else {
                h
            };
            let dc = CreateCompatibleDC(Some(screen));
            let bmp = CreateCompatibleBitmap(screen, w, height);
            let prev = SelectObject(dc, bmp.into());
            let c = Canvas(dc);
            c.panel(rect(0, 0, w, height), BG, 0);
            c.panel(rect(0, 41, w, 51), SURFACE, 0);
            c.panel(
                rect(124, 48, w - 249 - self.visible_icons(w) * 34, 36),
                INPUT,
                18,
            );
            let p = self.page();
            if self.top() > 92 {
                c.panel(rect(0, 91, w, 34), SURFACE, 0);
                c.panel(rect(42, 99, 1, 16), HOVER, 0);
                if self.stars.borrow().is_empty() {
                    c.label(
                        rect(56, 92, w - 64, 30),
                        crate::lang::pick(
                            "اضغط على النجمة أو Ctrl+D لإضافة موقع إلى شريط المفضلة",
                            "Click the star or press Ctrl+D to add a bookmark",
                        ),
                        14,
                        MUTED,
                        false,
                        false,
                    );
                }
            }
            let tint = if p.private { VIOLET } else { MINT };
            if self.controller().is_none() {
                let y = (h + self.top()) / 2 - 22;
                let hsky = (h - self.top()).max(1);
                let rgb = |a: u32, b: u32, t: i32| -> u32 {
                    let mut result = 0;
                    for shift in [0, 8, 16] {
                        let x = ((a >> shift) & 255) as i32;
                        let z = ((b >> shift) & 255) as i32;
                        result |= ((x + (z - x) * t / 100) as u32) << shift;
                    }
                    result
                };
                let sky = if theme::light() {
                    if p.private {
                        [0xeae2ff, 0xdedbff, 0xffebe6]
                    } else {
                        [0xcce6fc, 0xebf4ff, 0xffdfc7]
                    }
                } else if p.private {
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
                        rect(0, self.top() + j * hsky / 150, w, (hsky / 150 + 1).max(1)),
                        shade,
                        0,
                    );
                }
                for j in 0..88 {
                    let x = (j * 1787 + 317) % w;
                    let dy = (j * j * 331 + 29) % ((hsky * 4 / 9).max(1));
                    c.panel(
                        rect(x, self.top() + dy, 1 + j % 2, 1 + j % 2),
                        if j % 6 == 0 { 0xb9b5d7 } else { 0x635e85 },
                        0,
                    );
                }
                let d = (hsky / 7).min(w / 9);
                if w >= 870 {
                    c.panel(
                        rect(w * 83 / 100 - d / 2, self.top() + hsky * 59 / 100, d, d),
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
                            y: self.top() + (hsky as f64 * ridge) as i32,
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
                            rect(x, self.top() + 21, 132, 40),
                            &n.to_string(),
                            33,
                            [0xff976b, 0x80ded7, 0xc7b6ff][i],
                            true,
                            true,
                        );
                        c.label(
                            rect(x, self.top() + 64, 132, 20),
                            [
                                crate::lang::pick("طلبات محجوبة", "Blocked requests"),
                                crate::lang::pick("تبويبات نائمة", "Sleeping tabs"),
                                crate::lang::pick("تبويبات مفتوحة", "Open tabs"),
                            ][i],
                            14,
                            0xe0e0f4,
                            false,
                            true,
                        );
                    }
                    let local = riyadh_time();
                    let (time, period) = clock_text(local.wHour, local.wMinute);
                    let x = w - 212;
                    let y = self.top() + if w < 645 { 90 } else { 15 };
                    c.label(rect(x + 36, y, 146, 61), &time, 48, LIGHT, true, true);
                    c.label(rect(x, y + 9, 36, 48), period, 24, 0x80ded7, true, true);
                    c.label(
                        rect(x, y + 58, 182, 22),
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
                        crate::lang::pick("تصفّح خاص", "Private browsing")
                    } else if self.eco.get() {
                        crate::lang::pick(
                            "توفير الذاكرة المكثّف مفعّل",
                            "Extra memory savings enabled",
                        )
                    } else {
                        if theme::light() {
                            "BREEZE     /     DAWN"
                        } else {
                            "BREEZE     /     DUSK"
                        }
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
                if id < 0 || id == BOOKMARKS || id == MORE {
                    if hover {
                        c.panel(r, HOVER, 6);
                    }
                    if id >= 0 {
                        c.label(
                            r,
                            if id == MORE { "»" } else { "\u{e8b7}" },
                            17,
                            if id == MORE { LIGHT } else { MINT },
                            false,
                            true,
                        );
                        return;
                    }
                    let list = self.stars.borrow();
                    let u = &list[(-1 - id) as usize];
                    let name = self.marks.name(u);
                    if let Some(icon) = self.marks.icon(self, u) {
                        let _ = DrawIconEx(dc, x + 7, y + 6, icon, 16, 16, 0, None, DI_NORMAL);
                    } else {
                        let badge = rect(x + 6, y + 5, 18, 18);
                        c.panel(badge, 0x354654, 5);
                        c.label(
                            badge,
                            &name
                                .chars()
                                .next()
                                .unwrap_or('★')
                                .to_uppercase()
                                .to_string(),
                            13,
                            MINT,
                            true,
                            true,
                        );
                    }
                    c.label(
                        rect(x + 29, y, r.right - x - 34, 28),
                        &name,
                        14,
                        LIGHT,
                        false,
                        false,
                    );
                    return;
                }
                if id >= TAB {
                    let j = ((id - TAB) / 2) as usize;
                    let page = self.tabs.borrow()[j].page.clone();
                    let active = j == self.index.get();
                    let accent = if page.private { VIOLET } else { 0x80ded7 };
                    if id % 2 == 0 {
                        if active || hover || self.hover.get() == id + 1 {
                            c.panel(
                                rect(x, y, r.right - x + 29, 31),
                                if active { 0x303442 } else { 0x222632 },
                                10,
                            );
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
                            rect(x + 6, y, 26, 31),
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
                            rect(x + 36, y, r.right - x - 38, 31),
                            if title.is_empty() {
                                if page.private {
                                    crate::lang::pick("تبويب خاص", "Private tab")
                                } else {
                                    crate::lang::pick("تبويب جديد", "New tab")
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
                            c.panel(rect(x + 2, y + 4, 24, 24), HOVER, 6);
                        }
                        c.label(
                            rect(x, y, 29, 31),
                            "\u{e711}",
                            10,
                            if hover { LIGHT } else { MUTED },
                            false,
                            true,
                        );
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
                if id == FOCUS && y > self.top() {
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
                            1 => crate::lang::pick(
                                "ابحث في Brave أو اكتب عنوانًا",
                                "Search Brave or enter an address",
                            ),
                            2 => crate::lang::pick(
                                "ابحث في Google أو اكتب عنوانًا",
                                "Search Google or enter an address",
                            ),
                            _ => crate::lang::pick(
                                "ابحث في DuckDuckGo أو اكتب عنوانًا",
                                "Search DuckDuckGo or enter an address",
                            ),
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
                            crate::lang::pick("جارٍ التحقّق…", "Checking…")
                        } else {
                            crate::lang::pick("تثبيت في Breeze", "Add to Breeze")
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
                        r,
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
                AppendMenuW(
                    m,
                    MF_DISABLED,
                    0,
                    crate::lang::pick(w!("لا توجد صفحات"), w!("No pages")),
                )?;
            }
            for (i, url) in list.iter().enumerate() {
                let name = url.chars().take(82).collect::<String>();
                add(1000 + i as i32, &name)?;
            }
            if id == HISTORY && !list.is_empty() {
                sep()?;
                add(
                    CLEAR,
                    crate::lang::pick("مسح سجل Breeze", "Clear Breeze history"),
                )?;
            }
        } else if id == SHIELD {
            AppendMenuW(
                m,
                MF_DISABLED,
                0,
                &HSTRING::from(local_format!(
                    "طلبات محجوبة في التبويب   {}",
                    "Blocked on this tab   {}",
                    p.blocked.get()
                )),
            )?;
            AppendMenuW(m, MF_DISABLED, 0, w!("EasyList + EasyPrivacy"))?;
            let exempt = p.exempt(&p.url.borrow());
            if !exempt {
                AppendMenuW(
                    m,
                    MF_DISABLED,
                    0,
                    crate::lang::pick(
                        w!("حماية البصمة • Canvas و WebGL و Web Audio"),
                        w!("Fingerprint protection • Canvas, WebGL and Web Audio"),
                    ),
                )?;
            }
            if guard::permitted(&p.url.borrow()) {
                add(
                    TOGGLE,
                    if exempt {
                        crate::lang::pick(
                            "استئناف الحجب وحماية البصمة للموقع",
                            "Resume blocking and fingerprint protection for this site",
                        )
                    } else {
                        crate::lang::pick(
                            "إيقاف الحجب وحماية البصمة للموقع في هذا التبويب",
                            "Pause blocking and fingerprint protection for this site in this tab",
                        )
                    },
                )?;
            }
            sep()?;
            let status = self
                .runtime
                .borrow()
                .as_ref()
                .map(|(_, m)| m.status.borrow().clone())
                .unwrap_or_else(|| crate::lang::pick("القوائم المدمجة", "Built-in filters").into());
            AppendMenuW(m, MF_DISABLED, 0, &HSTRING::from(status))?;
            add(
                REFRESH,
                crate::lang::pick("التحقق من تحديث القوائم الآن", "Check for filter updates"),
            )?;
        } else {
            if !p.private {
                if !self.closed.borrow().is_empty() {
                    add(
                        REOPEN,
                        crate::lang::pick(
                            "إعادة فتح آخر تبويب مغلق\tCtrl+Shift+T",
                            "Reopen closed tab\tCtrl+Shift+T",
                        ),
                    )?;
                }
                add(READ, crate::lang::pick("قائمة القراءة", "Reading list"))?;
                if guard::permitted(&p.url.borrow()) {
                    add(
                        SAVE,
                        if load(self.folder.join("reading.txt")).contains(&*p.url.borrow()) {
                            crate::lang::pick(
                                "إزالة من قائمة القراءة\tCtrl+Shift+D",
                                "Remove from reading list\tCtrl+Shift+D",
                            )
                        } else {
                            crate::lang::pick(
                                "إضافة إلى قائمة القراءة\tCtrl+Shift+D",
                                "Add to reading list\tCtrl+Shift+D",
                            )
                        },
                    )?;
                }
            }
            if guard::permitted(&p.url.borrow()) {
                add(
                    DUP,
                    crate::lang::pick("فتح نسخة من الصفحة", "Duplicate tab"),
                )?;
            }
            if library::clean(&p.url.borrow()).is_some() {
                add(
                    CLEAN,
                    crate::lang::pick(
                        "فتح الرابط بدون معاملات التتبع",
                        "Open without tracking parameters",
                    ),
                )?;
            }
            if !p.private || self.controller().is_some() {
                sep()?;
            }
            let sleeping = self
                .tabs
                .borrow()
                .iter()
                .filter(|t| t.page.sleeping.get())
                .count();
            add(
                SLEEP,
                &local_format!(
                    "تعليق الخاملة الآن (تلقائي بعد ١٠–١٥ ثانية)   •   {sleeping} معلّق",
                    "Suspend idle tabs now (auto after 10–15s)   •   {sleeping} sleeping"
                ),
            )?;
            add(
                ECO,
                if self.eco.get() {
                    crate::lang::pick("إيقاف توفير الذاكرة المكثّف", "Disable extra memory savings")
                } else {
                    crate::lang::pick(
                        "تشغيل توفير الذاكرة المكثّف…",
                        "Enable extra memory savings…",
                    )
                },
            )?;
            add(
                RELEASE,
                crate::lang::pick(
                    "تحرير ذاكرة المعلّقة وإعادة تحميلها لاحقًا…",
                    "Unload sleeping tabs and reload later…",
                ),
            )?;
            add(
                KEEP,
                if p.keep.get() {
                    crate::lang::pick("السماح بتعليق هذا التبويب", "Allow tab suspension")
                } else {
                    crate::lang::pick("إبقاء هذا التبويب نشطًا", "Keep this tab awake")
                },
            )?;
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

struct Entry {
    i: i32,
    r: RECT,
    icon: &'static str,
    label: &'static str,
    key: String,
}
struct Flyout {
    owner: HWND,
    items: Vec<Entry>,
    selected: Option<usize>,
    width: i32,
    height: i32,
}
thread_local! {static FLY:RefCell<Option<Flyout>>=const{RefCell::new(None)};}
const FW: i32 = 378;
const DIV: i32 = -10000;
fn rows(b: &Browser) -> Vec<(i32, &'static str, &'static str, &'static str)> {
    let private = b.page().private;
    let mut a = vec![
        (
            NORMAL,
            "\u{e710}",
            crate::lang::pick("تبويب جديد", "New tab"),
            "Ctrl+T",
        ),
        (
            WINDOW,
            "\u{e78b}",
            crate::lang::pick("نافذة جديدة", "New window"),
            "Ctrl+N",
        ),
        (
            PRIVATE,
            "\u{e72e}",
            crate::lang::pick("تبويب خاص", "Private tab"),
            "Ctrl+Shift+N",
        ),
        (DIV, "", "", ""),
    ];
    if !private {
        a.push((
            HISTORY,
            "\u{e81c}",
            crate::lang::pick("السجل", "History"),
            "Ctrl+H",
        ));
        a.push((
            BOOKMARKS,
            "\u{e728}",
            crate::lang::pick("المفضلة", "Bookmarks"),
            "",
        ));
        a.push((
            BAR,
            "\u{e8bc}",
            if b.marks.hidden.get() {
                crate::lang::pick("إظهار شريط المفضلة", "Show bookmarks bar")
            } else {
                crate::lang::pick("إخفاء شريط المفضلة", "Hide bookmarks bar")
            },
            "Ctrl+Shift+B",
        ));
        if guard::permitted(&b.page().url.borrow()) {
            a.push((
                STAR,
                "\u{e734}",
                if b.stars.borrow().contains(&*b.page().url.borrow()) {
                    crate::lang::pick("إزالة من المفضلة", "Remove bookmark")
                } else {
                    crate::lang::pick("إضافة إلى المفضلة", "Bookmark this page")
                },
                "Ctrl+D",
            ));
        }
        a.push((DIV, "", "", ""));
        a.push((
            EXTENSIONS,
            "\u{e74c}",
            crate::lang::pick("الإضافات", "Extensions"),
            "",
        ));
        a.push((
            STORE_PAGE,
            "\u{e719}",
            crate::lang::pick("متجر كروم", "Chrome Web Store"),
            "",
        ));
    }
    if b.controller().is_some() {
        a.push((
            DOWNLOADS,
            "\u{e896}",
            crate::lang::pick("التنزيلات", "Downloads"),
            "Ctrl+J",
        ));
        a.push((
            PRINT,
            "\u{e749}",
            crate::lang::pick("طباعة", "Print"),
            "Ctrl+P",
        ));
    }
    a.extend([
        (
            SHIELD,
            "\u{ea18}",
            crate::lang::pick("الحماية والخصوصية", "Privacy and protection"),
            "‹",
        ),
        (DIV, "", "", ""),
        (
            RESET_ZOOM,
            "\u{e71e}",
            crate::lang::pick("التكبير", "Zoom"),
            "",
        ),
        (DIV, "", "", ""),
        (
            FIND_TAB,
            "\u{e721}",
            crate::lang::pick("البحث في التبويبات", "Search tabs"),
            "Ctrl+Shift+A",
        ),
        (
            EXTRA,
            "\u{e90f}",
            crate::lang::pick("المزيد من الأدوات", "More tools"),
            "‹",
        ),
    ]);
    if !private {
        a.push((
            ENGINE,
            "\u{e713}",
            crate::lang::pick("محرك البحث", "Search engine"),
            "‹",
        ))
    }
    a.extend([
        (DIV, "", "", ""),
        (
            theme::SYSTEM,
            "\u{e790}",
            crate::lang::pick("المظهر", "Theme"),
            "",
        ),
        (lang::AR, "\u{e775}", lang::pick("اللغة", "Language"), ""),
        (DIV, "", "", ""),
        (
            DEFAULT_BROWSER,
            "\u{e774}",
            crate::lang::pick("تعيين كمتصفح افتراضي", "Set as default browser"),
            "",
        ),
        (
            ABOUT,
            "\u{e946}",
            crate::lang::pick("حول Breeze", "About Breeze"),
            "",
        ),
        (DIV, "", "", ""),
        (
            CLOSE,
            "\u{e711}",
            crate::lang::pick("إغلاق التبويب", "Close tab"),
            "Ctrl+W",
        ),
        (EXIT, "\u{e7e8}", crate::lang::pick("خروج", "Exit"), ""),
    ]);
    a
}
pub unsafe fn flyout(b: &Browser) -> Fallible<()> {
    let rows = rows(b);
    let mut pos = RECT::default();
    GetWindowRect(b.hwnd, &mut pos)?;
    let mut mon = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let _ = GetMonitorInfoW(
        MonitorFromWindow(b.hwnd, MONITOR_DEFAULTTONEAREST),
        &mut mon,
    );
    let area = mon.rcWork;
    let divs = rows.iter().filter(|r| r.0 == DIV).count() as i32;
    let row =
        ((area.bottom - area.top - 28 - 11 * divs) / (rows.len() as i32 - divs)).clamp(20, 33);
    let mut items = vec![];
    let mut y = 8;
    for (i, icon, label, key) in rows {
        if i == theme::SYSTEM || i == lang::AR {
            let choices: &[(i32, i32, i32, &str)] = if i == lang::AR {
                &[
                    (lang::EN, 12, 107, "English"),
                    (lang::AR, 123, 107, "العربية"),
                ]
            } else {
                &[
                    (theme::DAY, 12, 57, crate::lang::pick("فاتح", "Light")),
                    (theme::DARK, 73, 57, crate::lang::pick("داكن", "Dark")),
                    (
                        theme::SYSTEM,
                        134,
                        96,
                        crate::lang::pick("حسب النظام", "System"),
                    ),
                ]
            };
            for &(id, x, w, t) in choices {
                items.push(Entry {
                    i: id,
                    r: rect(x, y + 3, w, row - 6),
                    icon: "",
                    label: "",
                    key: t.into(),
                });
            }
            items.push(Entry {
                i: DIV,
                r: rect(234, y, FW - 240, row),
                icon,
                label,
                key: String::new(),
            });
            y += row;
        } else if i == RESET_ZOOM {
            let mut z = 1.;
            if let Some(c) = b.controller() {
                let _ = c.ZoomFactor(&mut z);
            }
            for (id, x, w, t) in [
                (TOGGLE_FULL, 7, 39, "\u{e740}".to_owned()),
                (ZOOM_IN, 51, 36, "+".to_owned()),
                (
                    RESET_ZOOM,
                    89,
                    65,
                    format!("{}%", (z * 100.).round() as i32),
                ),
                (ZOOM_OUT, 156, 36, "−".to_owned()),
            ] {
                items.push(Entry {
                    i: id,
                    r: rect(x, y, w, row),
                    icon: "",
                    label: "",
                    key: t,
                });
            }
            items.push(Entry {
                i: DIV,
                r: rect(234, y, FW - 240, row),
                icon,
                label,
                key: String::new(),
            });
            y += row;
        } else {
            let h = if i == DIV { 11 } else { row };
            items.push(Entry {
                i,
                r: rect(6, y, FW - 12, h),
                icon,
                label,
                key: key.into(),
            });
            y += h;
        }
    }
    if lang::english() {
        for item in &mut items {
            let r = item.r;
            item.r = rect(FW - r.right, r.top, r.right - r.left, r.bottom - r.top);
        }
    }
    let height = y + 8;
    let class = w!("BreezeActions");
    RegisterClassW(&WNDCLASSW {
        lpszClassName: class,
        lpfnWndProc: Some(fly_proc),
        style: CS_DROPSHADOW,
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        ..Default::default()
    });
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        class,
        crate::lang::pick(w!("قائمة Breeze"), w!("Breeze menu")),
        WS_POPUP,
        (pos.right - FW - 12).min(area.right - FW).max(area.left),
        (pos.top + 113).min(area.bottom - height).max(area.top),
        FW,
        height,
        Some(b.hwnd),
        None,
        None,
        None,
    )?;
    FLY.with(|s| {
        s.replace(Some(Flyout {
            owner: b.hwnd,
            items,
            selected: None,
            width: FW,
            height,
        }))
    });
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetFocus(Some(hwnd));
    Ok(())
}
unsafe extern "system" fn fly_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_ACTIVATE && w.0 & 65535 == 0 {
        let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        return LRESULT(0);
    }
    if msg == WM_DESTROY {
        FLY.with(|s| s.take());
        return LRESULT(0);
    }
    if msg == WM_ERASEBKGND {
        return LRESULT(1);
    }
    if msg == WM_PAINT {
        let mut ps = PAINTSTRUCT::default();
        let screen = BeginPaint(h, &mut ps);
        FLY.with(|s| {
            let slot = s.borrow();
            if let Some(f) = slot.as_ref() {
                let dc = CreateCompatibleDC(Some(screen));
                let bmp = CreateCompatibleBitmap(screen, f.width, f.height);
                let old = SelectObject(dc, bmp.into());
                let c = Canvas(dc);
                c.panel(rect(0, 0, f.width, f.height), 0x1d1e24, 0);
                for (idx, e) in f.items.iter().enumerate() {
                    let r = e.r;
                    let y = r.top;
                    let ht = r.bottom - y;
                    if e.i == DIV && e.label.is_empty() {
                        c.panel(rect(10, y + 4, FW - 20, 1), 0x393b44, 0);
                        continue;
                    }
                    let hot = f.selected == Some(idx);
                    if matches!(
                        e.i,
                        theme::SYSTEM | theme::DARK | theme::DAY | lang::AR | lang::EN
                    ) {
                        let chosen = if matches!(e.i, lang::EN | lang::AR) {
                            (e.i == lang::EN) == lang::english()
                        } else {
                            theme::selected() == e.i
                        };
                        c.panel(
                            r,
                            if chosen {
                                0x80ded7
                            } else if hot {
                                HOVER
                            } else {
                                SURFACE
                            },
                            7,
                        );
                        c.label(
                            r,
                            &e.key,
                            14,
                            if chosen { INPUT } else { LIGHT },
                            chosen,
                            true,
                        );
                        continue;
                    }
                    if hot {
                        c.panel(r, HOVER, 6)
                    }
                    if e.label.is_empty() {
                        c.label(r, &e.key, 17, LIGHT, false, true);
                        continue;
                    }
                    c.label(
                        rect(lang::pick(FW - 44, 14), y, 30, ht),
                        e.icon,
                        16,
                        if hot { MINT } else { MUTED },
                        false,
                        true,
                    );
                    let margin = if e.i == DIV {
                        232
                    } else if e.key.len() > 3 {
                        118
                    } else {
                        48
                    };
                    let label = rect(lang::pick(margin, 52), y, FW - margin - 52, ht);
                    if lang::english() {
                        c.label(label, e.label, 16, LIGHT, false, false)
                    } else {
                        c.right(label, e.label);
                    }
                    if !e.key.is_empty() {
                        let key = if e.key == "‹" && lang::english() {
                            "›"
                        } else {
                            &e.key
                        };
                        c.label(
                            rect(lang::pick(15, FW - 110), y, 95, ht),
                            key,
                            if e.key == "‹" { 20 } else { 13 },
                            MUTED,
                            false,
                            true,
                        );
                    }
                }
                let _ = BitBlt(screen, 0, 0, f.width, f.height, Some(dc), 0, 0, SRCCOPY);
                SelectObject(dc, old);
                let _ = DeleteObject(bmp.into());
                let _ = DeleteDC(dc);
            }
        });
        let _ = EndPaint(h, &ps);
        return LRESULT(0);
    }
    if matches!(msg, WM_KEYDOWN | WM_MOUSEMOVE | WM_LBUTTONUP) {
        let key = w.0;
        if msg == WM_KEYDOWN && key == 27 {
            let _ = DestroyWindow(h);
            return LRESULT(0);
        }
        let choice = FLY.with(|s| {
            let mut slot = s.borrow_mut();
            let f = slot.as_mut()?;
            let before = f.selected;
            if msg != WM_KEYDOWN {
                let x = l.0 as i16 as i32;
                let y = (l.0 >> 16) as i16 as i32;
                f.selected = f.items.iter().position(|e| {
                    e.i != DIV && x >= e.r.left && x < e.r.right && y >= e.r.top && y < e.r.bottom
                });
            } else if matches!(key, 38 | 40 | 9) {
                let n = f.items.len();
                let step = if key == 38 { n - 1 } else { 1 };
                let mut j = f.selected.unwrap_or(if key == 38 { 0 } else { n - 1 });
                for _ in 0..n {
                    j = (j + step) % n;
                    if f.items[j].i != DIV {
                        f.selected = Some(j);
                        break;
                    }
                }
            }
            if before != f.selected {
                redraw(h)
            }
            if msg == WM_LBUTTONUP || (msg == WM_KEYDOWN && key == 13) {
                Some((f.owner, f.items[f.selected?].i))
            } else {
                None
            }
        });
        if let Some((owner, id)) = choice {
            let _ = DestroyWindow(h);
            queue(owner, Action::Click(id));
        }
        return LRESULT(0);
    }
    DefWindowProcW(h, msg, w, l)
}
impl Canvas {
    unsafe fn right(&self, mut r: RECT, text: &str) {
        let f = font(17, false, false);
        let old = SelectObject(self.0, f.into());
        SetTextColor(self.0, color(LIGHT));
        SetBkMode(self.0, TRANSPARENT);
        DrawTextW(
            self.0,
            &mut text.encode_utf16().collect::<Vec<_>>(),
            &mut r,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_RTLREADING | DT_END_ELLIPSIS,
        );
        SelectObject(self.0, old);
    }
}

#[test]
fn bar_and_menu() -> Fallible<()> {
    let dir = tempfile::tempdir()?;
    let url = "https://example.org/";
    fs::write(dir.path().join("stars.txt"), url)?;
    unsafe {
        let hwnd = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("Breeze Test"),
            WS_POPUP,
            0,
            0,
            1024,
            720,
            None,
            None,
            None,
            None,
        )?;
        let b = browser_state(dir.path().into(), hwnd, create_edit(hwnd)?);
        b.open(false, "")?;
        assert_eq!(b.top(), 126);
        assert_eq!(b.hit(64, 108), -1);
        let page = b.page();
        page.url.replace("https://example.com/".into());
        page.title.replace("عنوان تجريبي".into());
        b.handle(Action::Click(STAR))?;
        assert_eq!(load(dir.path().join("stars.txt")).len(), 2);
        assert_eq!(
            Marks::load(dir.path()).name("https://example.com/"),
            "عنوان تجريبي"
        );
        assert!(rows(&b).iter().any(|r| r.0 == BAR));
        assert!(rows(&b).iter().any(|r| r.0 == ABOUT));
        assert!(rows(&b).iter().any(|r| r.0 == theme::SYSTEM));
        for choice in [theme::DAY, theme::DARK, theme::SYSTEM] {
            b.handle(Action::Click(choice))?;
            assert_eq!(theme::selected(), choice);
            assert_eq!(mapped(BG) == BG, !theme::light());
            assert_eq!(mapped(LIGHT) == LIGHT, !theme::light());
        }
        b.handle(Action::Click(BAR))?;
        assert_eq!(b.top(), 92);
        assert!(Marks::load(dir.path()).hidden.get());
        b.handle(Action::Click(BAR))?;
        b.handle(Action::Click(STAR))?;
        assert_eq!(*b.stars.borrow(), vec![url]);
        b.open(true, "")?;
        assert_eq!(b.top(), 92);
        assert!(!rows(&b).iter().any(|r| r.0 == BOOKMARKS));
        DestroyWindow(hwnd)?;
    }
    Ok(())
}

#[test]
#[ignore = "GDI label throughput"]
fn label_bench() {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let bmp = CreateBitmap(500, 60, 1, 32, None);
        let prev = SelectObject(dc, bmp.into());
        let c = Canvas(dc);
        for _ in 0..5 {
            let started = Instant::now();
            for n in 0..6000 {
                c.label(
                    rect(0, 0, 420, 32),
                    if n % 2 == 0 {
                        "المفضلة والتبويبات"
                    } else {
                        "Breeze Browser"
                    },
                    16,
                    n as u32,
                    n % 3 == 0,
                    false,
                )
            }
            println!("6000 labels ms {}", started.elapsed().as_millis());
        }
        SelectObject(dc, prev);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
    }
}
