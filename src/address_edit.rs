use super::*;

const EM_SETSEL: u32 = 0xb1;
const SELECT_ALL: u32 = 65;
fn command(key: u32, ctrl: bool, shift: bool, alt: bool) -> Option<u32> {
    if alt {
        return None;
    }
    match (key, ctrl, shift) {
        (SELECT_ALL, true, false) => Some(EM_SETSEL),
        (67 | 45, true, false) => Some(WM_COPY),
        (88, true, false) | (46, false, true) => Some(WM_CUT),
        (86, true, _) | (45, false, true) => Some(WM_PASTE),
        (90, true, false) => Some(WM_UNDO),
        _ => None,
    }
}
unsafe fn apply(edit: HWND, id: u32) {
    let _ = SendMessageW(
        edit,
        id,
        Some(WPARAM(0)),
        Some(LPARAM(if id == EM_SETSEL { -1 } else { 0 })),
    );
    let _ = InvalidateRect(Some(edit), None, false);
}
unsafe fn menu(edit: HWND, owner: HWND) -> Fallible<()> {
    let m = CreatePopupMenu()?;
    for (key, label) in [
        (WM_UNDO, crate::lang::pick("تراجع\tCtrl+Z", "Undo\tCtrl+Z")),
        (WM_CUT, crate::lang::pick("قص\tCtrl+X", "Cut\tCtrl+X")),
        (WM_COPY, crate::lang::pick("نسخ\tCtrl+C", "Copy\tCtrl+C")),
        (WM_PASTE, crate::lang::pick("لصق\tCtrl+V", "Paste\tCtrl+V")),
        (WM_CLEAR, crate::lang::pick("حذف\tDel", "Delete\tDel")),
        (
            EM_SETSEL,
            crate::lang::pick("تحديد الكل\tCtrl+A", "Select all\tCtrl+A"),
        ),
    ] {
        AppendMenuW(m, MF_STRING, key as usize, &HSTRING::from(label))?;
    }
    let mut pt = POINT::default();
    GetCursorPos(&mut pt)?;
    let cmd = TrackPopupMenu(
        m,
        TPM_RETURNCMD | TPM_RIGHTALIGN,
        pt.x,
        pt.y,
        None,
        owner,
        None,
    )
    .0;
    DestroyMenu(m)?;
    if cmd > 0 {
        apply(edit, cmd as u32)
    }
    Ok(())
}
pub unsafe fn intercept(b: &Browser, msg: &MSG) -> bool {
    if msg.hwnd != b.edit {
        return false;
    }
    if msg.message == WM_RBUTTONUP {
        let _ = SetFocus(Some(b.edit));
        return menu(b.edit, b.hwnd).is_ok();
    }
    if msg.message != WM_KEYDOWN {
        return false;
    }
    let key = msg.wParam.0 as u32;
    if let Some(id) = command(
        key,
        GetKeyState(VK_CONTROL.0 as i32) < 0,
        GetKeyState(VK_SHIFT.0 as i32) < 0,
        GetKeyState(VK_MENU.0 as i32) < 0,
    ) {
        b.editing.set(true);
        if msg.lParam.0 & (1 << 30) == 0 {
            apply(b.edit, id)
        }
        return true;
    }
    false
}
#[test]
fn shortcuts() {
    for (key, expected) in [
        (65, EM_SETSEL),
        (67, WM_COPY),
        (86, WM_PASTE),
        (88, WM_CUT),
        (90, WM_UNDO),
    ] {
        assert_eq!(command(key, true, false, false), Some(expected));
        assert_eq!(command(key, false, false, false), None);
        assert_eq!(command(key, true, false, true), None);
    }
    assert_eq!(command(65, true, true, false), None);
}
#[test]
fn select_arabic_english() -> Fallible<()> {
    unsafe {
        let hwnd = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("Edit test"),
            WS_POPUP,
            0,
            0,
            640,
            480,
            None,
            None,
            None,
            None,
        )?;
        let edit = create_edit(hwnd)?;
        for text in ["مرحبا بالعالم", "Breeze 123", "رابط https://example.org/"] {
            SetWindowTextW(edit, &HSTRING::from(text))?;
            apply(edit, command(65, true, false, false).unwrap());
            let selection = SendMessageW(edit, 0xb0, None, None).0 as u32;
            assert_eq!(selection & 65535, 0);
            assert_eq!(selection >> 16, text.encode_utf16().count() as u32);
            apply(edit, WM_CLEAR);
            assert_eq!(GetWindowTextLengthW(edit), 0);
        }
        DestroyWindow(hwnd)?;
    }
    Ok(())
}
