use super::*;
struct Panel {
    docked: bool,
    target: String,
    window: HWND,
    controller: ICoreWebView2Controller,
}
impl Drop for Panel {
    fn drop(&mut self) {
        unsafe {
            let _ = self.controller.Close();
            if IsWindow(Some(self.window)).as_bool() {
                let _ = DestroyWindow(self.window);
            }
        }
    }
}
thread_local! {static CURRENT:RefCell<Option<Panel>>=const{RefCell::new(None)};}
pub unsafe fn layout(width: i32, height: i32, top: i32) -> i32 {
    let handle = CURRENT.with(|s| s.borrow().as_ref().filter(|p| p.docked).map(|p| p.window));
    let Some(hwnd) = handle else { return 0 };
    let size = (width / 3).clamp(290, 440).min((width - 280).max(0));
    let _ = MoveWindow(hwnd, width - size, top, size, (height - top).max(1), true);
    size
}
pub fn close_if_changed(url: &str) {
    let stale = CURRENT.with(|s| s.borrow().as_ref().is_some_and(|p| p.target != url));
    if stale {
        close();
    }
}
pub fn visible() -> bool {
    CURRENT.with(|s| s.borrow().is_some())
}
pub fn close() {
    let previous = CURRENT.with(|slot| slot.borrow_mut().take());
    let resize = previous.as_ref().is_some_and(|p| p.docked);
    drop(previous);
    if resize {
        if let Some(b) = app() {
            unsafe {
                if IsWindow(Some(b.hwnd)).as_bool() && !b.tabs.borrow().is_empty() {
                    b.layout()
                }
            }
        }
    }
}
unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_CLOSE {
        close();
        return LRESULT(0);
    }
    if msg == WM_TIMER && w.0 == 71 {
        let c = CURRENT.with(|s| {
            s.borrow()
                .as_ref()
                .filter(|p| p.window == hwnd)
                .map(|p| p.controller.clone())
        });
        if let Some(view) = c.and_then(|c| c.CoreWebView2().ok()) {
            let js = format!("window.render?.(...{})", upgrade::state());
            let _ = view.ExecuteScript(&HSTRING::from(js), None);
        }
        return LRESULT(0);
    }
    if msg == WM_SIZE {
        let c = CURRENT.with(|s| {
            s.borrow()
                .as_ref()
                .filter(|p| p.window == hwnd)
                .map(|p| p.controller.clone())
        });
        if let Some(c) = c {
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            let _ = c.SetBounds(r);
        }
    }
    DefWindowProcW(hwnd, msg, w, l)
}
pub unsafe fn open(b: &Browser, name: &str, address: &str) -> Fallible<()> {
    show(b, name, address, None)
}
pub unsafe fn hub(b: &Browser, mode: i32) -> Fallible<()> {
    if b.page().private && mode != ABOUT {
        return Ok(());
    }
    show(
        b,
        if mode == ABOUT {
            crate::lang::pick("حول Breeze", "About Breeze")
        } else {
            "Breeze"
        },
        "https://hub.invalid/",
        Some(hub::make(b, mode)?),
    )
}
unsafe fn show(b: &Browser, name: &str, address: &str, hub: Option<hub::Data>) -> Fallible<()> {
    let about = hub.as_ref().is_some_and(|h| h.mode == ABOUT);
    if b.page().private && !about {
        return Ok(());
    }
    close();
    let parsed = url::Url::parse(address)?;
    let origin = parsed.host_str().ok_or("Missing extension ID")?.to_owned();
    let internal = hub.is_some();
    if !internal
        && (parsed.scheme() != "chrome-extension"
            || !store::valid_id(&origin)
            || !toolbar::enabled(&b.folder, &origin))
    {
        return Err(crate::lang::pick("الإضافة غير مفعّلة", "Extension disabled").into());
    }
    let docked = b.controller().is_some()
        && b.buttons
            .borrow()
            .iter()
            .any(|btn| btn.id == origin && btn.side.as_deref() == Some(address));
    let class = w!("BreezeAddonWindow");
    RegisterClassW(&WNDCLASSW {
        lpszClassName: class,
        lpfnWndProc: Some(window_proc),
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        ..Default::default()
    });
    let mut r = RECT::default();
    GetWindowRect(b.hwnd, &mut r)?;
    let width = if about {
        560
    } else if internal {
        (r.right - r.left - 56).clamp(575, 850)
    } else {
        440
    };
    let height = if about {
        425
    } else if internal {
        (r.bottom - r.top - 60).clamp(395, 730)
    } else {
        550
    };
    let (env, _) = b.runtime()?;
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        class,
        &HSTRING::from(name),
        if docked {
            WS_CHILD | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN | WS_CLIPSIBLINGS
        } else {
            WS_POPUP | WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_CLIPCHILDREN
        },
        if internal {
            (r.left + r.right - width) / 2
        } else {
            r.right - 465
        },
        if internal {
            (r.top + r.bottom - height) / 2
        } else {
            r.top + 115
        },
        width,
        height,
        Some(b.hwnd),
        None,
        None,
        None,
    )?;
    let c = match create_controller(&env, hwnd, internal) {
        Ok(c) => c,
        Err(e) => {
            let _ = DestroyWindow(hwnd);
            return Err(e);
        }
    };
    let holder = Panel {
        docked,
        target: b.page().url.borrow().clone(),
        window: hwnd,
        controller: c.clone(),
    };
    ui::caption(hwnd);
    theme::apply_view(&c)?;
    let v = c.CoreWebView2()?;
    let settings = v.Settings()?;
    settings.SetAreHostObjectsAllowed(false)?;
    settings.SetIsWebMessageEnabled(false)?;
    settings.SetAreDevToolsEnabled(false)?;
    settings
        .cast::<ICoreWebView2Settings8>()?
        .SetIsReputationCheckingRequired(true)?;
    let target = holder.target.clone();
    if guard::permitted(&target) && toolbar::has_tabs(&b.folder, &origin) {
        let hash = ring::digest::digest(&ring::digest::SHA256, target.as_bytes());
        let encoded = hash
            .as_ref()
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect::<String>();
        let script = include_str!("panel-tabs.js")
            .replace("__EXT_ID__", &origin)
            .replace("__TARGET_HASH__", &encoded);
        let panel = v.clone();
        AddScriptToExecuteOnDocumentCreatedCompletedHandler::wait_for_async_operation(
            Box::new(move |h| {
                panel
                    .AddScriptToExecuteOnDocumentCreated(&HSTRING::from(script), &h)
                    .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(|status, _| {
                status?;
                Ok(())
            }),
        )?;
    }
    let own_origin = origin.clone();
    let html = hub.as_ref().map(|h| h.html.clone());
    let initializing = Cell::new(internal);

    let owner = b.hwnd;
    let mut token = 0;
    v.cast::<ICoreWebView2_14>()?
        .add_ServerCertificateErrorDetected(
            &ServerCertificateErrorDetectedEventHandler::create(Box::new(|_, a| {
                if let Some(a) = a {
                    a.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
    v.cast::<ICoreWebView2_18>()?
        .add_LaunchingExternalUriScheme(
            &LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, a| {
                if let Some(a) = a {
                    a.SetCancel(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
    v.add_PermissionRequested(
        &PermissionRequestedEventHandler::create(Box::new(|_, args| {
            if let Some(a) = args {
                a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                a.cast::<ICoreWebView2PermissionRequestedEventArgs3>()?
                    .SetSavesInProfile(false)?;
            }
            Ok(())
        })),
        &mut token,
    )?;
    v.add_NavigationStarting(
        &NavigationStartingEventHandler::create(Box::new(move |_, a| {
            if let Some(a) = a {
                let mut ptr = PWSTR::null();
                a.Uri(&mut ptr)?;
                let target = take_pwstr(ptr);
                if let Some(data) = &hub {
                    if target == "about:blank"
                        || (target.starts_with("data:text/html;charset=utf-8;base64,")
                            && initializing.replace(false))
                    {
                        return Ok(());
                    }
                    a.SetCancel(true)?;
                    let mut user = BOOL::default();
                    a.IsUserInitiated(&mut user)?;
                    if user.as_bool() {
                        if let Some(action) = target.strip_prefix("https://hub.invalid/") {
                            let (cmd, index) = action.split_once('/').unwrap_or((action, ""));
                            let key = index
                                .parse::<usize>()
                                .ok()
                                .and_then(|i| data.keys.get(i))
                                .cloned()
                                .unwrap_or_default();
                            queue(owner, Action::Hub(data.mode, cmd.to_owned(), key));
                        }
                    }
                    return Ok(());
                }
                if !target.starts_with(&format!("chrome-extension://{origin}/")) {
                    a.SetCancel(true)?;
                    let mut user = BOOL::default();
                    a.IsUserInitiated(&mut user)?;
                    if user.as_bool() && guard::permitted(&target) {
                        queue(owner, Action::Open(target, false));
                    }
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    v.add_NewWindowRequested(
        &NewWindowRequestedEventHandler::create(Box::new(move |source, a| {
            if let Some(a) = a {
                a.SetHandled(true)?;
                if internal {
                    return Ok(());
                }
                let mut p = PWSTR::null();
                a.Uri(&mut p)?;
                let u = take_pwstr(p);
                let mut user = BOOL::default();
                a.IsUserInitiated(&mut user)?;
                if user.as_bool() && u.starts_with(&format!("chrome-extension://{own_origin}/")) {
                    if let Some(view) = source {
                        view.Navigate(&HSTRING::from(&u))?;
                    }
                } else if user.as_bool() && guard::permitted(&u) {
                    queue(owner, Action::Open(u, false));
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    v.add_WindowCloseRequested(
        &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            Ok(())
        })),
        &mut token,
    )?;
    v.add_NavigationCompleted(
        &NavigationCompletedEventHandler::create(Box::new(move |_, a| {
            if let Some(a) = a {
                let mut ok = BOOL::default();
                a.IsSuccess(&mut ok)?;
                if !internal && !ok.as_bool() {
                    let _ = SetWindowTextW(
                        hwnd,
                        crate::lang::pick(
                            w!("تعذّر فتح لوحة الإضافة • WebView2"),
                            w!("Could not open extension panel • WebView2"),
                        ),
                    );
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    GetClientRect(hwnd, &mut r)?;
    c.SetBounds(r)?;
    c.SetIsVisible(true)?;
    if let Some(html) = html {
        v.NavigateToString(&HSTRING::from(html))?;
    } else {
        v.Navigate(&HSTRING::from(address))?;
    }
    CURRENT.with(|s| s.replace(Some(holder)));
    if about {
        SetTimer(Some(hwnd), 71, 750, None);
    }
    if docked {
        b.layout();
    }
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
    Ok(())
}

pub unsafe fn refresh_theme() {
    let active = CURRENT.with(|s| {
        s.borrow()
            .as_ref()
            .map(|p| (p.window, p.controller.clone()))
    });
    if let Some((hwnd, c)) = active {
        ui::caption(hwnd);
        let _ = theme::apply_view(&c);
    }
}
