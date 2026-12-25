use super::*;
use std::process::Command;
fn root() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("Programs\\Mister Download Manager")
}
pub fn exe() -> PathBuf {
    root().join("misterdownloadmanager.exe")
}
pub fn extension() -> PathBuf {
    root().join("extension\\chromium")
}
fn command(address: &str) -> Fallible<Command> {
    if !guard::permitted(address) || address.len() > 16000 {
        return Err(crate::lang::pick(
            "يتطلب MDM رابط HTTP أو HTTPS مباشرًا",
            "MDM requires a direct HTTP or HTTPS URL",
        )
        .into());
    }
    let mut cmd = Command::new(exe());
    cmd.arg("/d").arg(url::Url::parse(address)?.as_str());
    Ok(cmd)
}
pub unsafe fn menu(b: &Browser, popup: Option<String>) -> Fallible<()> {
    let use_addon = toolbar::enabled(&b.folder, toolbar::MDM);
    let mut labels = vec![
        crate::lang::pick(
            "فتح Mister Download Manager",
            "Open Mister Download Manager",
        )
        .to_string(),
        if quality::youtube(&b.page().url.borrow()).is_some() {
            crate::lang::pick("عرض جودات فيديو يوتيوب…", "YouTube video quality…").into()
        } else {
            crate::lang::pick(
                "إرسال رابط الصفحة الحالية إلى MDM",
                "Send current page to MDM",
            )
            .into()
        },
        if b.auto_mdm.get() {
            crate::lang::pick("إيقاف التقاط التحميلات تلقائيًا", "Stop capturing downloads").into()
        } else {
            crate::lang::pick(
                "التقاط التحميلات تلقائيًا باستخدام MDM",
                "Capture downloads automatically with MDM",
            )
            .into()
        },
    ];
    if use_addon {
        labels.push(crate::lang::pick("فتح لوحة إضافة MDM", "Open MDM panel").into());
    } else if extension().join("manifest.json").exists() {
        labels.push(
            crate::lang::pick(
                "تحميل إضافة MDM المرفقة بالبرنامج…",
                "Load bundled MDM extension…",
            )
            .into(),
        );
    }
    match extensions::choose(b.hwnd, &labels)? {
        1 => {
            Command::new(exe()).spawn()?;
        }
        2 => {
            let url = b.page().url.borrow().clone();
            quality::request(b, &url)?;
        }
        3 => {
            let next = !b.auto_mdm.get();
            fs::write(
                b.folder.join("mdm-choice"),
                if next { "auto" } else { "browser" },
            )?;
            b.auto_mdm.set(next);
        }
        4 if use_addon => {
            if let Some(target) = popup {
                panel::open(b, "Mister Download Manager", &target)?;
            } else {
                extensions::manage(b)?;
            }
        }
        4 => extensions::install_mdm(b)?,
        _ => {}
    }
    Ok(())
}
pub struct Handoff {
    args: ICoreWebView2DownloadStartingEventArgs,
    deferred: ICoreWebView2Deferral,
    address: String,
}
impl Drop for Handoff {
    fn drop(&mut self) {
        unsafe {
            let _ = self.deferred.Complete();
        }
    }
}
impl Handoff {
    pub unsafe fn transfer(self) -> Fallible<()> {
        // Leave WebView2 in charge when the manager could not be started.
        command(&self.address)?.spawn()?;
        self.args.SetCancel(true)?;
        self.args.SetHandled(true)?;
        Ok(())
    }
}
pub const VIDEO_PREFIX: &str = "https://video.breeze.invalid/#";
pub fn verified_video(value: &str, key: &str) -> Option<String> {
    let suffix = value
        .strip_prefix(VIDEO_PREFIX)?
        .strip_prefix(key)?
        .strip_prefix('/')?;
    video_url(&format!("{VIDEO_PREFIX}{suffix}"))
}
pub fn video_url(value: &str) -> Option<String> {
    let encoded = value.strip_prefix(VIDEO_PREFIX)?;
    if encoded.contains('&') || encoded.len() > 48000 {
        return None;
    }
    let mut pairs = url::form_urlencoded::parse(encoded.as_bytes());
    let (address, _) = pairs.next()?;
    if guard::permitted(&address) && address.len() <= 16000 {
        return Some(address.into_owned());
    }
    None
}
pub fn send_video(address: &str) -> Fallible<()> {
    command(address)?.spawn()?;
    Ok(())
}
pub unsafe fn watch(view: &ICoreWebView2, hwnd: HWND) -> Result<()> {
    let mut token = 0;
    view.cast::<ICoreWebView2_4>()?.add_DownloadStarting(
        &DownloadStartingEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            if !app().is_some_and(|b| b.auto_mdm.get()) || !exe().is_file() {
                return Ok(());
            }
            let mut ptr = PWSTR::null();
            args.DownloadOperation()?.Uri(&mut ptr)?;
            let address = take_pwstr(ptr);
            if guard::permitted(&address) && address.len() <= 16000 {
                let deferred = args.GetDeferral()?;
                queue(
                    hwnd,
                    Action::Handoff(Handoff {
                        args,
                        deferred,
                        address,
                    }),
                );
            }
            Ok(())
        })),
        &mut token,
    )
}
#[test]
fn arguments() {
    let cmd = command("https://example.org/report.pdf?a=1&b=2").unwrap();
    let args: Vec<_> = cmd.get_args().collect();
    assert_eq!(args.len(), 2);
    assert_eq!(args[0], "/d");
    assert_eq!(args[1], "https://example.org/report.pdf?a=1&b=2");
    assert!(command("file:///C:/test").is_err());
    assert!(command("javascript:alert(1)").is_err());
}
#[test]
fn video_link_validation() {
    assert!(verified_video(
        "https://video.breeze.invalid/#wrong/https%3A%2F%2Fexample.org",
        "right"
    )
    .is_none());
    assert!(verified_video(
        "https://video.breeze.invalid/#right/https%3A%2F%2Fexample.org",
        "right"
    )
    .is_some());
    let url = |s: &str| video_url(&format!("{VIDEO_PREFIX}{s}"));
    assert_eq!(
        url("https%3A%2F%2Fmedia.example%2Fa.mp4%3Fx%3D1%26y%3D%252B").as_deref(),
        Some("https://media.example/a.mp4?x=1&y=%2B")
    );
    assert!(url("file%3A%2F%2F%2FC%3A%2Fx").is_none());
    assert!(url("https%3A%2F%2Fuser%3Apw%40example.org").is_none());
    assert!(url("javascript%3Aalert(1)").is_none());
    assert!(url("https%3A%2F%2Fexample.org&extra").is_none());
}
