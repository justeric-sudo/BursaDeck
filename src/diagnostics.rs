// Diagnostic output is built from fixed labels, numeric results and explicit answers.
// Never include user data, raw network responses, paths or arbitrary error messages.
use super::*;
use eframe::egui::*;
use std::{
    io::{self, Write},
    sync::mpsc,
};
#[cfg(windows)]
pub fn build() -> String {
    use windows_sys::{
        Wdk::System::SystemServices::RtlGetVersion,
        Win32::System::SystemInformation::OSVERSIONINFOW,
    };
    unsafe {
        let mut os: OSVERSIONINFOW = std::mem::zeroed();
        os.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as u32;
        if RtlGetVersion(&mut os) == 0 {
            os.dwBuildNumber.to_string()
        } else {
            "unknown".into()
        }
    }
}
#[cfg(not(windows))]
fn build() -> String {
    "test host".into()
}
fn registered() -> bool {
    #[cfg(windows)]
    {
        tray::registered()
    }
    #[cfg(not(windows))]
    {
        false
    }
}
fn restored() -> String {
    #[cfg(windows)]
    {
        tray::summary()
    }
    #[cfg(not(windows))]
    {
        "Unavailable".into()
    }
}
fn probe(folder: &std::path::Path) -> io::Result<()> {
    let f = folder.join(format!(
        ".bursadeck-check-{}-{}.tmp",
        std::process::id(),
        now()
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&f)?;
    let bytes = b"BursaDeck test";
    let written = file.write_all(bytes).and_then(|_| file.flush());
    drop(file);
    let result = written.and_then(|_| fs::read(&f)).and_then(|v| {
        if v == bytes {
            Ok(())
        } else {
            Err(io::Error::other("Mismatch"))
        }
    });
    fs::remove_file(f)?;
    result
}
fn save(folder: &std::path::Path, report: &str) -> io::Result<String> {
    let name = format!("BursaDeck-Test-{}.txt", myt(now()).format("%Y%m%d-%H%M%S"));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(folder.join(&name))?;
    file.write_all(report.as_bytes())?;
    file.flush()?;
    Ok(name)
}
fn code(e: &io::Error) -> String {
    e.raw_os_error()
        .map(|v| format!("OS code {v}"))
        .unwrap_or_else(|| "I/O error".into())
}
#[cfg(any(test, windows))]
fn reason(s: &str) -> String {
    for label in ["HTTP ", "WinHTTP "] {
        if let Some(n) = s.strip_prefix(label).and_then(|x| x.parse::<u32>().ok()) {
            return format!("FAIL ({label}{n})");
        }
    }
    "FAIL (unexpected data)".into()
}
fn check_file<T: serde::de::DeserializeOwned>(p: PathBuf) -> String {
    match fs::read(p) {
        Ok(b) if serde_json::from_slice::<T>(&b).is_ok() => "PASS".into(),
        Ok(_) => "FAIL (invalid JSON or format)".into(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => "SKIP (not created yet)".into(),
        Err(e) => format!("FAIL ({})", code(&e)),
    }
}
fn local() -> String {
    let root = dir();
    let storage = match probe(&root) {
        Ok(()) => "PASS".into(),
        Err(e) => format!("FAIL ({})", code(&e)),
    };
    let config = check_file::<Config>(root.join("config/settings.json"));
    let cache = check_file::<HashMap<String, Quote>>(root.join("cache/prices.json"));
    format!("App folder write/read/delete: {storage}\nSettings file parse: {config}\nPrice cache parse: {cache}")
}
#[cfg(windows)]
fn online(limited: bool) -> String {
    if limited {
        return "Yahoo checks: SKIP (rate limit cooldown)".into();
    }
    let start = Instant::now();
    let q = net::fetch("8869.KL");
    let elapsed = start.elapsed().as_millis();
    let stop = matches!(&q,Err(e) if e=="HTTP 429");
    let quote = match q {
        Ok(q) => format!(
            "PASS ({} daily bars{})",
            q.history.len(),
            if q.prior { ", prior close" } else { "" }
        ),
        Err(e) => reason(&e),
    };
    if stop {
        return format!(
            "WinHTTP quote: {quote} in {elapsed} ms\nYahoo search: SKIP (rate limited)"
        );
    }
    let clock = Instant::now();
    let lookup = match net::search("MAYBANK") {
        Ok(v) if v.iter().any(|x| x.code == "1155.KL") => "PASS".into(),
        Ok(_) => "FAIL (expected listing missing)".into(),
        Err(e) => reason(&e),
    };
    format!(
        "WinHTTP quote: {quote} in {elapsed} ms\nYahoo search: {lookup} in {} ms",
        clock.elapsed().as_millis()
    )
}
#[derive(Default)]
pub struct Panel {
    pub text: (u8, bool),
    pub window: Vec2,
    pub rows: Option<(usize, usize)>,
    pub font: crate::typography::Typeface,
    pub visible: bool,
    pub gl: Option<(u32, u32)>,
    rx: Option<mpsc::Receiver<String>>,
    results: String,
    status: String,
    sent: Option<bool>,
    seen: Option<bool>,
    graphics: Option<bool>,
    tray_answer: Option<bool>,
    portfolio: Option<bool>,
    overlays: Option<bool>,
    last: Option<Instant>,
}
fn answer(v: Option<bool>) -> &'static str {
    match v {
        None => "Not checked",
        Some(true) => "Yes",
        Some(false) => "No",
    }
}
fn question(ui: &mut Ui, label: &str, v: &mut Option<bool>) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        for choice in [Some(true), Some(false), None] {
            ui.selectable_value(v, choice, answer(choice));
        }
    });
}
impl Panel {
    fn start(&mut self, limited: bool, ctx: Context) {
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.last = Some(Instant::now());
        self.status.clear();
        self.results.clear();
        #[cfg(windows)]
        {
            self.sent = Some(tray::test());
            self.seen = None;
        }
        std::thread::spawn(move || {
            let disk = local();
            #[cfg(windows)]
            let network = online(limited);
            #[cfg(not(windows))]
            let network = if limited {
                "SKIP cooldown"
            } else {
                "SKIP test host"
            };
            let _ = tx.send(format!("{disk}\n{network}"));
            ctx.request_repaint();
        });
    }
    fn report(&self, scale: f32) -> String {
        let gl = self
            .gl
            .map(|(a, b)| format!("{a}.{b}"))
            .unwrap_or("unknown".into());
        let results = if self.rx.is_some() {
            "Tests running…"
        } else if self.results.is_empty() {
            "Tests not run"
        } else {
            &self.results
        };
        let rows = self.rows.map(|(n,total)| format!("{n}/{total}")).unwrap_or_else(|| "Not viewed".into());
        let window = self.window * scale;
        let layout = format!("Window: {:.0} x {:.0} px | Last dashboard fully visible rows: {rows}", window.x, window.y);
        format!("BursaDeck {} | Windows x64 | OS build {}\nUI started | OpenGL {gl} | UI scale {:.0}%\n{} {} pt | Bold: {}\n{layout}\nTray registered: {} | Tray restore observed: {}\n{results}\nNotification request accepted: {}\nUser saw test notification: {}\nUser restored from tray: {}\nUser reports normal graphics: {}\nUser verified portfolio totals: {}\nUser verified moving averages: {}",
env!("CARGO_PKG_VERSION"),build(),scale*100.,self.font.label(),self.text.0,answer(Some(self.text.1)),answer(Some(registered())),restored(),answer(self.sent),answer(self.seen),answer(self.tray_answer),answer(self.graphics),answer(self.portfolio),answer(self.overlays))
    }
    pub fn show(&mut self, ctx: &Context, limited: bool, hide: bool) {
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.visible = false;
        }
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(text) => {
                    self.results = text;
                    self.rx = None
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.results = "FAIL (test worker stopped)".into();
                    self.rx = None
                }
                _ => {
                    ctx.request_repaint_after(Duration::from_millis(200));
                }
            }
        }
        let running = self.rx.is_some();
        let ready = !running && !self.results.is_empty();
        let report = self.report(ctx.pixels_per_point());
        CentralPanel::default().frame(Frame::central_panel(&ctx.style()).inner_margin(20)).show(ctx,|ui|{
ui.spacing_mut().item_spacing=vec2(10.,9.);ui.spacing_mut().button_padding=vec2(12.,7.);
ui.horizontal_wrapped(|ui|{
ui.heading("Developer test");
if ui.button("Back to BursaDeck").clicked(){self.visible=false}
});
ui.separator();
ScrollArea::vertical().show(ui,|ui|{
ui.label("Checks storage and saved files, requests two public Yahoo Finance examples and sends a test notification. Your settings and alerts stay unchanged.");
ui.label("Only the report below is copied or saved. Nothing is submitted automatically.");
ui.horizontal_wrapped(|ui|{
let cooldown=self.last.map(|t|15u64.saturating_sub(t.elapsed().as_secs())).unwrap_or(0);
let title=if running{"Testing…".into()}else if cooldown>0{format!("Retry in {cooldown}s")}else{"Run tests".to_owned()};
if ui.add_enabled(!running&&cooldown==0,Button::new(title)).clicked(){self.start(limited,ctx.clone());}
if ui.add_enabled(ready&&self.rx.is_none(),Button::new("Copy report")).clicked(){ctx.copy_text(report.clone());self.status="Copy requested. Paste into chat or save a TXT file.".into();}
if ui.add_enabled(ready&&self.rx.is_none(),Button::new("Save TXT")).clicked(){self.status=match save(&dir(),&report){Ok(name)=>format!("Saved beside the app as {name}"),Err(e)=>format!("Save failed ({}). Try Copy report.",code(&e))}}
if running{ui.spinner();}
});
if !self.status.is_empty(){ui.strong(&self.status);}
if hide&&registered(){ui.horizontal_wrapped(|ui|{
if ui.button("Test tray restore").clicked(){
    self.tray_answer=None;
    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
}
ui.label("Click the BursaDeck icon in the Windows system tray. Clicking a notification is tracked separately.");
});}
else{ui.label("Tray restore test unavailable. Check the tray setting and registration.");}
question(ui,"Does the window look correct?",&mut self.graphics);
question(ui,"Did you restore it from the tray?",&mut self.tray_answer);
ui.add_enabled_ui(self.sent==Some(true),|ui|question(ui,"Did the test notification appear?",&mut self.seen));
question(ui,"Do the portfolio totals match your test holding?",&mut self.portfolio);
question(ui,"Do MA20, MA50 and MA200 display on a full year of data?",&mut self.overlays);
Frame::new().fill(ui.visuals().extreme_bg_color).inner_margin(12).corner_radius(6).show(ui,|ui|{ui.set_width(ui.available_width());ui.monospace(&report);});
});
});
        ctx.request_repaint_after(Duration::from_secs(1));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_errors() {
        assert_eq!(reason("HTTP 429"), "FAIL (HTTP 429)");
        assert_eq!(reason("WinHTTP 12002"), "FAIL (WinHTTP 12002)");
        assert!(!reason("HTTP 404 private-path").contains("private"));
    }
    #[test]
    fn storage() {
        let root = std::env::temp_dir().join(format!("rw-test-{}-{}", std::process::id(), now()));
        fs::create_dir(&root).unwrap();
        let file = root.join("settings.json");
        fs::write(&file, b"invalid private information").unwrap();
        probe(&root).unwrap();
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        let status = check_file::<Config>(file.clone());
        assert!(status.contains("FAIL") && !status.contains("private"));
        let name = save(&root, &status).unwrap();
        assert_eq!(fs::read_to_string(root.join(&name)).unwrap(), status);
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "invalid private information"
        );
        fs::remove_file(file).unwrap();
        fs::remove_file(root.join(name)).unwrap();
        fs::remove_dir(root).unwrap();
    }
    #[test]
    fn report_includes_dashboard_measurements() {
        let panel = Panel { window: vec2(1200., 720.), rows: Some((10, 12)), ..Default::default() };
        let report = panel.report(1.25);
        assert!(report.contains("1500 x 900 px"));
        assert!(report.contains("fully visible rows: 10/12"));
    }
    #[test]
    fn copy_report() {
        let mut panel = Panel {
            visible: true,
            results: "WinHTTP quote: PASS".into(),
            sent: Some(true),
            seen: Some(false),
            ..Default::default()
        };
        let ctx = Context::default();
        let mut run = |events| {
            ctx.run(
                RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(820., 550.))),
                    ..Default::default()
                },
                |ctx| panel.show(ctx, false, true),
            )
        };
        let out = run(vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|x| match &x.shape {
                Shape::Text(t) if t.galley.text() == "Copy report" => {
                    Some(t.pos + t.galley.size() / 2.)
                }
                _ => None,
            })
            .unwrap();
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        run(vec![Event::PointerMoved(pos), button(true)]);
        let out = run(vec![button(false)]);
        assert!(out.platform_output.commands.iter().any(|cmd|matches!(cmd,OutputCommand::CopyText(s) if s.contains("WinHTTP quote: PASS")&&s.contains("User saw test notification: No")&&s.contains("Notification request accepted: Yes"))));
    }
}
