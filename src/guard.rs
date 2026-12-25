use super::*;
use adblock::{request::Request, Engine};

pub fn engine() -> Engine {
    let mut rules = Engine::default();
    rules
        .deserialize(include_bytes!(concat!(env!("OUT_DIR"), "/filters.dat")))
        .expect("embedded lists");
    rules
}
pub fn local_html(raw: &str) -> Option<String> {
    let path = std::path::Path::new(raw);
    if !path.is_absolute()
        || !matches!(path.components().next()?,std::path::Component::Prefix(p) if matches!(p.kind(),std::path::Prefix::Disk(_)))
        || raw[2..].contains(':')
        || !matches!(
            path.extension()?.to_str()?.to_ascii_lowercase().as_str(),
            "html" | "htm"
        )
        || !path.is_file()
    {
        return None;
    }
    Some(url::Url::from_file_path(path).ok()?.into())
}
#[test]
fn html_association() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test file.HTML");
    std::fs::write(&path, b"ok").unwrap();
    let url = local_html(path.to_str().unwrap()).unwrap();
    assert!(url.ends_with("test%20file.HTML"));
    assert!(!permitted(&url));
    for bad in [
        r"\\host\x.html",
        "file:///C:/x.html",
        "relative.htm",
        "https://example.com",
        "C:\\x.exe",
    ] {
        assert!(local_html(bad).is_none())
    }
}
pub fn permitted(uri: &str) -> bool {
    url::Url::parse(uri).is_ok_and(|u| {
        matches!(u.scheme(), "https" | "http")
            && u.has_host()
            && u.username().is_empty()
            && u.password().is_none()
    })
}
pub fn address(input: &str, engine: usize) -> Option<String> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    let value = if s.contains("://")
        || s.to_ascii_lowercase().starts_with("https:")
        || s.to_ascii_lowercase().starts_with("http:")
    {
        s.to_owned()
    } else if !s.contains(char::is_whitespace)
        && (s.contains('.') || s.starts_with("localhost") || s.starts_with("[::1]"))
    {
        format!("https://{s}")
    } else if s.split_once(':').is_some_and(|(prefix, _)| {
        matches!(
            prefix.to_ascii_lowercase().as_str(),
            "javascript" | "data" | "file" | "blob" | "about"
        )
    }) {
        return None;
    } else {
        let mut u = url::Url::parse(match engine {
            1 => "https://search.brave.com/search",
            2 => "https://www.google.com/search",
            _ => "https://duckduckgo.com/",
        })
        .ok()?;
        u.query_pairs_mut().append_pair("q", s);
        u.to_string()
    };
    permitted(&value).then(|| url::Url::parse(&value).unwrap().to_string())
}
fn kind(ctx: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
    match ctx {
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH
        | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST => "xmlhttprequest",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "subdocument",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
        _ => "other",
    }
}
fn ad_break(url: &str) -> bool {
    if !url.contains("/youtubei/v1/") && !url.contains("/get_midroll_info") {
        return false;
    }
    url::Url::parse(url).is_ok_and(|u| {
        matches!(
            u.host_str(),
            Some(
                "www.youtube.com"
                    | "m.youtube.com"
                    | "youtube.com"
                    | "www.youtube-nocookie.com"
                    | "youtubei.googleapis.com"
            )
        ) && matches!(
            u.path().trim_end_matches('/'),
            "/youtubei/v1/player/ad_break"
                | "/youtubei/v1/player/ad_breaks"
                | "/youtubei/v1/feedback/ad_break"
                | "/youtubei/v1/get_midroll_info"
                | "/get_midroll_info"
        )
    })
}
pub fn deny(engine: &Engine, url: &str, site: &str, ty: &str, method: &str) -> bool {
    ad_break(url)
        || Request::new(url, site, ty, method)
            .is_ok_and(|req| engine.check_network_request(&req).should_block())
}
pub unsafe fn prepare(
    view: &ICoreWebView2,
    private: bool,
    exceptions: &[String],
    page: &Page,
) -> Fallible<String> {
    use std::hash::{BuildHasher, RandomState};
    static RANDOM: std::sync::OnceLock<RandomState> = std::sync::OnceLock::new();
    let seed = RANDOM.get_or_init(RandomState::new).hash_one(private) as u32;
    let privacy = include_str!("privacy.js").replace("__BREEZE_SEED__", &seed.to_string());
    // A missing privacy API must never disable player protection.
    let script = format!(
        "try {{ {} }} catch {{}}\ntry {{ {privacy} }} catch {{}}",
        include_str!("youtube.js")
    );
    let video = if !private && mdm::exe().is_file() {
        use ring::rand::{SecureRandom, SystemRandom};
        if page.video_key.get().is_none() {
            let mut bytes = [0u8; 16];
            SystemRandom::new()
                .fill(&mut bytes)
                .map_err(|_| "Random source unavailable")?;
            let _ = page
                .video_key
                .set(format!("{:032x}", u128::from_le_bytes(bytes)));
        }
        include_str!("video.js")
            .replace(
                "تحميل الفيديو",
                lang::pick("تحميل الفيديو", "Download video"),
            )
            .replace("__VIDEO_KEY__", page.video_key.get().unwrap())
    } else {
        String::new()
    };
    let exceptions = serde_json::to_string(exceptions)?;
    let script = format!(
        "try {{ {} }} catch {{}}\ntry {{ {video} }} catch {{}}\nif (!{exceptions}.includes(location.origin)) {{\n{script}\n}}",
        include_str!("activity.js")
    );
    let (tx, rx) = mpsc::channel();
    let v = view.clone();
    AddScriptToExecuteOnDocumentCreatedCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            v.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(script), &handler)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |status, id| {
            status?;
            let _ = tx.send(id);
            Ok(())
        }),
    )?;
    Ok(rx.recv()?)
}
fn permission_origin(request: &str, top: &str) -> bool {
    permitted(request)
        && permitted(top)
        && request.starts_with("https://")
        && url::Url::parse(request)
            .is_ok_and(|a| url::Url::parse(top).is_ok_and(|b| a.origin() == b.origin()))
}
#[test]
fn origin_checks() {
    assert!(permission_origin(
        "https://example.org",
        "https://example.org/path"
    ));
    for req in [
        "https://other.org",
        "https://example.org:8443",
        "http://example.org",
        "https://user@example.org",
    ] {
        assert!(!permission_origin(req, "https://example.org"));
    }
}
pub unsafe fn secure(
    view: &ICoreWebView2,
    env: ICoreWebView2Environment,
    tab: Rc<Page>,
    rules: Rc<updates::Manager>,
    hwnd: HWND,
) -> Result<()> {
    let settings = view.Settings()?;
    settings.SetAreHostObjectsAllowed(false)?;
    settings.SetIsWebMessageEnabled(false)?;
    settings.SetAreDevToolsEnabled(false)?;
    settings
        .cast::<ICoreWebView2Settings8>()?
        .SetIsReputationCheckingRequired(true)?;
    let profile = view.cast::<ICoreWebView2_13>()?.Profile()?;

    profile
        .cast::<ICoreWebView2Profile3>()?
        .SetPreferredTrackingPreventionLevel(COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT)?;
    let mut token = 0;
    view.cast::<ICoreWebView2_14>()?
        .add_ServerCertificateErrorDetected(
            &ServerCertificateErrorDetectedEventHandler::create(Box::new(|_, a| {
                if let Some(a) = a {
                    a.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
    view.cast::<ICoreWebView2_18>()?
        .add_LaunchingExternalUriScheme(
            &LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, a| {
                if let Some(a) = a {
                    a.SetCancel(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
    let requester = tab.clone();
    view.add_PermissionRequested(
        &PermissionRequestedEventHandler::create(Box::new(move |sender, a| {
            if let Some(a) = a {
                let mut user = BOOL::default();
                a.IsUserInitiated(&mut user)?;
                let mut uri = PWSTR::null();
                a.Uri(&mut uri)?;
                let origin = take_pwstr(uri);
                let mut top = PWSTR::null();
                let allowed = sender.is_some_and(|v| v.Source(&mut top).is_ok())
                    && permission_origin(&origin, &take_pwstr(top));
                if !requester.active.get() || !user.as_bool() || !allowed {
                    a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                }
                a.cast::<ICoreWebView2PermissionRequestedEventArgs3>()?
                    .SetSavesInProfile(false)?;
            }
            Ok(())
        })),
        &mut token,
    )?;
    let other = tab.clone();
    view.add_NewWindowRequested(
        &NewWindowRequestedEventHandler::create(Box::new(move |_, a| {
            if let Some(a) = a {
                a.SetHandled(true)?;
                let mut user = BOOL::default();
                a.IsUserInitiated(&mut user)?;
                let mut p = PWSTR::null();
                a.Uri(&mut p)?;
                let u = take_pwstr(p);
                if u.starts_with(mdm::VIDEO_PREFIX) {
                    if user.as_bool()
                        && other.active.get()
                        && !other.private
                        && mdm::exe().is_file()
                    {
                        if let Some(address) = other
                            .video_key
                            .get()
                            .and_then(|key| mdm::verified_video(&u, key))
                        {
                            queue(hwnd, Action::Video(address));
                        }
                    }
                    return Ok(());
                }
                if user.as_bool() && permitted(&u) {
                    queue(hwnd, Action::Open(u, other.private));
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    let current = tab.clone();
    view.add_NavigationStarting(
        &NavigationStartingEventHandler::create(Box::new(move |_, a| {
            if let Some(a) = a {
                let mut ptr = PWSTR::null();
                a.Uri(&mut ptr)?;
                let url = take_pwstr(ptr);
                if !permitted(&url)
                    && current.local_html.borrow_mut().take().as_deref() != Some(&url)
                {
                    a.SetCancel(true)?;
                    current.loading.set(false);
                    redraw(hwnd);
                } else {
                    current.safe_get.set(false);
                    current.releasable.set(false);
                    current.pending.replace(url);
                    current.loading.set(true);
                    redraw(hwnd);
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    let current = tab.clone();
    let engine = rules.clone();
    view.cast::<ICoreWebView2_22>()?
        .AddWebResourceRequestedFilterWithRequestSourceKinds(
            w!("*"),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
            COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
        )?;
    view.add_WebResourceRequested(
        &WebResourceRequestedEventHandler::create(Box::new(move |_, a| {
            let Some(a) = a else { return Ok(()) };
            let req = a.Request()?;
            let mut ptr = PWSTR::null();
            req.Uri(&mut ptr)?;
            let url = take_pwstr(ptr);
            let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL;
            a.ResourceContext(&mut ctx)?;
            if !url.starts_with("https://")
                && !url.starts_with("http://")
                && !url.starts_with("wss://")
                && !url.starts_with("ws://")
            {
                return Ok(());
            }
            let site = current.pending.borrow();
            if current.exempt(&site) {
                return Ok(());
            }
            if url.starts_with("https://") {
                let headers = req.Headers()?;
                for hint in [
                    w!("Sec-CH-UA-WoW64"),
                    w!("Sec-CH-UA-Form-Factors"),
                    w!("Sec-CH-UA-Arch"),
                    w!("Sec-CH-UA-Bitness"),
                    w!("Sec-CH-UA-Model"),
                    w!("Sec-CH-UA-Platform-Version"),
                    w!("Sec-CH-UA-Full-Version"),
                    w!("Sec-CH-UA-Full-Version-List"),
                    w!("Device-Memory"),
                    w!("Sec-CH-Device-Memory"),
                ] {
                    let _ = headers.RemoveHeader(hint);
                }
                if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
                    let _ = headers.SetHeader(w!("Sec-GPC"), w!("1"));
                }
            }
            if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT && site.as_str() == url {
                req.Method(&mut ptr)?;
                current
                    .safe_get
                    .set(take_pwstr(ptr).eq_ignore_ascii_case("GET"));
                return Ok(());
            }
            req.Method(&mut ptr)?;
            let method = take_pwstr(ptr);
            let verb = match method.as_str() {
                "GET" => "get",
                "POST" => "post",
                "HEAD" => "head",
                _ => &method.to_ascii_lowercase(),
            };
            if deny(&engine.engine.borrow(), &url, &site, kind(ctx), verb) {
                a.SetResponse(&env.CreateWebResourceResponse(
                    None,
                    403,
                    w!("Blocked"),
                    w!("Cache-Control: no-store"),
                )?)?;
                current.blocked.set(current.blocked.get() + 1);
                if current.active.get() {
                    redraw(hwnd);
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    view.add_NavigationCompleted(
        &NavigationCompletedEventHandler::create(Box::new(move |v, a| {
            tab.loading.set(false);
            redraw(hwnd);
            let (Some(v), Some(a)) = (v, a) else {
                return Ok(());
            };
            let mut success = BOOL::default();
            a.IsSuccess(&mut success)?;
            let mut ptr = PWSTR::null();
            v.Source(&mut ptr)?;
            let url = take_pwstr(ptr);
            tab.pending.replace(url.clone());
            if !success.as_bool() || !permitted(&url) {
                return Ok(());
            }
            if !tab.private {
                queue(hwnd, Action::Record(url.clone()));
            }
            if tab.exempt(&url) {
                return Ok(());
            }
            cosmetic::collect(&v, &rules, &tab, &url, true);
            Ok(())
        })),
        &mut token,
    )?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_navigation() {
        for u in [
            "file:///C:/x",
            "javascript:alert(1)",
            "https://example.org@evil.test",
            "data:text/html,test",
        ] {
            assert!(address(u, 0).is_none(), "{u}")
        }
        assert_eq!(address("example.org", 0).unwrap(), "https://example.org/");
        assert!(address("بحث عربي", 0).unwrap().contains("duckduckgo.com"));
        assert!(address("بحث عربي", 1)
            .unwrap()
            .starts_with("https://search.brave.com/search?q="));
        assert_eq!(address("example.org", 2).unwrap(), "https://example.org/");
    }
    #[test]
    fn midroll() {
        assert!(ad_break(
            "https://www.youtube.com/youtubei/v1/player/ad_break?x=1"
        ));
        assert!(ad_break(
            "https://youtubei.googleapis.com/youtubei/v1/get_midroll_info"
        ));
        assert!(!ad_break("https://www.youtube.com/youtubei/v1/player"));
        assert!(!ad_break("https://video.example.org/get_midroll_info"));
    }
    #[test]
    fn networks() {
        let rules = engine();
        for u in [
            "https://securepubads.g.doubleclick.net/tag/js/gpt.js",
            "https://www.google-analytics.com/analytics.js",
        ] {
            assert!(
                deny(&rules, u, "https://example.org/", "script", "get"),
                "{u}"
            );
        }
        assert!(!deny(
            &rules,
            "https://example.org/app.js",
            "https://example.org/",
            "script",
            "get"
        ));
    }
}
