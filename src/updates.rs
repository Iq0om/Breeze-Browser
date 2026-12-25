use super::*;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    time::SystemTime,
};
use windows::Win32::Networking::WinHttp::*;

const DAY: Duration = Duration::from_secs(86400);
const MAX: usize = 12 * 1024 * 1024;
const LISTS: [(&str, &str); 2] = [("easylist", "EasyList"), ("easyprivacy", "EasyPrivacy")];

struct Handle(*mut c_void);
impl Handle {
    fn checked(ptr: *mut c_void) -> Fallible<Self> {
        if ptr.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(Self(ptr))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}
fn fetch(name: &str) -> Fallible<String> {
    let bytes = download("easylist.to", &format!("/easylist/{name}.txt"), MAX, false)?;
    Ok(String::from_utf8(bytes)?)
}
pub fn download(host: &str, path: &str, limit: usize, store_redirect: bool) -> Fallible<Vec<u8>> {
    unsafe {
        let none = PCWSTR::null();
        let session = Handle::checked(WinHttpOpen(
            w!("Breeze/0.5"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            none,
            none,
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 8000, 10000, 10000, 20000)?;
        let server = Handle::checked(WinHttpConnect(session.0, &HSTRING::from(host), 443, 0))?;
        let path = HSTRING::from(path);
        let req = Handle::checked(WinHttpOpenRequest(
            server.0,
            w!("GET"),
            &path,
            none,
            none,
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSetOption(
            Some(req.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes()),
        )?;
        WinHttpSendRequest(req.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(req.0, null_mut())?;
        let mut code = 0u32;
        let mut size = 4;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            none,
            Some(&mut code as *mut u32 as _),
            &mut size,
            null_mut(),
        )?;
        if store_redirect && matches!(code, 301 | 302 | 303 | 307 | 308) {
            let mut location = vec![0u16; 8192];
            let mut len = (location.len() * 2) as u32;
            WinHttpQueryHeaders(
                req.0,
                WINHTTP_QUERY_LOCATION,
                none,
                Some(location.as_mut_ptr() as _),
                &mut len,
                null_mut(),
            )?;
            let target = url::Url::parse(&String::from_utf16(&location[..len as usize / 2])?)?;
            if target.scheme() != "https"
                || target.port().is_some()
                || if host == "github.com" {
                    target.host_str() != Some("release-assets.githubusercontent.com")
                } else {
                    !matches!(
                        target.host_str(),
                        Some(
                            "clients2.googleusercontent.com"
                                | "clients2.google.com"
                                | "edgedl.me.gvt1.com"
                                | "redirector.gvt1.com"
                        )
                    )
                }
            {
                return Err("Unexpected store redirect".into());
            }
            return download(
                target.host_str().unwrap(),
                &target[url::Position::BeforePath..],
                limit,
                false,
            );
        }
        if code != 200 {
            return Err(format!("HTTP {code}").into());
        }
        let mut data = Vec::new();
        let mut buffer = [0u8; 32768];
        loop {
            let mut n = 0;
            WinHttpReadData(req.0, buffer.as_mut_ptr() as _, buffer.len() as u32, &mut n)?;
            if n == 0 {
                break;
            }
            if data.len() + n as usize > limit {
                return Err("oversize download".into());
            }
            data.extend_from_slice(&buffer[..n as usize]);
        }
        Ok(data)
    }
}
fn version(text: &str, title: &str) -> Fallible<u64> {
    if text.len() > MAX
        || !text.starts_with("[Adblock Plus ")
        || !text
            .lines()
            .take(10)
            .any(|s| s == format!("! Title: {title}"))
        || text.lines().count() < 10000
    {
        return Err("invalid filter list".into());
    }
    Ok(text
        .lines()
        .take(10)
        .find_map(|s| s.strip_prefix("! Version: "))
        .ok_or("missing version")?
        .trim()
        .parse()?)
}
fn validate(lists: &[String; 2]) -> Fallible<[u64; 2]> {
    Ok([
        version(&lists[0], LISTS[0].1)?,
        version(&lists[1], LISTS[1].1)?,
    ])
}
fn compile(lists: [String; 2]) -> Fallible<Vec<u8>> {
    let mut filters = adblock::lists::FilterSet::new(false);
    for text in lists {
        filters.add_filter_list(text, Default::default());
    }
    let engine = adblock::Engine::new_with_filter_set(filters);
    let site = "https://example.org/";
    for url in [
        "https://securepubads.g.doubleclick.net/tag/js/gpt.js",
        "https://www.google-analytics.com/analytics.js",
    ] {
        if !guard::deny(&engine, url, site, "script", "get") {
            return Err("missing protection".into());
        }
    }
    if guard::deny(&engine, "https://example.org/app.js", site, "script", "get") {
        return Err("invalid blocking rule".into());
    }
    Ok(engine.serialize())
}
struct Update {
    bytes: Option<Vec<u8>>,
    version: u64,
    cached: bool,
}
fn refresh(dir: PathBuf, initial: bool, force: bool, tx: &mpsc::Sender<Update>) -> Fallible<()> {
    let path = dir.join("lists-v3.json");
    let cached = fs::metadata(&path)
        .ok()
        .filter(|m| m.len() <= 4 * MAX as u64)
        .and_then(|_| fs::read(&path).ok())
        .and_then(|b| serde_json::from_slice::<[String; 2]>(&b).ok())
        .and_then(|lists| validate(&lists).ok().map(|v| (lists, v)));
    let bundled = [
        env!("EASY_VERSION").parse()?,
        env!("PRIVACY_VERSION").parse()?,
    ];
    let mut previous = bundled;
    if let Some((lists, versions)) = cached {
        if versions.iter().zip(bundled).all(|(v, b)| *v >= b) {
            let bytes = if initial && versions != bundled {
                Some(compile(lists)?)
            } else {
                None
            };
            previous = versions;
            let age = SystemTime::now()
                .duration_since(fs::metadata(&path)?.modified()?)
                .unwrap_or(DAY);
            if !force && age < DAY {
                tx.send(Update {
                    bytes,
                    version: versions[0].min(versions[1]),
                    cached: true,
                })?;
                return Ok(());
            }
            if bytes.is_some() {
                tx.send(Update {
                    bytes,
                    version: versions[0].min(versions[1]),
                    cached: true,
                })?;
            }
        }
    }
    let lists = [fetch(LISTS[0].0)?, fetch(LISTS[1].0)?];
    let v = validate(&lists)?;
    if v.iter().zip(previous).any(|(a, b)| *a < b) {
        return Err("outdated lists".into());
    }
    let json = serde_json::to_vec(&lists)?;
    let bytes = if v == previous {
        None
    } else {
        Some(compile(lists)?)
    };
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, json)?;
    fs::rename(tmp, path)?;
    tx.send(Update {
        bytes,
        version: v[0].min(v[1]),
        cached: false,
    })?;
    Ok(())
}
pub struct Manager {
    pub engine: RefCell<adblock::Engine>,
    rx: RefCell<Option<mpsc::Receiver<Update>>>,
    pub status: RefCell<String>,
    next: Cell<Instant>,
    started: Cell<bool>,
}
impl Manager {
    pub fn new() -> Self {
        Self {
            engine: RefCell::new(guard::engine()),
            rx: RefCell::new(None),
            status: RefCell::new(crate::lang::pick("القوائم المدمجة", "Built-in filters").into()),
            next: Cell::new(Instant::now()),
            started: Cell::new(false),
        }
    }
    pub fn poll(&self, dir: &std::path::Path, force: bool) {
        let mut channel = self.rx.borrow_mut();
        if let Some(rx) = channel.as_ref() {
            loop {
                match rx.try_recv() {
                    Ok(data) => {
                        if let Some(bytes) = data.bytes {
                            let mut next = adblock::Engine::default();
                            if next.deserialize(&bytes).is_err() {
                                continue;
                            }
                            self.engine.replace(next);
                        }
                        let label = if data.cached {
                            crate::lang::pick("محفوظة", "Saved")
                        } else {
                            crate::lang::pick("تم التحقق", "Verified")
                        };
                        self.status.replace(format!("{label} • {}", data.version));
                        self.next.set(
                            Instant::now()
                                + if data.cached {
                                    Duration::from_secs(3600)
                                } else {
                                    DAY
                                },
                        );
                    }
                    Err(mpsc::TryRecvError::Empty) => return,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        if self.next.get() <= Instant::now() {
                            self.status.replace(
                                crate::lang::pick(
                                    "تعذر التحديث • الحماية السابقة مفعّلة",
                                    "Update failed • Previous protection active",
                                )
                                .into(),
                            );
                            self.next.set(Instant::now() + Duration::from_secs(3600));
                        }
                        *channel = None;
                        break;
                    }
                }
            }
        }
        if !force && self.next.get() > Instant::now() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        *channel = Some(rx);
        self.next.set(Instant::now());
        self.status
            .replace(crate::lang::pick("جارٍ التحقق من القوائم…", "Checking filters…").into());
        let dir = dir.to_owned();
        let initial = !self.started.replace(true);
        std::thread::spawn(move || {
            let _ = refresh(dir, initial, force, &tx);
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid() {
        assert!(version("<html>error</html>", "EasyList").is_err());
    }
    #[test]
    fn compile_lists() {
        let lists = [
            include_str!("../easylist.txt").to_string(),
            include_str!("../easyprivacy.txt").to_string(),
        ];
        assert!(validate(&lists).is_ok());
        assert!(!compile(lists).unwrap().is_empty());
    }
}
