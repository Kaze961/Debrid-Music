//! Eingebautes Browserfenster für RuTracker (nur Windows, nutzt Edge WebView2).
//!
//! Läuft als eigener Prozess (`debrid-downloader.exe --rutracker-window <URL>`), weil
//! die Haupt-GUI bereits eine eigene Ereignisschleife hat. Du bestehst darin die
//! Cloudflare-Prüfung selbst und loggst dich ein; danach führt das Hauptprogramm
//! seine Anfragen über dieses Fenster aus (gleiche Sitzung, gleiche Cookies).
//!
//! Protokoll über stdin/stdout (eine JSON-Zeile pro Nachricht):
//!   → {"cmd":"fetch","id":1,"url":"https://…"}   ← {"id":1,"status":200,"body":"<base64>"}
//!   → {"cmd":"show"} / {"cmd":"hide"}

#[cfg(windows)]
pub fn run(base: &str) {
    use std::io::{BufRead, Write};
    use tao::dpi::LogicalSize;
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoopBuilder};
    use tao::window::WindowBuilder;
    use wry::{PageLoadEvent, WebContext, WebViewBuilder};

    enum Ev {
        Fetch(u64, String),
        Show,
        Hide,
        Loaded(String),
        Quit,
    }

    let event_loop = EventLoopBuilder::<Ev>::with_user_event().build();

    // Befehle vom Hauptprogramm lesen
    let proxy = event_loop.create_proxy();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
            let ev = match v["cmd"].as_str() {
                Some("fetch") => Ev::Fetch(v["id"].as_u64().unwrap_or(0), v["url"].as_str().unwrap_or("").to_string()),
                Some("show") => Ev::Show,
                Some("hide") => Ev::Hide,
                _ => continue,
            };
            if proxy.send_event(ev).is_err() {
                return;
            }
        }
        // Hauptprogramm beendet → Fenster schließen
        let _ = proxy.send_event(Ev::Quit);
    });

    let window = WindowBuilder::new()
        .with_title("RuTracker – Anmeldung · Debrid Downloader")
        .with_inner_size(LogicalSize::new(1050.0, 780.0))
        .build(&event_loop)
        .expect("Fenster");

    let data_dir = crate::config::config_dir().join("webview");
    let _ = std::fs::create_dir_all(&data_dir);
    let mut ctx = WebContext::new(Some(data_dir));

    let load_proxy = event_loop.create_proxy();
    let webview = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_url(format!("{base}/forum/index.php"))
        .with_ipc_handler(|req| {
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{}", req.body());
            let _ = out.flush();
        })
        .with_on_page_load_handler(move |e, url| {
            if let PageLoadEvent::Finished = e {
                let _ = load_proxy.send_event(Ev::Loaded(url));
            }
        })
        .build(&window)
        .expect("WebView2 nicht verfügbar");

    let origin = base.trim_end_matches('/').to_string();
    let mut ready = false;
    let mut queue: Vec<(u64, String)> = Vec::new();

    let run_fetch = |wv: &wry::WebView, id: u64, url: &str| {
        let url_js = serde_json::to_string(url).unwrap_or_default();
        let js = format!(
            r#"(async()=>{{const id={id};try{{const r=await fetch({url_js},{{credentials:'include'}});const b=new Uint8Array(await r.arrayBuffer());let s='';for(let i=0;i<b.length;i+=32768){{s+=String.fromCharCode.apply(null,b.subarray(i,i+32768));}}window.ipc.postMessage(JSON.stringify({{id,status:r.status,body:btoa(s)}}));}}catch(e){{window.ipc.postMessage(JSON.stringify({{id,status:0,error:String(e)}}));}}}})();"#
        );
        let _ = wv.evaluate_script(&js);
    };

    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            // Schließen versteckt nur – die Sitzung bleibt erhalten
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => window.set_visible(false),
            Event::UserEvent(Ev::Loaded(url)) => {
                ready = url.starts_with(&origin);
                if ready {
                    for (id, u) in queue.drain(..) {
                        run_fetch(&webview, id, &u);
                    }
                }
            }
            Event::UserEvent(Ev::Fetch(id, url)) => {
                if ready {
                    run_fetch(&webview, id, &url);
                } else {
                    queue.push((id, url));
                }
            }
            Event::UserEvent(Ev::Show) => {
                window.set_visible(true);
                window.set_minimized(false);
                window.set_focus();
            }
            Event::UserEvent(Ev::Hide) => window.set_visible(false),
            Event::UserEvent(Ev::Quit) => *flow = ControlFlow::Exit,
            _ => {}
        }
    });
}

#[cfg(not(windows))]
pub fn run(_base: &str) {
    eprintln!("Das RuTracker-Fenster gibt es nur unter Windows.");
}

/// Einfaches Browserfenster für eine einzelne Seite (Google-Anmeldung).
/// Läuft als `debrid-downloader.exe --web-window <URL> <Titel>`; schließt sich, wenn
/// das Hauptprogramm stdin schließt oder den Prozess beendet.
#[cfg(windows)]
pub fn run_plain(url: &str, title: &str) {
    use std::io::BufRead;
    use tao::dpi::LogicalSize;
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoopBuilder};
    use tao::window::WindowBuilder;
    use wry::{WebContext, WebViewBuilder};

    let event_loop = EventLoopBuilder::<()>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            if line.is_err() {
                break;
            }
        }
        let _ = proxy.send_event(());
    });

    let window = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(LogicalSize::new(520.0, 720.0))
        .build(&event_loop)
        .expect("Fenster");

    // Eigenes Profil, getrennt vom RuTracker-Fenster
    let data_dir = crate::config::config_dir().join("webview-google");
    let _ = std::fs::create_dir_all(&data_dir);
    let mut ctx = WebContext::new(Some(data_dir));
    let _webview = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_url(url)
        .with_user_agent(crate::util::EDGE_USER_AGENT)
        .build(&window)
        .expect("WebView2 nicht verfügbar");

    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } | Event::UserEvent(()) => *flow = ControlFlow::Exit,
            _ => {}
        }
    });
}

#[cfg(not(windows))]
pub fn run_plain(url: &str, _title: &str) {
    let _ = open::that(url);
}
