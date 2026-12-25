#![windows_subsystem = "windows"]
macro_rules! local_format {
    ($ar:literal,$en:literal $(,$arg:expr)* $(,)?)=>{if crate::lang::english(){format!($en $(,$arg)*)}else{format!($ar $(,$arg)*)}};
}
mod address_edit;
mod cosmetic;
mod extensions;
mod fullscreen;
mod guard;
mod hub;
mod lang;
mod marks;
mod vault;
use marks::*;
mod store;
use fullscreen::*;
mod library;
mod mdm;
mod panel;
#[cfg(test)]
mod privacy_checks;
mod routing;
mod theme;
use library::*;
mod quality;
mod toolbar;
mod ui;
mod updates;
mod upgrade;
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    fs,
    path::PathBuf,
    rc::Rc,
    sync::mpsc,
    time::{Duration, Instant},
};
use ui::*;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{w, Interface, Result, BOOL, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::Com::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
type Fallible<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const DISPATCH: u32 = WM_APP + 3;
const IDLE: Duration = Duration::from_secs(15);
thread_local! {
 static APP:RefCell<Option<Rc<Browser>>>=const{RefCell::new(None)};
 static JOBS:RefCell<VecDeque<Action>>=const{RefCell::new(VecDeque::new())};
}
#[derive(Default)]
struct Page {
    local_html: RefCell<Option<String>>,
    video_key: std::cell::OnceCell<String>,
    exceptions: RefCell<Vec<String>>,
    script: RefCell<String>,
    private: bool,
    url: RefCell<String>,
    pending: RefCell<String>,
    title: RefCell<String>,
    blocked: Cell<u64>,
    generic: Cell<bool>,
    loading: Cell<bool>,
    sleeping: Cell<bool>,
    suspending: Cell<bool>,
    active: Cell<bool>,
    safe_get: Cell<bool>,
    releasable: Cell<bool>,
    discarded: Cell<bool>,
    keep: Cell<bool>,
    idle: Cell<Option<Instant>>,
}
impl Page {
    fn exempt(&self, url: &str) -> bool {
        let list = self.exceptions.borrow();
        !list.is_empty()
            && url::Url::parse(url).is_ok_and(|u| list.contains(&u.origin().ascii_serialization()))
    }
}
struct Tab {
    page: Rc<Page>,
    controller: Option<ICoreWebView2Controller>,
}
impl Drop for Tab {
    fn drop(&mut self) {
        if let Some(c) = &self.controller {
            unsafe {
                let _ = c.Close();
            }
        }
    }
}
type Runtime = (ICoreWebView2Environment, Rc<updates::Manager>);
struct Browser {
    restore: Cell<Option<Restore>>,
    media_full: Cell<bool>,
    buttons: RefCell<Vec<toolbar::Button>>,
    auto_mdm: Cell<bool>,
    extensions_ready: Cell<bool>,
    hwnd: HWND,
    edit: HWND,
    spare: RefCell<Option<mpsc::Receiver<Option<Tab>>>>,
    warming: RefCell<Option<mpsc::Receiver<Option<ICoreWebView2Environment>>>>,
    last_input: Cell<Option<Instant>>,
    runtime: RefCell<Option<Runtime>>,
    blank_since: Cell<Option<Instant>>,
    tabs: RefCell<Vec<Tab>>,
    index: Cell<usize>,
    first: Cell<usize>,
    hover: Cell<i32>,
    eco: Cell<bool>,
    folder: PathBuf,
    engine: Cell<usize>,
    closed: RefCell<Vec<String>>,
    marks: Marks,
    stars: RefCell<Vec<String>>,
    history: RefCell<Vec<String>>,
    editing: Cell<bool>,
}
enum Action {
    Hub(i32, String, String),
    Media,
    Video(String),
    Quality,
    Done(bool),
    Handoff(mdm::Handoff),
    MarkMenu(usize),
    RefreshAppearance,
    AddonMenu(usize),
    Click(i32),
    Open(String, bool),
    Record(String),
    Sync,
    Visit,
    Tick,
    Download,
}
fn app() -> Option<Rc<Browser>> {
    APP.with(|a| a.borrow().clone())
}
fn queue(hwnd: HWND, job: Action) {
    JOBS.with(|jobs| jobs.borrow_mut().push_back(job));
    unsafe {
        let _ = PostMessageW(Some(hwnd), DISPATCH, WPARAM(0), LPARAM(0));
    }
}
fn redraw(hwnd: HWND) {
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}
fn load(file: PathBuf) -> Vec<String> {
    fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .filter(|s| guard::permitted(s))
        .map(str::to_owned)
        .collect()
}
fn shortcut(key: u32) -> Option<i32> {
    unsafe {
        let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
        let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
        match (ctrl, key) {
            (false, 122) => Some(TOGGLE_FULL),
            (false, 27)
                if app().is_some_and(|b| b.restore.get().is_some() && !b.media_full.get()) =>
            {
                Some(EXIT_FULL)
            }
            (true, 187 | 107) => Some(ZOOM_IN),
            (true, 189 | 109) => Some(ZOOM_OUT),
            (true, 48 | 96) => Some(RESET_ZOOM),
            (true, 84) if shift => Some(REOPEN),
            (true, 68) if shift => Some(SAVE),
            (true, 65) if shift => Some(FIND_TAB),
            (true, 84) => Some(NEW),
            (true, 87) => Some(CLOSE),
            (true, 76) => Some(FOCUS),
            (true, 78) if shift => Some(PRIVATE),
            (true, 9) => Some(if shift { PREV } else { NEXT }),
            (true, 66) if shift => Some(BAR),
            (true, 78) if !shift => Some(WINDOW),
            (true, 80) => Some(PRINT),
            (true, 74) => Some(DOWNLOADS),
            (true, 68) => Some(STAR),
            (true, 72) => Some(HISTORY),
            (true, 82) | (false, 116) => Some(RELOAD),
            _ => None,
        }
    }
}
unsafe fn create_controller(
    env: &ICoreWebView2Environment,
    hwnd: HWND,
    private: bool,
) -> Fallible<ICoreWebView2Controller> {
    let factory = env.cast::<ICoreWebView2Environment10>()?;
    let options = factory.CreateCoreWebView2ControllerOptions()?;
    options.SetIsInPrivateModeEnabled(private)?;
    if private {
        options.SetProfileName(w!("BreezePrivate"))?;
    }
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |h| {
            factory
                .CreateCoreWebView2ControllerWithOptions(hwnd, &options, &h)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |status, c| {
            status?;
            let _ = tx.send(c);
            Ok(())
        }),
    )?;
    Ok(rx.recv()?.ok_or("WebView2 controller unavailable")?)
}
impl Browser {
    fn page(&self) -> Rc<Page> {
        self.tabs.borrow()[self.index.get()].page.clone()
    }
    fn controller(&self) -> Option<ICoreWebView2Controller> {
        self.tabs.borrow()[self.index.get()].controller.clone()
    }
    // Prepare a hidden blank view locally. Never navigate to partially typed input.
    unsafe fn prepare_environment(&self, warm: bool) -> Fallible<()> {
        if self.runtime.borrow().is_some() || self.warming.borrow().is_some() {
            return Ok(());
        }
        let folder = &self.folder;
        let path = HSTRING::from(folder.join("Profile").as_os_str());
        let (tx, rx) = mpsc::channel();
        let options = CoreWebView2EnvironmentOptions::default();
        options.set_are_browser_extensions_enabled(true);
        // Apply Chromium cookie restrictions before creating any controller, including warm views.
        // Keep the existing profile and let the engine handle first-party and partitioned cookies.
        #[cfg(test)]
        let restrict = std::env::var("BREEZE_TEST_PHASE").as_deref() != Ok("seed");
        #[cfg(not(test))]
        let restrict = true;
        if restrict {
            options.set_additional_browser_arguments("--test-third-party-cookie-phaseout".into());
        }
        let options: ICoreWebView2EnvironmentOptions = options.into();
        let hwnd = self.hwnd;
        let (sender, spare) = mpsc::channel();
        let done =
            CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |status, env| {
                if warm {
                    let pending = sender.clone();
                    let callback = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
                        move |ok, ctrl| {
                            let tab = ctrl
                                .map(|c| Tab {
                                    page: Rc::new(Page::default()),
                                    controller: Some(c),
                                })
                                .filter(|t| {
                                    ok.is_ok()
                                        && t.controller
                                            .as_ref()
                                            .is_some_and(|c| c.SetIsVisible(false).is_ok())
                                });
                            let _ = pending.send(tab);
                            Ok(())
                        },
                    ));
                    if status.is_err()
                        || !env.as_ref().is_some_and(|e| {
                            e.CreateCoreWebView2Controller(hwnd, &callback).is_ok()
                        })
                    {
                        let _ = sender.send(None);
                    }
                }
                let _ = tx.send(if status.is_ok() { env } else { None });
                Ok(())
            }));
        CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &path, &options, &done)?;
        self.spare.replace(warm.then_some(spare));
        self.warming.replace(Some(rx));
        Ok(())
    }
    unsafe fn runtime(&self) -> Fallible<Runtime> {
        self.blank_since.set(None);
        if let Some(runtime) = self.runtime.borrow().as_ref() {
            return Ok(runtime.clone());
        }
        let prepared = self.warming.borrow().is_some();
        self.prepare_environment(false)?;
        let take_env = || -> Fallible<Option<ICoreWebView2Environment>> {
            let rx = self.warming.take().ok_or("missing WebView2 environment")?;
            Ok(webview2_com::wait_with_pump(rx)?)
        };
        let env = match take_env()? {
            Some(v) => v,
            None if prepared => {
                self.prepare_environment(false)?;
                take_env()?.ok_or("WebView2 unavailable")?
            }
            None => return Err("WebView2 unavailable".into()),
        };
        let runtime = (env, Rc::new(updates::Manager::new()));
        self.runtime.replace(Some(runtime.clone()));
        runtime.1.poll(&self.folder, false);
        Ok(runtime)
    }
    unsafe fn attach(&self) -> Fallible<ICoreWebView2Controller> {
        if let Some(c) = self.controller() {
            return Ok(c);
        }
        let page = self.page();
        let hwnd = self.hwnd;
        let (env, rules) = self.runtime()?;
        let spare = self
            .spare
            .take()
            .filter(|_| !page.private)
            .and_then(|rx| webview2_com::wait_with_pump(rx).ok().flatten())
            .and_then(|mut t| t.controller.take());
        let c = match spare {
            Some(c) => c,
            None => create_controller(&env, hwnd, page.private)?,
        };
        let mut holder = Tab {
            page: page.clone(),
            controller: Some(c.clone()),
        };
        c.SetIsVisible(false)?;
        theme::apply_view(&c)?;
        let view = c.CoreWebView2()?;
        if !page.private {
            mdm::watch(&view, hwnd)?;
            if !self.extensions_ready.get() {
                let profile = view
                    .cast::<ICoreWebView2_13>()?
                    .Profile()?
                    .cast::<ICoreWebView2Profile7>()?;
                if toolbar::sync(self, &profile).is_ok() {
                    self.extensions_ready.set(true);
                }
            }
        }

        page.script.replace(guard::prepare(
            &view,
            page.private,
            &page.exceptions.borrow(),
            &page,
        )?);
        guard::secure(&view, env.clone(), page.clone(), rules.clone(), hwnd)?;
        let mut token = 0;
        let source = page.clone();
        view.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |_, _| {
                if source.active.get() {
                    queue(hwnd, Action::Media);
                }
                Ok(())
            })),
            &mut token,
        )?;
        let current = page.clone();
        view.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |v, _| {
                if let Some(v) = v {
                    let mut p = PWSTR::null();
                    v.Source(&mut p)?;
                    let url = take_pwstr(p);
                    current.url.replace(url.clone());
                    current.pending.replace(url);
                    if current.active.get() {
                        queue(hwnd, Action::Sync);
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |v, _| {
                if let Some(v) = v {
                    let mut p = PWSTR::null();
                    v.DocumentTitle(&mut p)?;
                    page.title.replace(
                        take_pwstr(p)
                            .chars()
                            .filter(|c| {
                                !c.is_control()
                                    && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                            })
                            .take(100)
                            .collect(),
                    );
                    redraw(hwnd);
                }
                Ok(())
            })),
            &mut token,
        )?;
        c.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a {
                    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                    a.KeyEventKind(&mut kind)?;
                    let mut key = 0;
                    a.VirtualKey(&mut key)?;
                    if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN {
                        if let Some(action) = shortcut(key) {
                            a.SetHandled(true)?;
                            queue(hwnd, Action::Click(action));
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        self.tabs.borrow_mut()[self.index.get()].controller = holder.controller.take();
        self.layout();
        c.SetIsVisible(true)?;
        Ok(c)
    }
    unsafe fn visit(&self, url: &str) -> Fallible<()> {
        if !guard::permitted(url) && self.page().local_html.borrow().as_deref() != Some(url) {
            return Ok(());
        }
        self.editing.set(false);
        self.sync();
        let c = self.attach()?;
        c.CoreWebView2()?.Navigate(&HSTRING::from(url))?;
        let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        redraw(self.hwnd);
        Ok(())
    }
    unsafe fn sync(&self) {
        if !self.editing.get() {
            let _ = SetWindowTextW(self.edit, &HSTRING::from(self.page().url.borrow().as_str()));
            SendMessageW(self.edit, 0xb1, Some(WPARAM(0)), Some(LPARAM(0)));
        }
        redraw(self.hwnd);
    }
    unsafe fn activate(&self, index: usize) -> Fallible<()> {
        if self.restore.get().is_some() {
            self.exit_fullscreen()?;
        }
        panel::close();
        if index >= self.tabs.borrow().len() {
            return Ok(());
        }
        if self.index.get() < self.tabs.borrow().len() && self.index.get() != index {
            let old = self.page();
            old.active.set(false);
            old.idle.set(Some(Instant::now()));
            if let Some(c) = self.controller() {
                c.SetIsVisible(false)?;
                // Keep buffers warm for rapid tab switching. Trim after suspension instead.
            }
        }
        self.index.set(index);
        let current = self.page();
        current.active.set(true);
        current.releasable.set(false);
        let _ = SetWindowTextW(
            self.hwnd,
            if current.private {
                crate::lang::pick(
                    w!("Breeze   •   تصفّح خاص"),
                    w!("Breeze   •   Private browsing"),
                )
            } else {
                w!("Breeze")
            },
        );
        current.idle.set(None);
        self.editing.set(false);
        self.sync();
        self.layout();
        if let Some(c) = self.controller() {
            c.CoreWebView2()?.cast::<ICoreWebView2_3>()?.Resume()?;
            memory_hint(&c, false);
            current.sleeping.set(false);
            c.SetIsVisible(true)?;
            let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        } else if current.discarded.get() {
            let url = current.url.borrow().clone();
            self.visit(&url)?;
            current.discarded.set(false);
        } else {
            self.focus();
        }
        Ok(())
    }
    unsafe fn open(&self, private: bool, url: &str) -> Fallible<()> {
        let page = Page {
            private,
            ..Default::default()
        };
        self.tabs.borrow_mut().push(Tab {
            page: Rc::new(page),
            controller: None,
        });
        let index = self.tabs.borrow().len() - 1;
        self.activate(index)?;
        if !url.is_empty() {
            self.visit(url)?;
        }
        Ok(())
    }
    fn trim_runtime(&self) {
        if self
            .last_input
            .get()
            .is_some_and(|t| t.elapsed() >= Duration::from_secs(20))
        {
            self.warming.take();
            self.spare.take();
            self.last_input.set(None);
        }
        if panel::visible()
            || self.tabs.borrow().iter().any(|t| t.controller.is_some())
            || store::busy()
        {
            self.blank_since.set(None);
            return;
        }
        let Some(since) = self.blank_since.get() else {
            self.blank_since.set(Some(Instant::now()));
            return;
        };
        if since.elapsed() >= Duration::from_secs(5) {
            let old = self.runtime.borrow_mut().take();
            drop(old);
        }
    }
    unsafe fn close(&self, i: usize) -> Fallible<()> {
        if self.restore.get().is_some() {
            self.exit_fullscreen()?;
        }
        if i >= self.tabs.borrow().len() {
            return Ok(());
        }
        let old = self.index.get();
        let removed = self.tabs.borrow_mut().remove(i);
        if !removed.page.private
            && removed.page.safe_get.get()
            && guard::permitted(&removed.page.url.borrow())
        {
            let mut recent = self.closed.borrow_mut();
            if recent.len() >= 15 {
                recent.remove(0);
            }
            recent.push(removed.page.url.borrow().clone());
        }
        removed.page.active.set(false);
        drop(removed);
        let len = self.tabs.borrow().len();
        if len == 0 {
            DestroyWindow(self.hwnd)?;
            return Ok(());
        }
        let idx = if i < old { old - 1 } else { old.min(len - 1) };
        self.index.set(idx);
        self.activate(idx)
    }
    unsafe fn sleep(&self, force: bool) {
        let now = Instant::now();
        for tab in self.tabs.borrow().iter() {
            let p = tab.page.clone();
            if (p.active.get() && !IsIconic(self.hwnd).as_bool())
                || p.keep.get()
                || p.sleeping.get()
                || p.suspending.get()
                || p.loading.get()
            {
                continue;
            }
            if !force
                && p.idle.get().is_none_or(|t| {
                    now.duration_since(t)
                        < if self.tabs.borrow().len() >= 3 {
                            Duration::from_secs(10)
                        } else {
                            IDLE
                        }
                })
            {
                continue;
            }
            let Some(c) = &tab.controller else { continue };
            let Ok(view) = c.CoreWebView2() else { continue };
            let Ok(audio) = view.cast::<ICoreWebView2_8>() else {
                continue;
            };
            let mut playing = BOOL::default();
            if audio.IsDocumentPlayingAudio(&mut playing).is_err() || playing.as_bool() {
                p.idle.set(Some(now));
                continue;
            }
            let Ok(v) = view.cast::<ICoreWebView2_3>() else {
                continue;
            };
            p.releasable.set(false);
            let can_release = !p.active.get()
                && p.safe_get.get()
                && self.eco.get()
                && !p.private
                && !force
                && guard::permitted(&p.url.borrow());
            let background_since = p.idle.get();
            let hwnd = self.hwnd;
            p.suspending.set(true);
            let check = p.clone();
            let background_controller = c.clone();
            let suspend = move |safe: bool| -> Result<()> {
                if (p.active.get() && !IsIconic(hwnd).as_bool())
                    || p.idle.get() != background_since
                    || p.loading.get()
                    || p.keep.get()
                {
                    p.suspending.set(false);
                    return Ok(());
                }
                let pending = p.clone();
                let callback =
                    TrySuspendCompletedHandler::create(Box::new(move |status, success| {
                        p.suspending.set(false);
                        p.sleeping.set(
                            status.is_ok()
                                && success
                                && (!p.active.get() || IsIconic(hwnd).as_bool()),
                        );
                        if p.sleeping.get() {
                            memory_hint(&background_controller, true);
                        }
                        p.releasable
                            .set(safe && p.sleeping.get() && p.idle.get() == background_since);
                        redraw(hwnd);
                        Ok(())
                    }));
                if v.TrySuspend(&callback).is_err() {
                    pending.suspending.set(false);
                }
                Ok(())
            };
            let probe = check.clone();
            let done = ExecuteScriptCompletedHandler::create(Box::new(move |status, value| {
                if status.is_ok() && matches!(value.as_str(), "true" | "false") {
                    return suspend(can_release && value == "true");
                }
                probe.suspending.set(false);
                if probe.idle.get() == background_since && background_since.is_some() {
                    probe.idle.set(Some(Instant::now()));
                }
                Ok(())
            }));
            // Silent video and live streams can be active even without audible output.
            let idle = if can_release {
                include_str!("idle.js")
            } else {
                "false"
            };
            let script=HSTRING::from(format!("Array.from(document.querySelectorAll('video,audio')).some(m=>(!m.paused&&!m.ended)||!!m.srcObject)?null:{idle}"));
            if view.ExecuteScript(&script, &done).is_err() {
                check.suspending.set(false);
            }
        }
    }
    unsafe fn discard(&self) {
        let answer=MessageBoxW(Some(self.hwnd),crate::lang::pick(w!("ستُغلق الصفحات المعلّقة العادية وتُعاد عند اختيارها. قد تفقد النماذج غير المحفوظة وسجل الرجوع داخل التبويب. هل تتابع؟"),w!("Regular sleeping tabs will reload when selected. Unsaved forms and back history may be lost. Continue?")),crate::lang::pick(w!("تحرير الذاكرة"),w!("Free memory")),MB_YESNO|MB_ICONWARNING|MB_DEFBUTTON2);
        if answer == IDYES {
            self.release_sleepers(false);
        }
    }
    unsafe fn release_sleepers(&self, automatic: bool) {
        let delay = if self.tabs.borrow().len() >= 3 {
            25
        } else {
            40
        };
        let mut controllers = Vec::new();
        for tab in self.tabs.borrow_mut().iter_mut() {
            let p = &tab.page;
            if automatic
                && (!p.releasable.get()
                    || p.idle
                        .get()
                        .is_none_or(|t| t.elapsed() < Duration::from_secs(delay)))
            {
                continue;
            }
            if !p.active.get()
                && !p.private
                && !p.keep.get()
                && p.sleeping.get()
                && guard::permitted(&p.url.borrow())
            {
                if let Some(c) = tab.controller.take() {
                    p.releasable.set(false);
                    p.discarded.set(true);
                    p.sleeping.set(false);
                    controllers.push(c);
                }
            }
        }
        if controllers.is_empty() {
            return;
        }
        for c in controllers {
            let _ = c.Close();
        }
        redraw(self.hwnd);
    }
    unsafe fn handle(&self, job: Action) -> Fallible<()> {
        match job {
            Action::Hub(mode, cmd, key) => hub::dispatch(self, mode, cmd, key)?,
            Action::Open(u, private) => self.open(private, &u)?,
            Action::Tick => {
                if self.controller().is_none() {
                    redraw(self.hwnd);
                }
                self.sleep(false);
                if !IsIconic(self.hwnd).as_bool() {
                    if let (Some(c), Some((_, m))) =
                        (self.controller(), self.runtime.borrow().as_ref())
                    {
                        let p = self.page();
                        if p.generic.get() && !p.loading.get() {
                            if let Ok(v) = c.CoreWebView2() {
                                cosmetic::collect(&v, m, &p, &p.url.borrow(), false);
                            }
                        }
                    }
                }
                if self.eco.get() {
                    self.release_sleepers(true);
                }
                self.trim_runtime();
                if let Some((_, rules)) = self.runtime.borrow().as_ref() {
                    rules.poll(&self.folder, false);
                }
            }
            Action::Media => self.media_changed()?,
            Action::Sync => {
                let url = self.page().url.borrow().clone();
                panel::close_if_changed(&url);
                self.sync();
                self.layout();
            }
            Action::Video(url) => quality::request(self, &url)?,
            Action::Quality => quality::poll(self)?,
            Action::Done(ok) => {
                let text = if ok {
                    crate::lang::pick(
                        w!("اكتمل التحميل في Downloads\\Breeze"),
                        w!("Download complete in Downloads\\Breeze"),
                    )
                } else {
                    crate::lang::pick(
                        w!("تعذّر تحميل الفيديو باستخدام MDM"),
                        w!("Could not download video with MDM"),
                    )
                };
                MessageBoxW(Some(self.hwnd), text, w!("Breeze • MDM"), MB_OK);
            }
            Action::Handoff(h) => h.transfer()?,
            Action::AddonMenu(i) => toolbar::click(self, i, true)?,
            Action::Download => store::poll(self)?,
            Action::Record(url) => {
                self.history
                    .replace(vault::history(&self.folder, vault::Change::Record(&url))?);
            }
            Action::Visit => {
                let mut buf = vec![0; GetWindowTextLengthW(self.edit) as usize + 1];
                let n = GetWindowTextW(self.edit, &mut buf);
                if let Some(u) = guard::address(
                    &String::from_utf16_lossy(&buf[..n as usize]),
                    self.engine.get(),
                ) {
                    self.visit(&u)?
                } else {
                    self.editing.set(false);
                    self.sync();
                    report(
                        self.hwnd,
                        crate::lang::pick(
                            "أدخل عنوان HTTP أو HTTPS صالحًا أو عبارة بحث.",
                            "Enter an HTTP or HTTPS address or search term.",
                        ),
                    );
                }
            }
            Action::RefreshAppearance => theme::refresh(self, None)?,
            Action::MarkMenu(i) => self.mark_action(i, true)?,
            Action::Click(id) => {
                let len = self.tabs.borrow().len();
                let i = self.index.get();
                let page = self.page();
                match id {
                    ENGINE | ZOOM_IN | ZOOM_OUT | RESET_ZOOM | READ | SAVE | REOPEN | DUP
                    | FIND_TAB | CLEAN => self.tools(id)?,
                    TOGGLE_FULL => {
                        if self.restore.get().is_some() {
                            self.exit_fullscreen()?;
                        } else {
                            self.fullscreen(true)?;
                        }
                    }
                    EXIT_FULL => self.exit_fullscreen()?,
                    NEW => self.open(page.private, "")?,
                    PRIVATE => self.open(true, "")?,
                    NORMAL => self.open(false, "")?,
                    CLOSE => self.close(i)?,
                    NEXT => self.activate((i + 1) % len)?,
                    PREV => self.activate((i + len - 1) % len)?,
                    ECO => {
                        let path = self.folder.join("memory-saver");
                        if self.eco.get(){fs::remove_file(path)?;self.eco.set(false);}
 else if MessageBoxW(Some(self.hwnd),crate::lang::pick(w!("بعد ٢٥ ثانية من الخمول عند فتح ٣ تبويبات أو أكثر، أو ٤٠ ثانية عند فتح عدد أقل، تُحرَّر الصفحات المؤهلة وتُعاد عند اختيارها. قد تفقد حالة الصفحة وسجل الرجوع. اختر إبقاء التبويب نشطًا للصفحات المهمة."),w!("Eligible tabs are unloaded after 25 seconds of inactivity with three or more tabs, or 40 seconds otherwise. Back history and page state may be lost. Keep important tabs awake.")),crate::lang::pick(w!("تشغيل توفير الذاكرة المكثّف؟"),w!("Enable extra memory savings?")),MB_YESNO|MB_DEFBUTTON2)==IDYES{
 fs::write(path,"on")?;self.eco.set(true);
 }
                    }
                    STORE_PAGE => self.open(false, store::HOME)?,
                    INSTALL => store::start(self),
                    TOGGLE => {
                        let url = page.url.borrow().clone();
                        if guard::permitted(&url) {
                            let origin = url::Url::parse(&url)?.origin().ascii_serialization();
                            let mut exceptions = page.exceptions.borrow().clone();
                            if exceptions.contains(&origin) {
                                exceptions.retain(|u| u != &origin);
                            } else {
                                exceptions.push(origin);
                            }
                            if let Some(c) = self.controller() {
                                let v = c.CoreWebView2()?;
                                let new_id = guard::prepare(&v, page.private, &exceptions, &page)?;
                                if let Err(e) = v.RemoveScriptToExecuteOnDocumentCreated(
                                    &HSTRING::from(page.script.borrow().as_str()),
                                ) {
                                    let _ = v.RemoveScriptToExecuteOnDocumentCreated(
                                        &HSTRING::from(new_id),
                                    );
                                    return Err(e.into());
                                }
                                page.exceptions.replace(exceptions);
                                page.script.replace(new_id);
                                v.Reload()?;
                            }
                        }
                    }
                    REFRESH => {
                        self.runtime()?.1.poll(&self.folder, true);
                    }
                    RELEASE => self.discard(),
                    FOCUS => {
                        if self.restore.get().is_some() {
                            self.exit_fullscreen()?;
                        }
                        self.focus();
                    }
                    SLEEP => self.sleep(true),
                    KEEP => {
                        page.keep.set(!page.keep.get());
                        redraw(self.hwnd);
                    }
                    DEFAULT_BROWSER => {
                        let installed = std::env::var_os("LOCALAPPDATA").is_some_and(|dir| {
                            PathBuf::from(dir)
                                .join("Programs\\Breeze\\current.txt")
                                .is_file()
                        });
                        if !installed {
                            report(self.hwnd,crate::lang::pick("ثبّت Breeze باستخدام ملف التثبيت EXE أولًا لإظهاره ضمن التطبيقات الافتراضية.","Install Breeze using the EXE first to list it in Default apps."));
                        } else {
                            std::process::Command::new(
                                PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows")?)
                                    .join("explorer.exe"),
                            )
                            .arg("ms-settings:defaultapps?registeredAppUser=Breeze")
                            .spawn()?;
                        }
                    }
                    lang::AR | lang::EN => {
                        lang::select(&self.folder, id)?;
                        panel::close();
                        if page.private {
                            let _ = SetWindowTextW(
                                self.hwnd,
                                crate::lang::pick(
                                    w!("Breeze   •   تصفّح خاص"),
                                    w!("Breeze   •   Private browsing"),
                                ),
                            );
                        }
                        self.sync();
                    }
                    theme::DAY | theme::DARK | theme::SYSTEM => theme::refresh(self, Some(id))?,
                    MENU | typeface::MENU_ID => ui::flyout(self, id == typeface::MENU_ID)?,
                    typeface::FIRST..=typeface::LAST => typeface::apply(self, id)?,
                    EXTRA | SHIELD => self.menu(id)?,
                    ABOUT | HISTORY | BOOKMARKS | ALL_ADDONS | EXTENSIONS => {
                        panel::hub(self, if id == EXTENSIONS { ALL_ADDONS } else { id })?
                    }
                    CLEAR => {
                        vault::history(&self.folder, vault::Change::Clear)?;
                        self.history.borrow_mut().clear();
                        self.closed.borrow_mut().clear();
                        redraw(self.hwnd);
                    }
                    STAR => self.bookmark()?,
                    BAR => self.toggle_bar()?,
                    MORE => panel::hub(self, BOOKMARKS)?,
                    WINDOW => {
                        std::process::Command::new(std::env::current_exe()?).spawn()?;
                    }
                    EXIT => {
                        PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0))?;
                    }
                    PRINT => {
                        if let Some(c) = self.controller() {
                            c.CoreWebView2()?
                                .cast::<ICoreWebView2_16>()?
                                .ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER)?;
                        }
                    }
                    DOWNLOADS => {
                        if let Some(c) = self.controller() {
                            c.CoreWebView2()?
                                .cast::<ICoreWebView2_9>()?
                                .OpenDefaultDownloadDialog()?;
                        }
                    }
                    n if n < 0 => self.mark_action((-n - 1) as usize, false)?,
                    BACK | FORWARD | RELOAD => {
                        if let Some(c) = self.controller() {
                            let view = c.CoreWebView2()?;
                            match id {
                                BACK => {
                                    let _ = view.GoBack();
                                }
                                FORWARD => {
                                    let _ = view.GoForward();
                                }
                                _ => {
                                    if page.loading.get() {
                                        view.Stop()?
                                    } else {
                                        view.Reload()?
                                    }
                                }
                            }
                        }
                    }
                    n if (ADDON..TAB).contains(&n) => {
                        toolbar::click(self, (n - ADDON) as usize, false)?
                    }
                    n if n >= TAB => {
                        let idx = ((n - TAB) / 2) as usize;
                        if n % 2 == 0 {
                            self.activate(idx)?
                        } else {
                            self.close(idx)?
                        }
                    }
                    n if n >= LINK => {
                        if let Some((_, url)) = LINKS.get((n - LINK) as usize) {
                            self.visit(url)?;
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return LRESULT(0);
    }
    if let Some(b) = app() {
        if b.hwnd == hwnd {
            match msg {
                WM_ACTIVATEAPP if wp.0 != 0 => {
                    b.reload_marks();
                    queue(hwnd, Action::RefreshAppearance);
                }
                WM_SETTINGCHANGE | WM_THEMECHANGED => queue(hwnd, Action::RefreshAppearance),
                WM_PAINT => {
                    b.paint();
                    return LRESULT(0);
                }
                WM_ERASEBKGND => return LRESULT(1),
                WM_SIZE => {
                    if !b.tabs.borrow().is_empty() {
                        let visible = wp.0 != SIZE_MINIMIZED as usize;
                        if visible {
                            b.layout();
                        }
                        if let Some(c) = b.controller() {
                            let _ = c.SetIsVisible(visible);
                            if visible {
                                memory_hint(&c, false);
                            }
                            let p = b.page();
                            if visible {
                                p.idle.set(None);
                                if let Ok(view) =
                                    c.CoreWebView2().and_then(|v| v.cast::<ICoreWebView2_3>())
                                {
                                    let _ = view.Resume();
                                }
                                p.sleeping.set(false);
                            } else {
                                p.idle.set(Some(Instant::now()));
                            }
                        }
                    }
                    return LRESULT(0);
                }
                WM_GETMINMAXINFO => {
                    let m = &mut *(lp.0 as *mut MINMAXINFO);
                    m.ptMinTrackSize = POINT { x: 640, y: 475 };
                    return LRESULT(0);
                }
                WM_CTLCOLOREDIT => return edit_color(HDC(wp.0 as _)),
                WM_COMMAND if wp.0 & 65535 == 4 => match (wp.0 >> 16) as u32 {
                    EN_SETFOCUS => b.editing.set(true),
                    EN_CHANGE
                        if b.editing.get()
                            && b.runtime.borrow().is_none()
                            && !b.tabs.borrow().is_empty()
                            && !b.page().private
                            && GetWindowTextLengthW(b.edit) > 0 =>
                    {
                        b.last_input.set(Some(Instant::now()));
                        let _ = b.prepare_environment(true);
                    }
                    EN_KILLFOCUS => {
                        b.editing.set(false);
                        queue(hwnd, Action::Sync);
                    }
                    _ => {}
                },
                WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_MOUSEMOVE => {
                    let x = lp.0 as i16 as i32;
                    let y = (lp.0 >> 16) as i16 as i32;
                    let id = b.hit(x, y);
                    if b.hover.replace(id) != id {
                        redraw(hwnd)
                    }
                    if id < 0 && (msg == WM_RBUTTONUP || msg == WM_MBUTTONUP) {
                        queue(
                            hwnd,
                            if msg == WM_RBUTTONUP {
                                Action::MarkMenu((-id - 1) as usize)
                            } else {
                                Action::Open(b.stars.borrow()[(-id - 1) as usize].clone(), false)
                            },
                        );
                    }
                    if msg == WM_RBUTTONUP && (ADDON..TAB).contains(&id) {
                        queue(hwnd, Action::AddonMenu((id - ADDON) as usize));
                    }
                    if msg == WM_LBUTTONUP && id != 0 {
                        queue(hwnd, Action::Click(id));
                    }
                    if id != 0 {
                        if let Ok(cursor) = LoadCursorW(None, IDC_HAND) {
                            SetCursor(Some(cursor));
                        }
                    }
                    return LRESULT(0);
                }
                m if m == WM_APP + 82 => {
                    queue(hwnd, Action::Done(wp.0 != 0));
                    return LRESULT(0);
                }
                WM_TIMER if wp.0 == 8 => {
                    queue(hwnd, Action::Quality);
                    return LRESULT(0);
                }
                WM_TIMER if wp.0 == 2 => {
                    queue(hwnd, Action::Download);
                    return LRESULT(0);
                }
                WM_TIMER if wp.0 == 1 => {
                    queue(hwnd, Action::Tick);
                    return LRESULT(0);
                }
                _ => {}
            }
        }
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
fn main() {
    if let Some(root) = upgrade::installed() {
        unsafe {
            let _ =
                windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(routing::APP_ID);
        }
        if let Some(exe) = routing::target(&root) {
            if exe
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|x| x.to_str())
                .and_then(routing::version)
                > routing::version(env!("CARGO_PKG_VERSION"))
                && routing::launch(&exe).is_ok()
            {
                return;
            }
        }
    }
    let restored = match std::env::var("BREEZE_PROTECTED_TABS") {
        Ok(data) => vault::open_tabs(&data).ok(),
        Err(_) => std::env::var("BREEZE_RESTART_TABS").ok(), // Upgrade from 0.9.6
    };
    std::env::remove_var("BREEZE_PROTECTED_TABS");
    std::env::remove_var("BREEZE_RESTART_TABS");
    upgrade::start();
    unsafe {
        if let Err(e) = run(restored) {
            report(HWND::default(), &e.to_string());
        }
    }
}
unsafe fn report(hwnd: HWND, s: &str) {
    MessageBoxW(Some(hwnd), &HSTRING::from(s), w!("Breeze"), MB_ICONERROR);
}
unsafe fn memory_hint(c: &ICoreWebView2Controller, low: bool) {
    if let Ok(view) = c.CoreWebView2().and_then(|v| v.cast::<ICoreWebView2_19>()) {
        let _ = view.SetMemoryUsageTargetLevel(if low {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        });
    }
}
unsafe fn run(restored: Option<String>) -> Fallible<()> {
    use windows::Win32::UI::HiDpi::*;
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE_GDISCALED);
    CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    let class = w!("BreezeWindowV2");
    let icon = load_icon();
    RegisterClassW(&WNDCLASSW {
        lpszClassName: class,
        lpfnWndProc: Some(proc),
        hIcon: icon,
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        ..Default::default()
    });
    let hwnd = CreateWindowExW(
        Default::default(),
        class,
        w!("Breeze"),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        1240,
        820,
        None,
        None,
        None,
        None,
    )?;
    let folder =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA")?).join("Breeze");
    fs::create_dir_all(&folder)?;
    theme::load(&folder);
    lang::load(&folder);
    typeface::load(&folder);
    let edit = create_edit(hwnd)?;
    let b = browser_state(folder, hwnd, edit);
    match vault::history(&b.folder,vault::Change::Load){
        Ok(list)=>{b.history.replace(list);},
        Err(_)=>report(hwnd,crate::lang::pick("تعذّر فتح سجل Breeze المشفّر أو ترحيل السجل القديم. قد تبقى نسخة نصية قديمة. أغلق نوافذ Breeze الأخرى وأعد المحاولة.","Could not open or migrate encrypted history. An old plaintext copy may remain. Close other Breeze windows and retry.")),
    }
    APP.with(|a| a.replace(Some(b.clone())));
    if let Some((index, urls)) =
        restored.and_then(|s| serde_json::from_str::<(usize, Vec<String>)>(&s).ok())
    {
        for u in urls.into_iter().filter(|u| guard::permitted(u)) {
            let page = Page::default();
            page.url.replace(u);
            page.discarded.set(true);
            b.tabs.borrow_mut().push(Tab {
                page: Rc::new(page),
                controller: None,
            });
        }
        let count = b.tabs.borrow().len();
        if count > 0 {
            b.activate(index.min(count - 1))?;
        }
    }
    if b.tabs.borrow().is_empty() {
        b.open(false, "")?;
    }
    let _ = ShowWindow(hwnd, SW_SHOW);
    b.focus();
    SetTimer(Some(hwnd), 1, 5000, None);
    if let Some(u) = std::env::args_os()
        .nth(1)
        .and_then(|s| s.into_string().ok())
    {
        if guard::permitted(&u) {
            b.visit(&u)?;
        } else if let Some(url) = guard::local_html(&u) {
            b.page().local_html.replace(Some(url.clone()));
            b.visit(&url)?;
        }
    }

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
        if msg.message == DISPATCH || JOBS.with(|q| !q.borrow().is_empty()) {
            loop {
                let Some(job) = JOBS.with(|q| q.borrow_mut().pop_front()) else {
                    break;
                };
                if !IsWindow(Some(hwnd)).as_bool() {
                    break;
                }
                if let Err(e) = b.handle(job) {
                    report(hwnd, &e.to_string());
                }
            }
            if msg.message == DISPATCH {
                continue;
            }
        }
        if address_edit::intercept(&b, &msg) {
            continue;
        }
        if msg.message == WM_KEYDOWN {
            if let Some(id) = shortcut(msg.wParam.0 as u32) {
                queue(hwnd, Action::Click(id));
                continue;
            }
            if msg.hwnd == edit {
                if msg.wParam.0 == 13 {
                    queue(hwnd, Action::Visit);
                    continue;
                }
                if msg.wParam.0 == 27 {
                    b.editing.set(false);
                    b.sync();
                    b.focus();
                    continue;
                }
            }
        }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    panel::close();
    APP.with(|a| a.take());
    drop(b);
    CoUninitialize();
    Ok(())
}

fn browser_state(folder: PathBuf, hwnd: HWND, edit: HWND) -> Rc<Browser> {
    Rc::new(Browser {
        restore: Cell::new(None),
        media_full: Cell::new(false),
        buttons: RefCell::new(toolbar::load(&folder)),
        auto_mdm: Cell::new(
            fs::read_to_string(folder.join("mdm-choice")).map_or(true, |s| s != "browser"),
        ),
        extensions_ready: Cell::new(false),
        hwnd,
        edit,
        warming: Default::default(),
        spare: Default::default(),
        last_input: Cell::new(None),
        runtime: Default::default(),
        blank_since: Cell::new(None),
        tabs: Default::default(),
        index: Cell::new(0),
        first: Cell::new(0),
        hover: Cell::new(0),
        engine: Cell::new(
            fs::read_to_string(folder.join("engine.txt"))
                .ok()
                .and_then(|s| s.parse::<usize>().ok())
                .filter(|i| *i <= 2)
                .unwrap_or(0),
        ),
        closed: Default::default(),
        marks: Marks::load(&folder),
        stars: RefCell::new(load(folder.join("stars.txt"))),
        history: RefCell::default(),
        eco: Cell::new(folder.join("memory-saver").exists()),
        folder,
        editing: Cell::new(false),
    })
}

#[test]
#[ignore = "local WebView2 benchmark; set BREEZE_TEST_MP4 to a small muted clip"]
fn local_playback_bench() -> Fallible<()> {
    use base64::Engine;
    use std::io::{Read, Write};
    let bytes = fs::read(std::env::var_os("BREEZE_TEST_MP4").unwrap())?;
    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
    let server = std::net::TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://{}/", server.local_addr()?);
    std::thread::spawn(move || {
        let html = format!(
            r#"<!doctype html><meta charset=utf-8><link rel="icon" href="data:,"><title>test</title>
 <video muted autoplay playsinline width=640 id=v></video>
 <script>
 let v=document.getElementById('v'),start,page;
 v.onplaying=()=>{{start??=performance.now()}};
 window.onload=()=>{{page=performance.now()}};
 v.src="data:video/mp4;base64,{data}";
 v.play().catch(e=>document.title='error-'+e.name);
 const root=document.createElement('div');root.style.display='none';
 for(let i=0;i<3500;i++){{let el=document.createElement('span');el.className='article-item level'+(i%80);el.textContent='اختبار Test';root.appendChild(el)}}
 document.body.appendChild(root);
 setInterval(()=>{{if(start&&page&&v.currentTime>.4)document.title='ok:'+Math.round(page)+','+Math.round(start)+','+v.getVideoPlaybackQuality().droppedVideoFrames}},30);
 </script>"#
        );
        for mut stream in server.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
            let mut buf = [0; 4096];
            if stream.read(&mut buf).unwrap_or(0) > 0 {
                let _=write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",html.len(),html);
            }
        }
    });
    let dir = tempfile::tempdir()?;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let hwnd = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("Benchmark"),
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
        if std::env::var_os("BREEZE_PREPARE").is_some() {
            b.prepare_environment(true)?;
            let begin = Instant::now();
            while begin.elapsed() < Duration::from_millis(350) {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        let now = Instant::now();
        b.attach()?;
        println!("attach ms {}", now.elapsed().as_millis());
        for i in 0..8 {
            let p = b.page();
            p.title.borrow_mut().clear();
            b.visit(&format!("{url}?run={i}"))?;
            let start = Instant::now();
            loop {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let r = p.title.borrow();
                if let Some(val) = r.strip_prefix("ok:") {
                    println!("page,play,drops {val}");
                    break;
                }
                if start.elapsed() > Duration::from_secs(6) {
                    return Err(format!("timeout {r}").into());
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        drop(b);
        DestroyWindow(hwnd)?;
        CoUninitialize();
    }
    Ok(())
}
