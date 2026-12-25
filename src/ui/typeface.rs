use super::*;
pub const MENU_ID: i32 = 20150;
pub const FIRST: i32 = 20151;
pub const LAST: i32 = FIRST + NAMES.len() as i32 - 1;
pub const NAMES: [&str; 6] = [
    "Tajawal",
    "IBM Plex Sans Arabic",
    "Segoe UI",
    "Tahoma",
    "Arial",
    "Times New Roman",
];
const KEYS: [&str; 6] = ["tajawal", "plex", "segoe", "tahoma", "arial", "times"];
const SHORT: [&str; 6] = [
    "Tajawal", "IBM Plex", "Segoe UI", "Tahoma", "Arial", "Times",
];
const FONTS: [[&[u8]; 2]; 2] = [
    [
        include_bytes!("../../fonts/tajawal/Tajawal-Regular.ttf"),
        include_bytes!("../../fonts/tajawal/Tajawal-Bold.ttf"),
    ],
    [
        include_bytes!("../../fonts/IBMPlexSansArabic-Regular.ttf"),
        include_bytes!("../../fonts/IBMPlexSansArabic-Bold.ttf"),
    ],
];
thread_local! {static CURRENT:Cell<usize>=const{Cell::new(0)};}
pub fn current() -> usize {
    CURRENT.get()
}
pub fn short() -> &'static str {
    SHORT[current()]
}
pub fn load(folder: &std::path::Path) {
    let key = fs::read_to_string(folder.join("ui-font")).unwrap_or_default();
    CURRENT.set(KEYS.iter().position(|&k| k == key.trim()).unwrap_or(0));
}
pub unsafe fn apply(b: &Browser, id: i32) -> Fallible<()> {
    let index = (id - FIRST) as usize;
    let key = KEYS.get(index).ok_or("Unknown font")?;
    fs::write(b.folder.join("ui-font"), key)?;
    CURRENT.set(index);
    panel::close();
    SendMessageW(
        b.edit,
        WM_SETFONT,
        Some(WPARAM(font(17, false, false).0 as usize)),
        Some(LPARAM(1)),
    );
    redraw(b.hwnd);
    Ok(())
}
pub fn face(index: usize) -> PCWSTR {
    static LOADED: [std::sync::OnceLock<bool>; 2] = [const { std::sync::OnceLock::new() }; 2];
    if index < FONTS.len()
        && !*LOADED[index].get_or_init(|| {
            FONTS[index].iter().all(|data| {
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
    {
        return w!("Segoe UI");
    }
    [
        w!("Tajawal"),
        w!("IBM Plex Sans Arabic"),
        w!("Segoe UI"),
        w!("Tahoma"),
        w!("Arial"),
        w!("Times New Roman"),
    ][index]
}
pub fn css() -> String {
    use base64::Engine;
    let i = current();
    let src = if let Some(pair) = FONTS.get(i) {
        format!(
            "url(data:font/ttf;base64,{}) format(\"truetype\")",
            base64::engine::general_purpose::STANDARD.encode(pair[0])
        )
    } else {
        format!("local(\"{}\")", NAMES[i])
    };
    format!("@font-face{{font-family:BreezeUI;src:{src};font-display:swap}}")
}
pub(super) unsafe fn preview(c: &Canvas, r: RECT, index: usize, hot: bool) {
    let selected = index == current();
    if hot || selected {
        c.panel(r, if hot { HOVER } else { SURFACE }, 9);
    }
    let top = r.top;
    let ht = r.bottom - top;
    let left = lang::pick(21, 54);
    let width = FW - 76;
    let side = lang::pick(FW - 42, 15);
    if selected {
        c.label(
            rect(side, top, 28, ht),
            "\u{e73e}",
            17,
            0x80ded7,
            false,
            true,
        );
    }
    let flags = if lang::english() { DT_LEFT } else { DT_RIGHT };
    for (text, y, sz, color_value, idx) in [
        (
            NAMES[index],
            top + 3,
            15,
            if selected { 0x80ded7 } else { MUTED },
            current(),
        ),
        (
            lang::pick("تصفّح بوضوح   ·   Breeze 123", "Breeze 123   ·   تصفّح بوضوح"),
            top + ht / 2 - 2,
            19,
            LIGHT,
            index,
        ),
    ] {
        let old = SelectObject(c.0, font_at(sz, false, false, idx).into());
        SetTextColor(c.0, color(color_value));
        SetBkMode(c.0, TRANSPARENT);
        DrawTextW(
            c.0,
            &mut text.encode_utf16().collect::<Vec<_>>(),
            &mut rect(left, y, width, ht / 2 - 1),
            flags
                | DT_VCENTER
                | DT_SINGLELINE
                | DT_NOPREFIX
                | DT_END_ELLIPSIS
                | lang::pick(DT_RTLREADING, DT_LEFT),
        );
        SelectObject(c.0, old);
    }
}
#[test]
fn fonts_and_preferences() {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let tmp = tempfile::tempdir().unwrap();
        for (i, name) in NAMES.iter().enumerate() {
            fs::write(tmp.path().join("ui-font"), KEYS[i]).unwrap();
            load(tmp.path());
            assert_eq!(current(), i);
            for bold in [false, true] {
                let old = SelectObject(dc, font(16, bold, false).into());
                let mut family = [0u16; 64];
                GetTextFaceW(dc, Some(&mut family));
                assert_eq!(
                    String::from_utf16_lossy(&family).trim_end_matches(char::from(0)),
                    *name
                );
                SelectObject(dc, old);
            }
            assert!(css().contains(if i < 2 { "data:font/ttf" } else { name }));
        }
        fs::write(tmp.path().join("ui-font"), "unknown").unwrap();
        load(tmp.path());
        assert_eq!(current(), 0);
        let _ = DeleteDC(dc);
    }
}
