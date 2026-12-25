use super::*;
unsafe fn apply(view: &ICoreWebView2, url: &str, styles: impl IntoIterator<Item = String>) {
    let rules: Vec<_> = styles
        .into_iter()
        .filter(|s| s.len() < 1024 && !s.contains(['{', '}', '@', ';']))
        .take(4000)
        .collect();
    if rules.is_empty() {
        return;
    }
    let Ok(json) = serde_json::to_string(&(url, rules)) else {
        return;
    };
    let js = format!(
        r#"(()=>{{const [url,rules]={json};if(location.href!==url)return;
 let sheet;
 try{{sheet=new CSSStyleSheet();document.adoptedStyleSheets.push(sheet)}}catch{{const s=document.createElement('style');document.documentElement.append(s);sheet=s.sheet}}
 for(const q of rules)try{{sheet.insertRule(q+'{{display:none!important}}')}}catch{{}}
 }})()"#
    );
    let _ = view.ExecuteScript(&HSTRING::from(js), None);
}
pub unsafe fn collect(
    v: &ICoreWebView2,
    rules: &Rc<updates::Manager>,
    p: &Rc<Page>,
    url: &str,
    first: bool,
) {
    if !guard::permitted(url) || p.exempt(url) {
        return;
    }
    if first {
        let resources = rules.engine.borrow().url_cosmetic_resources(url);
        p.generic.set(!resources.generichide);
        apply(v, url, resources.hide_selectors);
    }
    if !p.generic.get() || p.sleeping.get() {
        return;
    }
    let url = url.to_owned();
    let page = Rc::downgrade(p);
    let manager = Rc::downgrade(rules);
    let view = v.clone();
    let _ = v.ExecuteScript(
        &HSTRING::from(include_str!("cosmetic.js")),
        &ExecuteScriptCompletedHandler::create(Box::new(move |status, val| {
            if status.is_err() || val.len() > 400000 || val == "null" {
                return Ok(());
            }
            let (Some(tab), Some(m)) = (page.upgrade(), manager.upgrade()) else {
                return Ok(());
            };
            if tab.exempt(&url) || *tab.url.borrow() != url {
                return Ok(());
            }
            if let Ok((classes, ids)) = serde_json::from_str::<(Vec<String>, Vec<String>)>(&val) {
                let engine = m.engine.borrow();
                let res = engine.url_cosmetic_resources(&url);
                if !res.generichide {
                    let sels = engine.hidden_class_id_selectors(
                        classes.iter().take(1800),
                        ids.iter().take(900),
                        &res.exceptions,
                    );
                    drop(engine);
                    apply(&view, &url, sels);
                }
            }
            Ok(())
        })),
    );
}
#[test]
fn generic_filter() {
    let e = guard::engine();
    let v = e.hidden_class_id_selectors(
        ["adsbygoogle", "ad-banner", "adsbox"],
        ["Ad-Container"],
        &Default::default(),
    );
    assert!(!v.is_empty());
}
