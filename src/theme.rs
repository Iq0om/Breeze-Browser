use super::*;
pub const SYSTEM: i32 = 20130;
pub const DARK: i32 = 20131;
pub const DAY: i32 = 20132;

thread_local! {
 static MODE:Cell<i32>=const{Cell::new(SYSTEM)};
 static BRIGHT:Cell<bool>=const{Cell::new(false)};
}
pub fn light() -> bool {
    BRIGHT.get()
}
pub fn selected() -> i32 {
    MODE.get()
}
fn system_light() -> bool {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            key: isize,
            sub: *const u16,
            name: *const u16,
            flags: u32,
            ty: *mut u32,
            out: *mut u32,
            len: *mut u32,
        ) -> i32;
    }
    let mut value = 0;
    let mut len = 4;
    unsafe {
        RegGetValueW(
            -2147483647,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize").0,
            w!("AppsUseLightTheme").0,
            16,
            std::ptr::null_mut(),
            &mut value,
            &mut len,
        ) == 0
            && value != 0
    }
}
fn code(id: i32) -> &'static str {
    match id {
        DAY => "light",
        DARK => "dark",
        _ => "system",
    }
}
fn mode(data: &str) -> i32 {
    match data.trim() {
        "light" => DAY,
        "dark" => DARK,
        _ => SYSTEM,
    }
}
fn resolve(id: i32, windows_light: impl FnOnce() -> bool) -> bool {
    match id {
        DAY => true,
        DARK => false,
        _ => windows_light(),
    }
}
pub fn load(dir: &std::path::Path) -> bool {
    let id = mode(&fs::read_to_string(dir.join("appearance")).unwrap_or_default());
    let old = MODE.replace(id);
    let before = BRIGHT.replace(resolve(id, system_light));
    old != id || before != light()
}
pub fn scheme() -> COREWEBVIEW2_PREFERRED_COLOR_SCHEME {
    if light() {
        COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT
    } else {
        COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK
    }
}
pub unsafe fn apply_view(c: &ICoreWebView2Controller) -> Fallible<()> {
    let (r, g, b) = if light() {
        (250, 251, 255)
    } else {
        (17, 20, 27)
    };
    c.cast::<ICoreWebView2Controller2>()?
        .SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
            A: 255,
            R: r,
            G: g,
            B: b,
        })?;
    c.CoreWebView2()?
        .cast::<ICoreWebView2_13>()?
        .Profile()?
        .SetPreferredColorScheme(scheme())?;
    Ok(())
}
pub unsafe fn refresh(browser: &Browser, choice: Option<i32>) -> Fallible<()> {
    if let Some(id) = choice {
        fs::write(browser.folder.join("appearance"), code(id))?
    }
    if !load(&browser.folder) {
        return Ok(());
    }
    ui::caption(browser.hwnd);
    redraw(browser.edit);
    redraw(browser.hwnd);
    let controllers: Vec<_> = browser
        .tabs
        .borrow()
        .iter()
        .filter_map(|t| t.controller.clone())
        .collect();
    for c in controllers {
        let _ = apply_view(&c);
    }
    panel::refresh_theme();
    Ok(())
}
#[test]
fn appearance_modes() {
    for id in [SYSTEM, DARK, DAY] {
        assert_eq!(mode(code(id)), id)
    }
    assert_eq!(mode("unknown"), SYSTEM);
    for win in [true, false] {
        assert_eq!(resolve(SYSTEM, || win), win);
        assert!(resolve(DAY, || win));
        assert!(!resolve(DARK, || win));
    }
    let dir = tempfile::tempdir().unwrap();
    for id in [DAY, DARK, SYSTEM] {
        fs::write(dir.path().join("appearance"), code(id)).unwrap();
        load(dir.path());
        assert_eq!(selected(), id);
        assert_eq!(light(), resolve(id, system_light));
    }
}

#[test]
#[ignore = "requires WebView2 Evergreen and WebView2Loader.dll"]
fn webview_appearance() -> Fallible<()> {
    let dir = tempfile::tempdir()?;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let hwnd = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("Breeze theme test"),
            WS_POPUP,
            0,
            0,
            800,
            600,
            None,
            None,
            None,
            None,
        )?;
        let b = browser_state(dir.path().into(), hwnd, create_edit(hwnd)?);
        b.open(false, "")?;
        let c = b.attach()?;
        for id in [DAY, DARK, SYSTEM] {
            b.handle(Action::Click(id))?;
            let mut received = COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO;
            c.CoreWebView2()?
                .cast::<ICoreWebView2_13>()?
                .Profile()?
                .PreferredColorScheme(&mut received)?;
            assert_eq!(received, scheme());
            let mut bg = COREWEBVIEW2_COLOR::default();
            c.cast::<ICoreWebView2Controller2>()?
                .DefaultBackgroundColor(&mut bg)?;
            assert_eq!(bg.R, if light() { 250 } else { 17 });
        }
        drop(c);
        drop(b);
        DestroyWindow(hwnd)?;
        CoUninitialize();
    }
    Ok(())
}
