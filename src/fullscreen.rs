use super::*;
pub const TOGGLE_FULL: i32 = 27;
pub const EXIT_FULL: i32 = 28;
#[derive(Clone, Copy)]
pub struct Restore {
    style: i32,
    placement: WINDOWPLACEMENT,
}
impl Browser {
    pub unsafe fn fullscreen(&self, enabled: bool) -> Result<()> {
        let hwnd = self.hwnd;
        if enabled == self.restore.get().is_some() {
            return Ok(());
        }
        if enabled {
            if self.controller().is_none() {
                return Ok(());
            }
            panel::close();
            let style = GetWindowLongW(hwnd, GWL_STYLE);
            let mut placement = WINDOWPLACEMENT {
                length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            GetWindowPlacement(hwnd, &mut placement)?;
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(monitor, &mut info).ok()?;
            let r = info.rcMonitor;
            self.restore.set(Some(Restore { style, placement }));
            let _ = ShowWindow(self.edit, SW_HIDE);
            SetWindowLongW(
                hwnd,
                GWL_STYLE,
                (style & !((WS_OVERLAPPEDWINDOW | WS_MAXIMIZE).0 as i32)) | WS_POPUP.0 as i32,
            );
            if let Err(e) = SetWindowPos(
                hwnd,
                Some(HWND_TOP),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_FRAMECHANGED | SWP_NOACTIVATE,
            ) {
                let _ = self.fullscreen(false);
                return Err(e);
            }
            if let Some(c) = self.controller() {
                let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
        } else if let Some(saved) = self.restore.take() {
            SetWindowLongW(hwnd, GWL_STYLE, saved.style);
            let _ = ShowWindow(self.edit, SW_SHOWNA);
            SetWindowPlacement(hwnd, &saved.placement)?;
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )?;
        }
        self.layout();
        Ok(())
    }
    pub unsafe fn exit_fullscreen(&self) -> Result<()> {
        if let Some(c) = self.controller() {
            let v = c.CoreWebView2()?;
            let mut full = BOOL::default();
            v.ContainsFullScreenElement(&mut full)?;
            if full.as_bool() {
                let _ = v.ExecuteScript(
                    w!("if(document.fullscreenElement)document.exitFullscreen()"),
                    None,
                );
            }
        }
        self.media_full.set(false);
        self.fullscreen(false)
    }
    pub unsafe fn media_changed(&self) -> Result<()> {
        let mut full = BOOL::default();
        if let Some(c) = self.controller() {
            c.CoreWebView2()?.ContainsFullScreenElement(&mut full)?;
        }
        if full.as_bool() && self.restore.get().is_none() {
            self.media_full.set(true);
            self.fullscreen(true)?;
        }
        if !full.as_bool() && self.media_full.replace(false) {
            self.fullscreen(false)?;
        }
        Ok(())
    }
}
