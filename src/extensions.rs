use super::*;
use std::os::windows::ffi::OsStringExt;
use windows::Win32::UI::Controls::Dialogs::*;

type Extension = ICoreWebView2BrowserExtension;
type Profile = ICoreWebView2Profile7;
pub unsafe fn list(profile: Profile) -> Fallible<Vec<Extension>> {
    let (tx, rx) = mpsc::channel();
    ProfileGetBrowserExtensionsCompletedHandler::wait_for_async_operation(
        Box::new(move |cb| {
            profile
                .GetBrowserExtensions(&cb)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |status, value| {
            status?;
            let _ = tx.send(value);
            Ok(())
        }),
    )?;
    let items = rx.recv()?.ok_or("تعذّر قراءة الإضافات")?;
    let mut count = 0;
    items.Count(&mut count)?;
    let mut out = Vec::new();
    // These are built into WebView2 and must not be managed as user extensions.
    for i in 0..count {
        let item = items.GetValueAtIndex(i)?;
        let mut id = PWSTR::null();
        item.Id(&mut id)?;
        if !matches!(
            take_pwstr(id).as_str(),
            "dgiklkfkllikcanfonkcabmbdfmgleag" | "mhjfbmdgcfjbbpaeojofohoefgiehjai"
        ) {
            out.push(item);
        }
    }
    Ok(out)
}
fn declared_id(data: &serde_json::Value) -> Fallible<Option<String>> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let Some(raw) = data.get("key") else {
        return Ok(None);
    };
    let key = STANDARD.decode(
        raw.as_str()
            .ok_or("Invalid key")?
            .split_whitespace()
            .collect::<String>(),
    )?;
    if key.is_empty() {
        return Err("Invalid key".into());
    }
    let hash = ring::digest::digest(&ring::digest::SHA256, &key);
    Ok(Some(store::extension_id(hash.as_ref())))
}
#[test]
fn checked_manifest() {
    assert!(declared_id(&serde_json::json!({"key":""})).is_err());
    assert!(declared_id(&serde_json::json!({"key":"!"})).is_err());
    assert!(declared_id(&serde_json::json!({})).unwrap().is_none());
    assert!(store::valid_id(
        &declared_id(&serde_json::json!({"key":"YWJj"}))
            .unwrap()
            .unwrap()
    ));
}
pub unsafe fn add(profile: Profile, path: PathBuf) -> Fallible<Extension> {
    let file = path.join("manifest.json");
    if fs::metadata(&file)?.len() > 1024 * 1024 {
        return Err("Invalid manifest".into());
    }
    let data: serde_json::Value = serde_json::from_slice(&fs::read(file)?)?;
    if let Some(id) = declared_id(&data)? {
        if matches!(
            id.as_str(),
            "dgiklkfkllikcanfonkcabmbdfmgleag" | "mhjfbmdgcfjbbpaeojofohoefgiehjai"
        ) {
            return Err("معرّف محجوز للمتصفح".into());
        }
        for installed in list(profile.clone())? {
            let mut p = PWSTR::null();
            installed.Id(&mut p)?;
            if take_pwstr(p) == id {
                return Err("توجد إضافة بهذا المعرّف. لم تُستبدل الإضافة الحالية.".into());
            }
        }
    }
    let (tx, rx) = mpsc::channel();
    let folder = HSTRING::from(path.as_os_str());
    ProfileAddBrowserExtensionCompletedHandler::wait_for_async_operation(
        Box::new(move |cb| {
            profile
                .AddBrowserExtension(&folder, &cb)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |status, value| {
            status?;
            let _ = tx.send(value);
            Ok(())
        }),
    )?;
    Ok(rx.recv()?.ok_or("تعذّر تثبيت الإضافة")?)
}
pub unsafe fn enable(item: Extension, on: bool) -> Fallible<()> {
    BrowserExtensionEnableCompletedHandler::wait_for_async_operation(
        Box::new(move |cb| {
            item.Enable(on, &cb)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(|status| {
            status?;
            Ok(())
        }),
    )?;
    Ok(())
}
pub unsafe fn remove(item: Extension) -> Fallible<()> {
    BrowserExtensionRemoveCompletedHandler::wait_for_async_operation(
        Box::new(move |cb| item.Remove(&cb).map_err(webview2_com::Error::WindowsError)),
        Box::new(|status| {
            status?;
            Ok(())
        }),
    )?;
    Ok(())
}
unsafe fn file_dialog(hwnd: HWND, zip: bool) -> Fallible<Option<PathBuf>> {
    let mut buffer = vec![0u16; 32768];
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: if zip {
            w!("ZIP (*.zip)\0*.zip\0\0")
        } else {
            w!("Chrome extension (manifest.json)\0manifest.json\0\0")
        },
        lpstrFile: PWSTR(buffer.as_mut_ptr()),
        nMaxFile: buffer.len() as u32,
        lpstrTitle: if zip {
            w!("اختر أرشيف الإضافة")
        } else {
            w!("اختر manifest.json من مجلد الإضافة المفكوك")
        },
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
        ..Default::default()
    };
    if !GetOpenFileNameW(&mut dialog).as_bool() {
        return Ok(None);
    }
    let n = buffer.iter().position(|v| *v == 0).ok_or("Invalid path")?;
    let path = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..n]));
    Ok(Some(path))
}
unsafe fn install_zip(b: &Browser, profile: Profile) -> Fallible<bool> {
    let Some(path) = file_dialog(b.hwnd, true)? else {
        return Ok(false);
    };
    if fs::metadata(&path)?.len() > 48 * 1024 * 1024 {
        return Err("حجم الأرشيف أكبر من 48 ميجابايت".into());
    }
    let root = b.folder.join("LocalExtensions");
    fs::create_dir_all(&root)?;
    let stage = tempfile::Builder::new().prefix("local-").tempdir_in(root)?;
    store::extract(&fs::read(&path)?, stage.path())?;
    let mut dir = stage.path().to_owned();
    if !dir.join("manifest.json").is_file() {
        let candidates = fs::read_dir(&dir)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.join("manifest.json").is_file())
            .collect::<Vec<_>>();
        if candidates.len() != 1 {
            return Err("الأرشيف يحتاج ملف manifest.json واضحًا لإضافة واحدة".into());
        }
        dir = candidates[0].clone();
    }
    if !confirm(b.hwnd, &dir.join("manifest.json"), None)? {
        return Ok(false);
    }
    let item = add(profile, dir.clone())?;
    let _ = stage.keep();
    toolbar::remember(b, &item, dir)?;
    Ok(true)
}
unsafe fn pick(hwnd: HWND) -> Fallible<Option<PathBuf>> {
    let Some(path) = file_dialog(hwnd, false)? else {
        return Ok(None);
    };
    if path.file_name() != Some(std::ffi::OsStr::new("manifest.json"))
        || fs::metadata(&path)?.len() > 1024 * 1024
    {
        return Err("اختر ملف manifest.json صالحًا".into());
    }
    if confirm(hwnd, &path, None)? {
        return Ok(Some(path.parent().unwrap().to_owned()));
    }
    Ok(None)
}
pub unsafe fn confirm(hwnd: HWND, path: &std::path::Path, store: Option<&str>) -> Fallible<bool> {
    if fs::metadata(path)?.len() > 1024 * 1024 {
        return Err("ملف تعريف الإضافة كبير جدًا".into());
    }
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
    if manifest["manifest_version"] != 3 {
        return Err("يدعم Breeze إضافات Manifest V3".into());
    }
    let mut access = Vec::new();
    for field in [
        "permissions",
        "host_permissions",
        "optional_permissions",
        "optional_host_permissions",
    ] {
        if let Some(items) = manifest[field].as_array() {
            access.extend(items.iter().filter_map(|v| v.as_str()));
        }
    }
    if let Some(scripts) = manifest["content_scripts"].as_array() {
        for script in scripts {
            if let Some(matches) = script["matches"].as_array() {
                access.extend(matches.iter().filter_map(|v| v.as_str()));
            }
        }
    }
    access.sort_unstable();
    access.dedup();
    let name = manifest["name"].as_str().ok_or("اسم الإضافة غير موجود")?;
    let folder = path.parent().ok_or("Invalid folder")?.to_owned();
    let name = name
        .chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(100)
        .collect::<String>();
    let origin = store
        .map(|id| format!("Chrome Web Store • {id}"))
        .unwrap_or_else(|| folder.display().to_string());
    let mut risks = Vec::new();
    for (capability, explanation) in [
        ("nativeMessaging", "التواصل مع برامج الجهاز"),
        ("cookies", "الوصول إلى ملفات الارتباط ضمن النطاقات المسموحة"),
        ("proxy", "تغيير إعدادات الاتصال"),
        ("debugger", "التحكم بأدوات تصحيح الصفحات"),
        ("history", "الوصول لسجل التصفح"),
        ("clipboardRead", "قراءة الحافظة"),
        ("tabs", "قراءة معلومات التبويبات"),
    ] {
        if access.contains(&capability) {
            risks.push(explanation);
        }
    }
    if access
        .iter()
        .any(|s| matches!(*s, "<all_urls>" | "*://*/*" | "https://*/*" | "http://*/*"))
    {
        risks.push("نطاقات واسعة تشمل مواقع متعددة");
    }
    let notice = if risks.is_empty() {
        String::new()
    } else {
        format!("انتبه إلى الصلاحيات التالية\n{}\n\n", risks.join(" • "))
    };
    let permissions: String = access
        .join(", ")
        .chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .collect();
    let detail = if permissions.len() > 1300 {
        format!(
            "{}…\nراجع بقية النطاقات في صفحة المتجر قبل الموافقة",
            permissions.chars().take(900).collect::<String>()
        )
    } else {
        permissions
    };
    let name = if name == "__MSG_name__" && folder == mdm::extension() {
        "Mister Download Manager".to_string()
    } else {
        name
    };
    let info=format!("{name}\n{origin}\n\n{notice}الأذونات والنطاقات المعلنة، بما فيها الاختيارية\n{detail}\n\nقد تتمكن الإضافة من قراءة وتغيير بيانات المواقع.\nهل تريد التثبيت؟");
    Ok(MessageBoxW(
        Some(hwnd),
        &HSTRING::from(info),
        w!("تثبيت إضافة في Breeze"),
        MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
    ) == IDYES)
}
pub unsafe fn choose(hwnd: HWND, entries: &[String]) -> Fallible<usize> {
    let menu = CreatePopupMenu()?;
    for (i, label) in entries.iter().enumerate() {
        AppendMenuW(
            menu,
            MF_STRING,
            i + 1,
            &HSTRING::from(label.replace('&', "&&")),
        )?;
    }
    let mut bounds = RECT::default();
    GetWindowRect(hwnd, &mut bounds)?;
    let action = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTALIGN,
        bounds.right - 24,
        bounds.top + 124,
        None,
        hwnd,
        None,
    )
    .0;
    DestroyMenu(menu)?;
    Ok(action as usize)
}
pub unsafe fn manage(browser: &Browser) -> Fallible<()> {
    show(browser, false)
}
pub unsafe fn install_mdm(browser: &Browser) -> Fallible<()> {
    show(browser, true)
}
unsafe fn show(browser: &Browser, mdm_install: bool) -> Fallible<()> {
    panel::close();
    let hwnd = browser.hwnd;
    if browser.page().private {
        return Err("افتح تبويبًا عاديًا لإدارة الإضافات".into());
    }
    let mut temporary = Tab {
        page: Rc::new(Page::default()),
        controller: None,
    };
    let controller = if let Some(c) = browser.controller() {
        c
    } else {
        let c = create_controller(&browser.runtime()?.0, hwnd, false)?;
        temporary.controller = Some(c.clone());
        c.SetIsVisible(false)?;
        c
    };
    let profile = controller
        .CoreWebView2()?
        .cast::<ICoreWebView2_13>()?
        .Profile()?
        .cast::<Profile>()?;
    if mdm_install {
        let dir = mdm::extension();
        if !confirm(hwnd, &dir.join("manifest.json"), None)? {
            return Ok(());
        }
        let item = add(profile, dir.clone())?;
        toolbar::remember(browser, &item, dir)?;
        MessageBoxW(
            Some(hwnd),
            w!("تم تحميل إضافة MDM. أعد تحميل الصفحات المفتوحة."),
            w!("Breeze"),
            MB_OK,
        );
        return Ok(());
    }
    let items = list(profile.clone())?;
    let mut labels = vec![
        "فتح متجر كروم".to_owned(),
        "تحميل إضافة من مجلد…".to_owned(),
        "تثبيت إضافة من ملف ZIP…".to_owned(),
    ];
    for item in &items {
        let mut name = PWSTR::null();
        item.Name(&mut name)?;
        let mut enabled = BOOL::default();
        item.IsEnabled(&mut enabled)?;
        labels.push(format!(
            "{}   •   {}",
            if enabled.as_bool() {
                "مفعّلة"
            } else {
                "معطّلة"
            },
            take_pwstr(name)
        ));
    }
    match choose(hwnd, &labels)? {
        0 => return Ok(()),
        1 => {
            browser.open(false, crate::store::HOME)?;
            return Ok(());
        }
        2 => {
            if let Some(folder) = pick(hwnd)? {
                let item = add(profile.clone(), folder.clone())?;
                toolbar::remember(browser, &item, folder)?;
            } else {
                return Ok(());
            }
        }
        3 => {
            if !install_zip(browser, profile.clone())? {
                return Ok(());
            }
        }
        i => {
            panel::close();
            let item = items[i - 4].clone();
            let mut on = BOOL::default();
            item.IsEnabled(&mut on)?;
            match choose(
                hwnd,
                &[
                    if on.as_bool() {
                        "تعطيل".into()
                    } else {
                        "تفعيل".into()
                    },
                    "إزالة الإضافة".into(),
                ],
            )? {
                1 => enable(item, !on.as_bool())?,
                2 if MessageBoxW(
                    Some(hwnd),
                    &HSTRING::from(&labels[i - 1]),
                    w!("إزالة الإضافة؟"),
                    MB_YESNO | MB_DEFBUTTON2,
                ) == IDYES =>
                {
                    remove(item)?
                }
                _ => return Ok(()),
            }
        }
    }
    toolbar::sync(browser, &profile)?;
    MessageBoxW(
        Some(hwnd),
        w!("تم تحديث الإضافات. أعِد تحميل الصفحات المفتوحة لتطبيق التغيير."),
        w!("Breeze"),
        MB_OK,
    );
    Ok(())
}
