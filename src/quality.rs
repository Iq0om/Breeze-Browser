use super::*;
use std::collections::BTreeSet;
use std::{
    os::windows::process::CommandExt,
    process::{Command, Stdio},
};
type Answer = std::result::Result<Vec<u32>, String>;
struct Pending {
    link: String,
    page: Rc<Page>,
    rx: mpsc::Receiver<Answer>,
}
thread_local! {static PENDING:RefCell<Option<Pending>>=const{RefCell::new(None)};}
pub fn busy() -> bool {
    PENDING.with(|s| s.borrow().is_some())
}
pub fn youtube(s: &str) -> Option<String> {
    let u = url::Url::parse(s).ok()?;
    if u.scheme() != "https"
        || !matches!(
            u.host_str()?,
            "youtube.com" | "www.youtube.com" | "m.youtube.com" | "www.youtube-nocookie.com"
        )
        || !guard::permitted(s)
    {
        return None;
    }
    let id = if u.path() == "/watch" {
        u.query_pairs().find(|(k, _)| k == "v")?.1.into_owned()
    } else {
        let mut parts = u.path_segments()?;
        if !matches!(parts.next()?, "embed" | "shorts" | "live") {
            return None;
        }
        parts.next()?.to_string()
    };
    if id.len() != 11
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return None;
    }
    Some(format!("https://www.youtube.com/watch?v={id}"))
}
fn cli() -> Command {
    let mut cmd = Command::new(mdm::exe().with_file_name("misterdownloadmanager-cli.exe"));
    cmd.creation_flags(0x08000000)
        .stdin(Stdio::null())
        .arg("--json");
    cmd
}
fn heights(data: &[u8]) -> Answer {
    let v: serde_json::Value = serde_json::from_slice(data)
        .map_err(|_| crate::lang::pick("تعذّر قراءة رد MDM", "Could not read MDM response"))?;
    let mut h = BTreeSet::new();
    for c in v["choices"].as_array().ok_or(crate::lang::pick(
        "لم يجد MDM جودات متاحة لهذا الفيديو",
        "MDM found no available qualities",
    ))? {
        if let Some(n @ 1..=16384) = c["height"].as_u64() {
            h.insert(n as u32);
        }
    }
    if h.is_empty() {
        return Err(crate::lang::pick("لا توجد جودات متاحة", "No quality options").into());
    }
    Ok(h.into_iter().rev().take(24).collect())
}
pub unsafe fn request(b: &Browser, raw: &str) -> Fallible<()> {
    let page = b.page();
    if page.private {
        return Ok(());
    }
    let Some(link) = youtube(raw) else {
        return mdm::send_video(raw);
    };
    if youtube(&page.url.borrow()).as_ref() != Some(&link) {
        return Err(crate::lang::pick(
            "افتح الفيديو في صفحة يوتيوب الأصلية أولًا",
            "Open the original YouTube video page first",
        )
        .into());
    }
    if busy() {
        return Ok(());
    }
    let (tx, rx) = mpsc::channel();
    let target = link.clone();
    let mut child = cli()
        .arg("video-info")
        .arg(target)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || {
        let start = Instant::now();
        let pipe = child.stdout.take().unwrap();
        let reader = std::thread::spawn(move || {
            use std::io::Read;
            let mut data = Vec::new();
            let _ = pipe.take(4_000_000).read_to_end(&mut data);
            data
        });
        let result = loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => {
                    break heights(&reader.join().unwrap_or_default())
                }
                Ok(Some(_)) => {
                    break Err(crate::lang::pick(
                        "لم يتمكن MDM من قراءة الفيديو. تحقق من توفره وتحديث yt-dlp.",
                        "MDM could not read the video. Check availability and update yt-dlp.",
                    )
                    .into())
                }
                Ok(None) if start.elapsed().as_secs() < 60 => {
                    std::thread::sleep(Duration::from_millis(150))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err(
                        crate::lang::pick("انتهت مهلة استعلام MDM", "MDM request timed out").into(),
                    );
                }
            }
        };
        let _ = tx.send(result);
    });
    PENDING.with(|s| s.replace(Some(Pending { link, page, rx })));
    SetTimer(Some(b.hwnd), 8, 300, None);
    redraw(b.hwnd);
    Ok(())
}
pub unsafe fn poll(b: &Browser) -> Fallible<()> {
    let result = PENDING.with(|s| {
        let mut slot = s.borrow_mut();
        let job = slot.as_ref()?;
        let r = match job.rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(_) => {
                Err(crate::lang::pick("تعذّر الاتصال بـ MDM", "Could not connect to MDM").into())
            }
            Ok(v) => v,
        };
        Some((slot.take().unwrap(), r))
    });
    let Some((job, r)) = result else {
        return Ok(());
    };
    let _ = KillTimer(Some(b.hwnd), 8);
    redraw(b.hwnd);
    if !Rc::ptr_eq(&job.page, &b.page())
        || youtube(&job.page.url.borrow()) != Some(job.link.clone())
    {
        return Ok(());
    }
    let heights = r?;
    let labels: Vec<_> = heights
        .iter()
        .map(|h| {
            local_format!(
                "MDM   ·   {h}p    —    تحميل الفيديو",
                "MDM   ·   {h}p    —    Download video"
            )
        })
        .collect();
    let pick = extensions::choose(b.hwnd, &labels)?;
    if pick == 0 {
        return Ok(());
    }
    let Some(height) = heights.get(pick - 1) else {
        return Ok(());
    };
    let dir = PathBuf::from(std::env::var_os("USERPROFILE").ok_or("USERPROFILE")?)
        .join("Downloads")
        .join("Breeze");
    let prompt = local_format!(
        "{}p\n{}\n{}\nبدء التحميل باستخدام MDM؟",
        "{}p\n{}\n{}\nStart downloading with MDM?",
        height,
        job.link,
        dir.display()
    );
    if MessageBoxW(
        Some(b.hwnd),
        &HSTRING::from(prompt),
        w!("Breeze • MDM"),
        MB_YESNO | MB_DEFBUTTON2,
    ) != IDYES
    {
        return Ok(());
    }
    fs::create_dir_all(&dir)?;
    let mut child = cli()
        .arg("video-get")
        .arg("--quality")
        .arg(height.to_string())
        .arg("--output")
        .arg(&dir)
        .arg(job.link)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let owner = b.hwnd.0 as usize;
    std::thread::spawn(move || {
        let ok = child.wait().is_ok_and(|s| s.success());
        let hwnd = HWND(owner as _);
        if IsWindow(Some(hwnd)).as_bool() {
            let _ = PostMessageW(Some(hwnd), WM_APP + 82, WPARAM(ok as usize), LPARAM(0));
        }
    });
    Ok(())
}
#[test]
fn youtube_urls() {
    assert_eq!(
        youtube("https://www.youtube.com/watch?v=ZK3O402wf1c&t=20").unwrap(),
        "https://www.youtube.com/watch?v=ZK3O402wf1c"
    );
    assert!(youtube("https://www.youtube.com.evil.example/watch?v=ZK3O402wf1c").is_none());
    assert!(youtube("https://youtube.com/shorts/--bad").is_none());
    assert_eq!(
        heights(br#"{"choices":[{"height":720},{"height":null},{"height":1080},{"height":720}]}"#)
            .unwrap(),
        vec![1080, 720]
    );
}
