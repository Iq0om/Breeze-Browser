use super::*;
use std::io::{Read, Write};

#[test]
#[ignore = "Runs a local test site and two independent WebView2 sessions"]
fn cookie_sessions() -> Fallible<()> {
    let dir = tempfile::tempdir()?;
    let server = std::net::TcpListener::bind("127.0.0.1:0")?;
    let port = server.local_addr()?.port();
    std::thread::spawn(move || {
        for mut stream in server.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = [0; 8192];
            let Ok(n) = stream.read(&mut buf) else {
                continue;
            };
            let req = String::from_utf8_lossy(&buf[..n]);
            let path = req.split_whitespace().nth(1).unwrap_or("/");
            let value = if req.contains("httpOnlyProbe=regular") {
                "regular"
            } else if req.contains("httpOnlyProbe=private") {
                "private"
            } else {
                "empty"
            };
            let mut header = String::new();
            let body=match path{
                "/regular"|"/private"=>{
                    let v=&path[1..];
                    header=format!("Set-Cookie: httpOnlyProbe={v}; Path=/; HttpOnly; Max-Age=3600; SameSite=Lax\r\n");
                    format!(r#"<script>document.cookie="probe={v}; Max-Age=3600; Path=/; SameSite=Lax";localStorage.setItem("probe","{v}");document.title="result:{path}:set"</script>"#)
                },
                "/direct"=>format!(r#"<script>document.title='result:{path}:'+(document.cookie.includes('third=ok')?'shared':'separate')</script>"#),
                "/frame"=>r#"<script>try{document.cookie='third=ok; SameSite=None; Secure; Path=/';parent.postMessage(document.cookie.includes('third=ok')?'allowed':'blocked','*')}catch{parent.postMessage('blocked','*')}</script>"#.to_owned(),
                "/embed"=>format!(r#"<script>onmessage=e=>{{if(e.origin==='http://localhost:{port}')document.title='result:{path}:'+e.data}}</script><iframe src="http://localhost:{port}/frame"></iframe>"#),
                _=>format!(r#"<script>let c=document.cookie;document.title="result:{path}:"+[c.match(/(?:^|; )probe=(\w+)/)?.[1]||"empty",localStorage.getItem("probe")||"empty","{value}",c.includes("httpOnlyProbe")].join(",")</script>"#)
            };
            let _=write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n{header}Cache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body);
        }
    });
    for phase in ["initial", "restart"] {
        let status = std::process::Command::new(std::env::current_exe()?)
            .args([
                "--ignored",
                "--exact",
                "privacy_checks::session_worker",
                "--nocapture",
            ])
            .env("BREEZE_TEST_PROFILE", dir.path())
            .env("BREEZE_TEST_PORT", port.to_string())
            .env("BREEZE_TEST_PHASE", phase)
            .status()?;
        assert!(status.success());
        std::thread::sleep(Duration::from_secs(2));
    }
    Ok(())
}

#[test]
#[ignore = "Only run through cookie_sessions"]
fn session_worker() -> Fallible<()> {
    let Ok(phase) = std::env::var("BREEZE_TEST_PHASE") else {
        return Ok(());
    };
    let port = std::env::var("BREEZE_TEST_PORT")?.parse::<u16>()?;
    let dir = PathBuf::from(std::env::var_os("BREEZE_TEST_PROFILE").unwrap());
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let hwnd = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("Cookie test"),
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
        let b = browser_state(dir, hwnd, create_edit(hwnd)?);
        let visit = |path: &str| -> Fallible<String> {
            let page = b.page();
            page.title.borrow_mut().clear();
            let host = if path == "direct" {
                "localhost"
            } else {
                "127.0.0.1"
            };
            b.visit(&format!("http://{host}:{port}/{path}"))?;
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(12) {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if let Some(v) = page
                    .title
                    .borrow()
                    .strip_prefix(&format!("result:/{path}:"))
                {
                    println!("{phase} private={} {path}: {v}", page.private);
                    return Ok(v.into());
                }
                std::thread::sleep(Duration::from_millis(4));
            }
            Err(format!("timeout {path}").into())
        };
        let empty = "empty,empty,empty,false";
        let normal = "regular,regular,regular,false";
        b.open(false, "")?;
        if phase == "initial" {
            assert_eq!(visit("read")?, empty);
            assert_eq!(visit("regular")?, "set");
        }
        assert_eq!(visit("read")?, normal);
        b.open(true, "")?;
        assert_eq!(visit("read")?, empty);
        if phase == "initial" {
            assert_eq!(visit("private")?, "set");
            assert_eq!(visit("read")?, "private,private,private,false");
            b.close(1)?;
            assert_eq!(visit("back")?, normal);
            b.open(true, "")?;
            assert_eq!(visit("reopened")?, empty);
            b.close(1)?;
            let _ = visit("embed")?;
            let _ = visit("direct")?;
        }
        drop(b);
        DestroyWindow(hwnd)?;
        CoUninitialize();
    }
    Ok(())
}
