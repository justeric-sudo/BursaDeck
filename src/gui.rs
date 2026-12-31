use super::*;
use eframe::egui::*;
use std::sync::mpsc;
const MINT: Color32 = Color32::from_rgb(64, 222, 178);
const INK: Color32 = Color32::from_rgb(12, 22, 36);
const HEADER: f32 = 38.;
fn table_metrics(c: &Config) -> (f32, f32, f32) {
    let size = c.text_size as f32;
    let name = (if c.lists.grouped { 302. } else { 166. }) + (size - 15.).max(0.) * 10.;
    let scale = (size / 15.).max(1.) * if c.bold_text { 1.06 } else { 1. };
    let width = name + c.cols.iter().filter(|col| col.visible)
        .map(|col| col.width * scale).sum::<f32>();
    (name, scale, width)
}

fn normal_row(size: f32) -> f32 {
    46. + (size - 15.) * 2.
}

fn row_pitch(height: f32, c: &Config) -> f32 {
    let size = c.text_size as f32;
    match c.row_spacing {
        1 => return size + 14.,
        2 => return normal_row(size),
        3 => return normal_row(size) + 10.,
        _ => {}
    }
    // Reserve room for the floating horizontal scrollbar on narrow screens.
    ((height - HEADER - 14.) / c.stocks.len().max(LIST.len()) as f32).floor()
        .clamp(size + 12., normal_row(size))
}

fn launch_size(c: &Config, available: Vec2) -> Vec2 {
    let size = c.text_size as f32;
    let width = (table_metrics(c).2 + 54.).max(1370.);
    let height = 286. + (size - 15.) * 6. + HEADER + row_pitch(f32::MAX, c) * c.stocks.len().max(4) as f32;
    vec2(width.min(available.x), height.min(available.y))
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Placement {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}
impl Placement {
    fn inside(self, area: Self) -> Self {
        let width = self.width.clamp(1, area.width);
        let height = self.height.clamp(1, area.height);
        Self {
            x: self.x.clamp(area.x, area.x + (area.width - width)),
            y: self.y.clamp(area.y, area.y + (area.height - height)),
            width, height,
        }
    }
}

#[cfg(windows)]
mod window {
    use super::*;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{
        Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONEAREST},
        UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
        Foundation::RECT,
    };
    const FILE: &str = "config/window.json";

    #[derive(Default)]
    pub struct Window {
        hwnd: isize,
        last: Option<Placement>,
    }
    impl Window {
        pub fn open(cc: &eframe::CreationContext<'_>, cfg: &Config) -> Self {
            let Ok(handle) = cc.window_handle() else { return Self::default() };
            let RawWindowHandle::Win32(win) = handle.as_raw() else { return Self::default() };
            let mut window = Self { hwnd: win.hwnd.get(), last: None };
            let saved = std::fs::read(dir().join(FILE)).ok()
                .and_then(|b| serde_json::from_slice::<Placement>(&b).ok())
                .filter(|p| (320..=65536).contains(&p.width) && (240..=65536).contains(&p.height));
            window.place(cfg, saved);
            window
        }
        pub fn capture(&mut self) {
            let h = self.hwnd;
            unsafe {
                if h == 0 || IsWindowVisible(h) == 0 || IsZoomed(h) != 0 || IsIconic(h) != 0 { return; }
                let mut r: RECT = std::mem::zeroed();
                if GetWindowRect(h, &mut r) != 0 && r.right > r.left && r.bottom > r.top {
                    self.last = Some(Placement { x: r.left, y: r.top, width: r.right-r.left, height: r.bottom-r.top });
                }
            }
        }
        pub(super) fn place(&mut self, cfg: &Config, saved: Option<Placement>) {
            let h = self.hwnd;
            if h == 0 { return; }
            unsafe {
                if IsZoomed(h) != 0 { ShowWindow(h, SW_RESTORE); }
                let monitor = if let Some(p) = saved {
                    let rect = RECT { left: p.x, top: p.y, right: p.x.saturating_add(p.width), bottom: p.y.saturating_add(p.height) };
                    MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST)
                } else {
                    MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)
                };
                let mut info: MONITORINFO = std::mem::zeroed();
                info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                let mut outer = std::mem::zeroed();
                let mut client = std::mem::zeroed();
                if GetMonitorInfoW(monitor, &mut info) == 0 || GetWindowRect(h, &mut outer) == 0
                    || GetClientRect(h, &mut client) == 0 { return; }
                let work = info.rcWork;
                let w = work.right - work.left;
                let height = work.bottom - work.top;
                let bx = outer.right - outer.left - client.right;
                let by = outer.bottom - outer.top - client.bottom;
                let scale = GetDpiForWindow(h) as f32 / 96.;
                if scale <= 0. || w <= bx || height <= by { return; }
                let room = vec2((w-bx) as f32, (height-by) as f32) / scale;
                let target = launch_size(cfg, room) * scale;
                let tw = target.x.round() as i32 + bx;
                let th = target.y.round() as i32 + by;
                let mut p = saved.unwrap_or(Placement {
                    x: work.left + (w-tw)/2, y: work.top + (height-th)/2, width: tw, height: th,
                });
                p.width = p.width.max((680. * scale).ceil() as i32 + bx);
                p.height = p.height.max((420. * scale).ceil() as i32 + by);
                let p = p.inside(Placement { x: work.left, y: work.top, width: w, height });
                SetWindowPos(h, 0, p.x, p.y, p.width, p.height, SWP_NOACTIVATE | SWP_NOZORDER);
            }
            self.capture();
        }
    }
    impl Drop for Window {
        fn drop(&mut self) {
            if let Some(p) = self.last {
                if let Ok(data) = serde_json::to_vec(&p) {
                    let _ = crate::engine::write(dir().join(FILE), &data);
                }
            }
        }
    }
}

fn green(light: bool) -> Color32 {
    if light {
        Color32::from_rgb(0, 117, 85)
    } else {
        MINT
    }
}
pub(crate) fn tone(d: f64, light: bool) -> Color32 {
    if d < 0. {
        if light {
            Color32::from_rgb(184, 35, 63)
        } else {
            Color32::from_rgb(255, 122, 143)
        }
    } else if d > 0. {
        green(light)
    } else {
        if light {
            Color32::from_rgb(70, 87, 105)
        } else {
            Color32::from_rgb(169, 187, 208)
        }
    }
}
fn money(v: Option<f64>) -> String {
    v.map(|x| {
        let mut s = format!("{x:.3}");
        if s.ends_with('0') {
            s.pop();
        }
        s
    })
    .unwrap_or("—".into())
}
fn field(q: &Quote, id: usize) -> Option<f64> {
    match id {
        0 => Some(q.price),
        1 => q.delta(),
        2 => q.pct(),
        4 => q.prev,
        5 => q.open,
        6 => q.high,
        7 => q.low,
        8 => q.volume.map(|x| x as f64),
        9 => q.week,
        10 => q.month,
        11 => q.year_high,
        12 => q.year_low,
        13 => Some(q.stamp as f64),
        _ => None,
    }
}
fn display(q: &Quote, id: usize) -> String {
    let v = field(q, id);
    match id {
        1 => format!(
            "{}{}",
            if v.unwrap_or_default() > 0. { "+" } else { "" },
            money(v)
        ),
        2 => v.map(|x| format!("{x:+.2}%")).unwrap_or("—".into()),
        8 => q
            .volume
            .map(|x| {
                let t = x.to_string();
                let mut out = String::new();
                for (i, c) in t.chars().enumerate() {
                    if i > 0 && (t.len() - i) % 3 == 0 {
                        out.push(',')
                    }
                    out.push(c)
                }
                out
            })
            .unwrap_or("—".into()),
        13 => myt(q.stamp).format("%d/%m/%y").to_string(),
        _ => money(v),
    }
}
fn csv(s: &State) -> String {
    let mut out="\u{feff}Code,Name,Price,Change,Change %,Prev close,Open,High,Low,Volume,1W,1M,52W high,52W low,Date,Status\r\n".to_string();
    for x in s.cfg.stocks.iter().filter(|x| s.cfg.lists.includes(&x.code)) {
        let mut name = x.name.replace('"', "\"\"");
        if name.trim_start().starts_with(['=', '+', '-', '@']) {
            name.insert(0, '\'')
        }
        let r = s.rows.get(&x.code);
        let q = r.and_then(|r| r.q.as_deref());
        let values = (0..14)
            .filter(|&k| k != 3)
            .map(|k| {
                q.map(|v| display(v, k).replace(',', ""))
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(",");
        let status = match r {
            Some(r) if !r.error.is_empty() => r.error.as_str(),
            _ if q.is_some_and(|v| v.prior) => "Prior",
            _ if q.is_none() => "Waiting",
            _ => "OK",
        };
        out += &format!("\"{}\",\"{}\",{values},{status}\r\n", x.code, name);
    }
    out
}
fn primary(ui: &mut Ui, c: &Config, s: &str) -> bool {
    ui.add(
        Button::new(
            RichText::new(s)
                .strong()
                .color(if c.light { Color32::WHITE } else { INK }),
        )
        .fill(theme::accent(c))
        .min_size(vec2(90., 30.)),
    )
    .clicked()
}
fn tab(ui: &mut Ui, a: &mut usize, k: usize, label: &str) {
    ui.selectable_value(a, k, RichText::new(label).strong());
}
fn interval_menu(ui: &mut Ui, c: &mut Config, id: &str) {
    ComboBox::from_id_salt(id)
        .width(86.0)
        .height(350.0)
        .selected_text(format!("{} sec", c.seconds))
        .show_ui(ui, |ui| {
            for seconds in INTERVALS {
                ui.selectable_value(&mut c.seconds, seconds, format!("{seconds} sec"));
            }
        })
        .response
        .on_hover_text("Automatic refresh interval during and outside market hours");
}

struct App {
    manager: desk::Manager,
    editor: extras::Editor,
    updates: extras::Updates,
    logo: Option<TextureHandle>,
    diagnostics: diagnostics::Panel,
    state: Shared,
    page: usize,
    selected: String,
    range: usize,
    filter: String,
    query: String,
    name: String,
    edit: String,
    results: Vec<Stock>,
    search: Option<mpsc::Receiver<Result<Vec<Stock>, String>>>,
    sort: usize,
    desc: bool,
    kind: usize,
    target: String,
    confirm: String,
    notice: String,
    resize: Option<(usize, f32)>,
    tray: bool,
    fit_requested: bool,
    #[cfg(windows)]
    window: window::Window,
}
impl App {
    fn new(state: Shared) -> Self {
        Self {
            manager: Default::default(),
            editor: Default::default(),
            updates: Default::default(),
            logo: None,
            diagnostics: Default::default(),
            state,
            page: 0,
            selected: String::new(),
            range: 1,
            filter: String::new(),
            query: String::new(),
            name: String::new(),
            edit: String::new(),
            results: vec![],
            search: None,
            sort: 99,
            desc: false,
            kind: 0,
            target: String::new(),
            confirm: String::new(),
            notice: String::new(),
            resize: None,
            tray: false,
            fit_requested: false,
            #[cfg(windows)]
            window: Default::default(),
        }
    }
    fn frame(&mut self, ctx: &Context) {
        #[cfg(windows)]
        tray::confirm_restore();
        let shared = self.state.clone();
        let mut s = shared.lock().unwrap();
        let old = s.cfg.clone();
        let light = s.cfg.light;
        let mut v = if light {
            Visuals::light()
        } else {
            Visuals::dark()
        };
        v.panel_fill = if light {
            Color32::from_rgb(243, 247, 250)
        } else {
            INK
        };
        v.extreme_bg_color = if light {
            Color32::WHITE
        } else {
            Color32::from_rgb(21, 35, 53)
        };
        v.selection.bg_fill = if light {
            Color32::from_rgb(169, 235, 218)
        } else {
            Color32::from_rgb(28, 83, 84)
        };
        v.override_text_color = Some(if light {
            INK
        } else {
            Color32::from_rgb(220, 231, 245)
        });
        v.widgets.inactive.bg_fill = if light {
            Color32::from_rgb(219, 231, 239)
        } else {
            Color32::from_rgb(37, 54, 76)
        };
        theme::apply(&mut v, &s.cfg);
        let accent = theme::accent(&s.cfg);
        ctx.set_visuals(v);
        typography::apply(ctx, &s.cfg);
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::D)) {
            self.diagnostics.visible = !self.diagnostics.visible;
        }
        if self.diagnostics.visible {
            let limited = s.limited;
            let hide = s.cfg.minimize;
            self.diagnostics.window = ctx.screen_rect().size();
            self.diagnostics.font = s.cfg.font;
            self.diagnostics.text = (s.cfg.text_size, s.cfg.bold_text);
            drop(s);
            self.diagnostics.show(ctx, limited, hide);
            return;
        }
        if !s.cfg.stocks.iter().any(|q| q.code == self.selected) {
            self.selected = s
                .cfg
                .stocks
                .first()
                .map(|q| q.code.clone())
                .unwrap_or_default()
        }
        let t = myt(now());
        let status = market(t, &s.cfg);
        CentralPanel::default().frame(Frame::central_panel(&ctx.style()).inner_margin(18)).show(ctx,|ui|{
ui.spacing_mut().item_spacing=vec2(9.,8.);ui.spacing_mut().button_padding=vec2(11.,7.);
if self.page == 0 && ui.available_height() < 730. {
    ui.spacing_mut().item_spacing.y = 4.;
    ui.spacing_mut().button_padding.y = 4.;
}
let compact=ui.available_width()<1180.;
let mut brand=|ui:&mut Ui|{
let logo=self.logo.get_or_insert_with(||ctx.load_texture("BursaDeck",ColorImage::from_rgba_unmultiplied([128,128],include_bytes!("../assets/BursaDeck.rgba")),TextureOptions::LINEAR));
ui.image((logo.id(),vec2(32.,32.)));
ui.label(RichText::new("BursaDeck").size(24.).strong().color(accent));
ui.add_space(14.);
};
let tabs=|ui:&mut Ui,page:&mut usize|{
for (i,n)in [(0,"Dashboard"),(1,"Details"),(5,"Portfolio"),(2,"Watchlist"),(3,"Alerts"),(4,"Settings")]{tab(ui,page,i,n)}
};
ui.horizontal(|ui|{
brand(ui);
if !compact{tabs(ui,&mut self.page)}

ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
if ui.add(Button::new(RichText::new("Exit").strong().color(if light{Color32::from_rgb(147,29,49)}else{Color32::from_rgb(255,161,171)})).min_size(vec2(60.,30.))).on_hover_text("Quit BursaDeck and stop monitoring").clicked(){ctx.send_viewport_cmd(ViewportCommand::Close);}
if primary(ui,&s.cfg,if s.busy{"Updating…"}else{"Refresh"})&&!s.busy&&!s.limited{s.force=true}
if ui.button(if s.paused{"Resume"}else{"Pause"}).clicked(){s.paused=!s.paused;if !s.paused{s.force=true}}
});});
if compact{ui.horizontal_wrapped(|ui|tabs(ui,&mut self.page));}
ui.separator();
ui.horizontal_wrapped(|ui|{
ui.strong("BURSA MALAYSIA   /   MYR");
ui.colored_label(green(light),format!("Schedule · {status}")).on_hover_text("Estimated using MYT and editable closure dates. Special sessions may differ.");
ui.label(t.format("%d %b %Y   %H:%M:%S MYT").to_string());
interval_menu(ui,&mut s.cfg,"header_interval");
let wait=if old.seconds!=s.cfg.seconds && !s.limited{s.cfg.seconds}else{s.next.saturating_duration_since(Instant::now()).as_secs_f64().ceil() as u64};
ui.label(if s.limited{format!("Rate limited · retry in {wait}s")}else if s.paused{"Paused".into()}else if s.busy{"Updating quotes".into()}else{format!("Refresh in {wait}s")});
if s.last>0{ui.label(format!("Last received {}",myt(s.last).format("%H:%M:%S")));}
ui.label("Yahoo Finance · may be delayed");
});
self.updates.banner(ui);
if !s.disk.is_empty(){ui.colored_label(Color32::from_rgb(230,135,55),&s.disk);}
if !s.message.is_empty(){ui.horizontal(|ui|{ui.strong(&s.message);if ui.small_button("Dismiss").clicked(){s.message.clear()}});}
if !self.notice.is_empty(){ui.horizontal_wrapped(|ui|{ui.label(&self.notice);if ui.small_button("Clear").clicked(){self.notice.clear()}});}
ui.add_space(6.);
match self.page{0=>self.dashboard(ui,&mut s),1=>self.details(ui,&mut s),2=>self.watchlist(ui,&mut s),3=>self.alerts(ui,&mut s),5=>{
ui.heading("Portfolio");
self.picker(ui,&s);
self.editor.show(ui,&mut s,&self.selected);
},_=>self.settings(ui,&mut s)}
});
        if !ctx.wants_keyboard_input() {
            let mut repaint = false;
            ctx.input(|i| {
                if i.modifiers.ctrl && !i.modifiers.alt && !i.modifiers.shift {
                    for (key, page) in [(Key::Num1,0),(Key::Num2,1),(Key::Num3,5),(Key::Num4,2),(Key::Num5,3),(Key::Num6,4)] {
                        if i.key_pressed(key) { self.page = page; repaint = true; }
                    }
                    if i.key_pressed(Key::PageDown) || i.key_pressed(Key::PageUp) {
                        s.cfg.lists.cycle(i.key_pressed(Key::PageUp));
                        self.page = 0;
                        repaint = true;
                    }
                }
                if i.key_pressed(Key::F5) && !s.busy && !s.limited {
                    s.force = true
                }
                if i.key_pressed(Key::Space) {
                    s.paused = !s.paused
                }
                if i.key_pressed(Key::S) {
                    if self.sort == 2 && !self.desc {
                        self.sort = 99
                    } else {
                        self.desc = self.sort != 2;
                        self.sort = 2
                    }
                }
            });
            if repaint { ctx.request_repaint(); }
        }
        if old != s.cfg {
            if old.font != s.cfg.font {
                typography::install_font(ctx, s.cfg.font);
                ctx.request_repaint();
            }
            if old.top != s.cfg.top {
                level(ctx, s.cfg.top)
            }
            if old.seconds != s.cfg.seconds && !s.limited {
                s.next = Instant::now() + Duration::from_secs(s.cfg.seconds);
            }
            #[cfg(windows)]
            tray::HIDE.store(s.cfg.minimize, std::sync::atomic::Ordering::SeqCst);
            s.save();
        }
        ctx.request_repaint_after(Duration::from_secs(1));
    }
    fn dashboard(&mut self, ui: &mut Ui, s: &mut State) {
        s.cfg.lists.bar(ui);
        let mut counts = [0usize; 4];
        for x in s.cfg.stocks.iter().filter(|x| s.cfg.lists.includes(&x.code)) {
            let d = s
                .rows
                .get(&x.code)
                .filter(|r| r.error.is_empty())
                .and_then(|r| r.q.as_ref())
                .filter(|q| !q.prior)
                .and_then(|q| q.delta());
            counts[match d {
                None => 3,
                Some(v) if v > 0. => 0,
                Some(v) if v < 0. => 1,
                _ => 2,
            }] += 1;
        }
        let look = chart::Look::new(&s.cfg);
        let narrow = ui.available_width() < 1050.;
        let tight = ui.available_height() < 640.;
        ui.columns(4, |cols| {
            for (i, u) in cols.iter_mut().enumerate() {
                Frame::new()
                    .fill(u.visuals().extreme_bg_color)
                    .stroke(theme::card_stroke(&s.cfg))
                    .corner_radius(9)
                    .inner_margin(if tight { 5 } else { 14 })
                    .show(u, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let col = tone([1., -1., 0., 0.][i], s.cfg.light);
                            let (dot, _) = ui.allocate_exact_size(vec2(8., 10.), Sense::hover());
                            chart::marker(
                                ui.painter(),
                                Rect::from_center_size(dot.center(), vec2(7., 7.)),
                                col,
                            );
                            ui.label(
                                RichText::new(counts[i].to_string())
                                    .font(s.cfg.font.numbers(true, if tight { 21. } else { 27. }))
                                    .strong()
                                    .color(tone([1., -1., 0., 0.][i], s.cfg.light)),
                            );
                            ui.strong(if narrow {
                                ["Up", "Down", "Flat", "Other"][i]
                            } else {
                                ["Advancing", "Declining", "Unchanged", "Prior / unavailable"][i]
                            });
                        });
                    });
            }
        });
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.heading(format!("Watchlist   {}", counts.iter().sum::<usize>()));
            ui.add(
                TextEdit::singleline(&mut self.filter)
                    .hint_text("Filter name or code")
                    .desired_width(170.),
            );
            if ui.button("+ Add stock").clicked() {
                self.page = 2
            }
            if ui
                .button(format!("Chart · {}", s.cfg.chart.label()))
                .on_hover_text("Cycle the chart style")
                .clicked()
            {
                s.cfg.chart = s.cfg.chart.next();
            }
            if ui.button("Fit to Watchlist").on_hover_text("Resize and center on this monitor").clicked() {
                self.fit_requested = true;
            }
            if ui.button("Columns").clicked() {
                self.page = 4
            }
            if ui.button("Export CSV").clicked() {
                let file = dir().join(format!(
                    "BursaDeck-{}.csv",
                    myt(now()).format("%Y%m%d-%H%M%S")
                ));
                self.notice = match write(file.clone(), csv(s).as_bytes()) {
                    Ok(()) => format!("Saved {}", file.display()),
                    Err(e) => e.to_string(),
                }
            }
            ui.checkbox(&mut s.cfg.lists.grouped, "Group by sector").on_hover_text("Set sectors under Watchlist");
            if self.sort != 99 && ui.button("Reset sort").clicked() {
                self.sort = 99
            }
        });
        let f = self.filter.trim().to_uppercase();
        let mut stocks: Vec<_> = s
            .cfg
            .stocks
            .iter()
            .filter(|x| s.cfg.lists.includes(&x.code))
            .filter(|x| x.name.to_uppercase().contains(&f) || x.code.contains(&f))
            .collect();
        if self.sort != 99 {
            let key = |x: &Stock| {
                s.rows
                    .get(&x.code)
                    .and_then(|r| r.q.as_ref())
                    .and_then(|q| field(q, self.sort))
                    .map(|n| if self.desc { -n } else { n })
                    .unwrap_or(f64::INFINITY)
            };
            stocks.sort_by(|a, b| key(a).total_cmp(&key(b)))
        }
        let sector_color = theme::accent(&s.cfg);
        let lists = &s.cfg.lists;
        if lists.grouped {
            stocks.sort_by(|a,b| lists.sector(&a.code).cmp(lists.sector(&b.code)));
        }
        let avail = ui.available_width();
        let size = s.cfg.text_size as f32;
        let bold = s.cfg.bold_text;
        let font = typography::face(bold, size);
        let number_font = s.cfg.font.numbers(bold, size);
        let (name_width, scale, width) = table_metrics(&s.cfg);
        let row_height = row_pitch(ui.available_height(), &s.cfg);
        let single_line = row_height < size * 2. + 11.;
        let mult = (avail / width).max(1.);
        let mut visible = 0;
        ScrollArea::both()
            .id_salt(("watchlist_grid", lists.active, lists.grouped))
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                ui.spacing_mut().item_spacing = vec2(0., 0.);
                // Reserve the header in the scroll extent, but paint and hit-test it at the viewport top.
                let (slot, _) = ui.allocate_exact_size(vec2(width * mult, HEADER), Sense::hover());
                let head = slot.translate(vec2(0., viewport.top()));
                let pinned = slot.left() + viewport.left();
                let divider = pinned + name_width * mult;
                let view = Rect::from_min_size(pos2(pinned, head.top()), viewport.size())
                    .intersect(ui.clip_rect());
                let mut columns = view;
                columns.min.x = divider;
                ui.set_clip_rect(view);
                let mut body = view;
                body.min.y = head.bottom();
                let text = ui.visuals().text_color();

                let painter = ui.painter().clone();
                painter.rect_filled(head, 0., ui.visuals().panel_fill);
                painter.hline(
                    head.x_range(),
                    head.bottom() - 1.,
                    Stroke::new(1_f32, text.gamma_multiply(0.24)),
                );
                painter.text(
                    pos2(pinned + 10., head.center().y),
                    Align2::LEFT_CENTER,
                    "Stock   /   Code",
                    font.clone(),
                    text,
                );
                if lists.grouped {
                    painter.text(pos2(divider - 122.,head.center().y),Align2::LEFT_CENTER,"Sector",font.clone(),text);
                }
                let painter = painter.with_clip_rect(columns);
                ui.set_clip_rect(columns);
                let mut x = head.left() + name_width * mult;
                for c in s.cfg.cols.iter_mut().filter(|c| c.visible) {
                    let id = c.id;
                    let end = x + c.width * scale * mult;
                    let zone =
                        Rect::from_min_max(pos2(x, head.top()), pos2(end - 6., head.bottom()));
                    let title = format!(
                        "{}{}",
                        HEAD[id],
                        if self.sort == id {
                            if self.desc {
                                " ↓"
                            } else {
                                " ↑"
                            }
                        } else {
                            ""
                        }
                    );
                    painter.with_clip_rect(zone.intersect(ui.clip_rect())).text(
                        zone.right_center() - vec2(4., 0.),
                        Align2::RIGHT_CENTER,
                        title,
                        typography::face(bold, size - 1.),
                        text,
                    );
                    if ui
                        .interact(zone, ui.id().with(("sort", id)), Sense::click())
                        .clicked()
                        && !matches!(id, 3 | 14)
                    {
                        self.desc = self.sort != id || !self.desc;
                        self.sort = id;
                    }
                    let h = ui
                        .interact(
                            Rect::from_center_size(pos2(end - 2., head.center().y), vec2(8., 24.)),
                            ui.id().with(("resize", id)),
                            Sense::click_and_drag(),
                        )
                        .on_hover_cursor(CursorIcon::ResizeHorizontal)
                        .on_hover_text("Drag to resize or double-click to fit");
                    if h.double_clicked() {
                        let measure = |value: String, font: FontId| {
                            painter.layout_no_wrap(value, font, text).size().x
                        };
                        let title_width = measure(format!("{} ↓", HEAD[id]), typography::face(bold, size - 1.));
                        let mut widest = title_width;
                        for stock in &stocks {
                            let value = match id {
                                3 => break,
                                14 => s.cfg.alerts.iter().filter(|a| a.code == stock.code && !a.hit).count().to_string(),
                                _ => s.rows.get(&stock.code).and_then(|r| r.q.as_deref())
                                    .map(|q| display(q, id)).unwrap_or_else(|| "—".into()),
                            };
                            widest = widest.max(measure(value, number_font.clone()));
                        }
                        c.width = if id == 3 { 104. } else { ((widest + 22.) / scale).ceil().clamp(70., 220.) };
                    }
                    painter.vline(
                        end - 2.,
                        head.y_range().shrink(10.),
                        Stroke::new(1_f32, text.gamma_multiply(0.35)),
                    );
                    if h.drag_started() {
                        self.resize = Some((id, c.width))
                    }
                    if h.dragged() {
                        if let Some((_, _base)) = self.resize {
                            c.width = (c.width + h.drag_delta().x / (mult * scale)).clamp(70., 220.)
                        }
                    }
                    x = end;
                }
                // Row interactions are clipped too, so obscured cells cannot capture header clicks.
                ui.set_clip_rect(body);
                let painter = ui.painter().clone();
                let data_clip = body.intersect(columns);
                let data_painter = painter.with_clip_rect(data_clip);
                for (idx, item) in stocks.iter().enumerate() {
                    let (r, resp) =
                        ui.allocate_exact_size(vec2(width * mult, row_height), Sense::click());
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    if r.top() >= body.top() - 0.5 && r.bottom() <= body.bottom() + 0.5 {
                        visible += 1;
                    }
                    let bg = ui.visuals().extreme_bg_color;
                    painter.rect_filled(
                        r.shrink2(vec2(0., 1.)),
                        4.,
                        if resp.hovered() {
                            ui.visuals().selection.bg_fill
                        } else if idx % 2 == 0 {
                            bg
                        } else {
                            bg.gamma_multiply(0.65)
                        },
                    );
                    let mut chart_hover = false;
                    let mut chart_click = false;
                    let row = s.rows.get(&item.code);
                    let q = row.and_then(|v| v.q.as_deref());
                    let error = row.map(|v| v.error.as_str()).unwrap_or("");
                    let tag = if !error.is_empty() {
                        if q.is_some() {
                            "Stale"
                        } else {
                            error
                        }
                    } else if q.is_some_and(|v| v.prior) {
                        "Prior"
                    } else if q.is_none() {
                        "Waiting"
                    } else {
                        ""
                    };
                    let color = if !tag.is_empty() {
                        if s.cfg.light {
                            Color32::from_rgb(144, 84, 8)
                        } else {
                            Color32::from_rgb(222, 145, 49)
                        }
                    } else {
                        tone(q.and_then(Quote::delta).unwrap_or_default(), s.cfg.light)
                    };
                    let origin = pos2(pinned, r.top());
                    chart::marker(
                        &painter,
                        Rect::from_min_size(origin + vec2(0., 7.), vec2(3., row_height - 14.)),
                        color,
                    );
                    let name_end = divider - if lists.grouped { 132. } else { 0. };
                    if lists.grouped {
                        let sector = lists.sector(&item.code);
                        let section = Rect::from_min_max(pos2(name_end,r.top()),pos2(divider,r.bottom()));
                        painter.with_clip_rect(section.intersect(body)).text(
                            pos2(name_end+10.,r.center().y),Align2::LEFT_CENTER,sector,
                            typography::face(false,size - 1.),text);
                        if idx == 0 || lists.sector(&stocks[idx-1].code) != sector {
                            painter.hline(pinned..=body.right(), r.top(), Stroke::new(1_f32, sector_color));
                        }
                    }
                    let first = painter.with_clip_rect(
                        Rect::from_min_size(origin, vec2(name_end - pinned - 4., row_height))
                            .intersect(ui.clip_rect()),
                    );
                    if single_line {
                        let right = name_end - 10.;
                        let (label, tint) = if tag.is_empty() {
                            (item.code.as_str(), text.gamma_multiply(0.85))
                        } else {
                            (tag, color)
                        };
                        let bounds = first.text(pos2(right, r.center().y), Align2::RIGHT_CENTER,
                            label.chars().take(10).collect::<String>(), s.cfg.font.numbers(bold, size - 2.), tint);
                        let mut clip = first.clip_rect();
                        clip.max.x = clip.max.x.min(bounds.left() - 5.);
                        first.with_clip_rect(clip).text(pos2(pinned + 10., r.center().y),
                            Align2::LEFT_CENTER, item.name.as_str(), typography::face(true, size), text);
                    } else {
                        first.text(
                            origin + vec2(10., 2.),
                            Align2::LEFT_TOP,
                            item.name.chars().take(16).collect::<String>(),
                            typography::face(true, size),
                            text,
                        );
                        first.text(
                            origin + vec2(10., size + 5.),
                            Align2::LEFT_TOP,
                            format!("{}   {tag}", item.code),
                            s.cfg.font.numbers(bold, size - 1.),
                            if tag.is_empty() {
                                if s.cfg.light {
                                    Color32::from_rgb(50, 66, 81)
                                } else {
                                    Color32::from_rgb(187, 206, 226)
                                }
                            } else {
                                color
                            },
                        );
                    }
                    let mut x = r.left() + name_width * mult;
                    for c in s.cfg.cols.iter().filter(|c| c.visible) {
                        let cell = Rect::from_min_size(
                            pos2(x, r.top()),
                            vec2(c.width * scale * mult, r.height()),
                        );
                        x = cell.right();
                        if !cell.intersects(data_clip) {
                            continue;
                        }
                        if c.id == 3 {
                            if let Some(v) = q {
                                chart_hover = resp.hover_pos().is_some_and(|pos| {
                                    data_clip.contains(pos) && cell.contains(pos)
                                });
                                chart_click = resp.clicked()
                                    && resp.interact_pointer_pos().is_some_and(|pos| {
                                        data_clip.contains(pos) && cell.contains(pos)
                                    });
                                let plot =
                                    chart::Plot::new(v, v.history.len().saturating_sub(22), look);
                                plot.paint(&data_painter, cell.shrink2(vec2(9., if single_line { 5. } else { 10. })), true);
                            }
                            continue;
                        }
                        let val = if c.id == 14 {
                            s.cfg
                                .alerts
                                .iter()
                                .filter(|a| a.code == item.code && !a.hit)
                                .count()
                                .to_string()
                        } else {
                            q.map(|v| display(v, c.id)).unwrap_or("—".into())
                        };
                        painter.with_clip_rect(cell.intersect(data_clip)).text(
                            cell.right_center() - vec2(10., 0.),
                            Align2::RIGHT_CENTER,
                            val,
                            number_font.clone(),
                            if c.id < 3 { color } else { text },
                        );
                    }
                    if chart_click {
                        s.cfg.chart = s.cfg.chart.next();
                    } else if resp.clicked() {
                        self.selected = item.code.clone();
                        self.page = 1;
                    }
                    let tip = if chart_hover {
                        format!(
                            "{} · Click for {} on all charts",
                            s.cfg.chart.label(),
                            s.cfg.chart.next().label()
                        )
                    } else {
                        format!("{}   {}   {}   Click for history", item.name, item.code, tag)
                    };
                    resp.on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(tip);
                }
                painter.vline(
                    divider - 1.,
                    body.y_range(),
                    Stroke::new(1_f32, text.gamma_multiply(0.12)),
                );
                if stocks.is_empty() {
                    ui.label("No matching stocks. Clear the filter or add a stock.");
                }
            });
        self.diagnostics.rows = Some((visible, stocks.len()));
    }
    fn picker(&mut self, ui: &mut Ui, s: &State) {
        ComboBox::from_id_salt("stock select")
            .selected_text(
                s.cfg
                    .stocks
                    .iter()
                    .find(|x| x.code == self.selected)
                    .map(|x| format!("{}   {}", x.name, x.code))
                    .unwrap_or("Add a stock first".into()),
            )
            .show_ui(ui, |ui| {
                for x in &s.cfg.stocks {
                    ui.selectable_value(
                        &mut self.selected,
                        x.code.clone(),
                        format!("{}   {}", x.name, x.code),
                    );
                }
            });
    }
    fn details(&mut self, ui: &mut Ui, s: &mut State) {
        ui.horizontal_wrapped(|ui| {
            self.picker(ui, s);
            for (i, l) in ["1W", "1M", "3M", "6M", "1Y"].iter().enumerate() {
                ui.selectable_value(&mut self.range, i, *l);
            }
            if ui.button("Set alert").clicked() {
                self.page = 3
            }
        });
        ui.horizontal_wrapped(|ui| {
            s.cfg.chart.select(ui);
            for (j, w) in chart::WINDOWS.into_iter().enumerate() {
                ui.checkbox(
                    &mut s.cfg.averages[j],
                    RichText::new(format!("MA{w}")).color(chart::color(j, s.cfg.light)),
                )
                .on_hover_text(format!(
                    "Average of {w} daily closes, including the selected day"
                ));
            }
            ui.weak("Click graph to switch views");
        });
        let Some(row) = s.rows.get(&self.selected) else {
            ui.label("Waiting for quote");
            return;
        };
        if !row.error.is_empty() {
            ui.label(format!("Latest update unavailable · {}", row.error));
        }
        let Some(q) = row.q.as_deref() else { return };
        let n = q.history.len();
        let start = n.saturating_sub([6, 22, 64, 127, 260][self.range]);
        let pts = &q.history[start..];
        for (j, w) in chart::WINDOWS.into_iter().enumerate() {
            if s.cfg.averages[j] && n < w {
                ui.weak(format!("MA{w} needs {w} closes · {n} available"));
            }
        }
        if pts.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.heading(format!("RM {}", money(Some(q.price))));
            ui.colored_label(
                tone(q.delta().unwrap_or_default(), s.cfg.light),
                format!("{}   {}", display(q, 1), display(q, 2)),
            );
            ui.label(format!(
                "{}   {}",
                myt(q.stamp).format("%d %b %Y"),
                if q.prior { "Prior close" } else { "Daily bar" }
            ));
        });
        let (r, resp) = ui.allocate_exact_size(
            vec2(
                ui.available_width(),
                ui.available_height().clamp(290., 520.) - 100.,
            ),
            Sense::click(),
        );
        let plot = r.shrink2(vec2(66., 28.));
        let p = &ui.painter().clone();
        let text = ui.visuals().text_color();
        p.rect_filled(r, 10., ui.visuals().extreme_bg_color);
        if resp.clicked() {
            s.cfg.chart = s.cfg.chart.next();
        }
        let mut graph = chart::Plot::new(q, start, chart::Look::new(&s.cfg));
        let series = graph.averages(s.cfg.averages);
        let (lo, hi) = (graph.lo, graph.hi);
        for k in 0..5 {
            let f = k as f32 / 4.;
            let y = plot.bottom() - f * plot.height();
            p.hline(
                plot.x_range(),
                y,
                Stroke::new(1_f32, text.gamma_multiply(0.12)),
            );
            p.text(
                pos2(plot.left() - 6., y),
                Align2::RIGHT_CENTER,
                money(Some(lo + (hi - lo) * f as f64)),
                typography::face(s.cfg.bold_text, s.cfg.text_size as f32 - 1.),
                text,
            );
        }
        graph.paint(p, plot, false);
        for (color, values) in series {
            let line: Vec<_> = values
                .into_iter()
                .map(|(i, v)| pos2(graph.x(plot, i), graph.y(plot, v)))
                .collect();
            if line.len() > 1 {
                p.add(Shape::line(line, Stroke::new(1.75_f32, color)));
            } else if let Some(point) = line.first() {
                p.circle_filled(*point, 2., color);
            }
        }
        if graph.mode != s.cfg.chart {
            ui.label("Showing closes until candle data is available.");
        }
        for (x, k) in [(plot.left(), start), (plot.right(), n - 1)] {
            p.text(
                pos2(x, r.bottom() - 4.),
                Align2::CENTER_BOTTOM,
                myt(q.dates[k]).format("%d %b %y").to_string(),
                typography::face(s.cfg.bold_text, s.cfg.text_size as f32 - 1.),
                text,
            );
        }
        if let Some(pos) = resp.hover_pos() {
            let i = graph.nearest(plot, pos.x);
            let x = graph.x(plot, i);
            let y = graph.y(plot, pts[i]);
            p.vline(
                x,
                plot.y_range(),
                Stroke::new(1_f32, text.gamma_multiply(0.55)),
            );
            p.circle_stroke(pos2(x, y), 4., Stroke::new(1.5_f32, text));
            let date = myt(q.dates[start + i]).format("%d %b %Y").to_string();
            let mut label = match (graph.mode, q.candles.get(start + i)) {
                (chart::Mode::Candlesticks, Some(Some([o, h, l]))) => format!(
                    "{date}  ·  RM\nOpen {}    High {}\nLow {}    Close {}",
                    money(Some(*o)),
                    money(Some(*h)),
                    money(Some(*l)),
                    money(Some(pts[i]))
                ),
                _ => format!("{date}   Close RM {}", money(Some(pts[i]))),
            };
            for (j, w) in chart::WINDOWS.into_iter().enumerate() {
                if s.cfg.averages[j] {
                    label.push_str(&format!(
                        "\nMA{w}    {}",
                        money(chart::sma(&q.history, start + i, w))
                    ));
                }
            }
            resp.on_hover_cursor(CursorIcon::Crosshair)
                .on_hover_text_at_pointer(label);
        }
        ui.horizontal_wrapped(|ui| {
            for k in 4..13 {
                ui.group(|ui| {
                    ui.label(HEAD[k]);
                    ui.strong(display(q, k));
                });
            }
        });
        ui.label("Hover over the chart for daily prices. The open falls back to the previous close when unavailable.");
    }
    fn put(&mut self, s: &mut State, mut x: Stock) {
        x.normalize_ranhill();
        if s.cfg
            .stocks
            .iter()
            .any(|v| v.code == x.code && v.code != self.edit)
        {
            self.notice = "That stock is already on your watchlist.".into();
            return;
        }
        if self.edit != x.code && s.cfg.positions.contains_key(&self.edit) {
            self.notice = "Clear this holding in Portfolio before changing its code.".into();
            return;
        }
        if let Some(v) = s.cfg.stocks.iter_mut().find(|v| v.code == self.edit) {
            if v.code != x.code {
                s.cfg.lists.replace(&v.code, Some(&x.code));
                s.cfg.alerts.retain(|a| a.code != v.code);
                s.rows.remove(&v.code);
            }
            *v = x.clone()
        } else {
            s.cfg.lists.add_active(&x.code);
            s.cfg.stocks.push(x.clone())
        }
        self.selected = x.code;
        self.edit.clear();
        self.name.clear();
        self.query.clear();
        self.results.clear();
        s.force = true;
        self.notice = "Watchlist updated".into();
    }
    fn watchlist(&mut self, ui: &mut Ui, s: &mut State) {
        extras::transfer(ui, s, &mut self.notice);
        ui.heading(if self.edit.is_empty() {
            "Add a Bursa stock"
        } else {
            "Edit stock"
        });
        ui.horizontal_wrapped(|ui| {
            let r = ui.add(
                TextEdit::singleline(&mut self.query)
                    .hint_text("Name or code, e.g. 1155")
                    .desired_width(200.),
            );
            if r.changed() {
                self.results.clear();
                self.search = None
            }
            if (ui.button("Search").clicked()
                || r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                && !self.query.trim().is_empty()
            {
                let query = self.query.trim().to_owned();
                let (tx, rx) = mpsc::channel();
                self.search = Some(rx);
                std::thread::spawn(move || {
                    #[cfg(windows)]
                    let result = net::search(&query);
                    #[cfg(not(windows))]
                    let result = Err(query);
                    let _ = tx.send(result);
                });
            }
            ui.add(
                TextEdit::singleline(&mut self.name)
                    .desired_width(160.)
                    .hint_text("Display name"),
            );
            if primary(
                ui,
                &s.cfg,
                if self.edit.is_empty() {
                    "Add code"
                } else {
                    "Save edit"
                },
            ) {
                if let Some(code) = symbol(&self.query) {
                    let name = if self.name.trim().is_empty() {
                        code.trim_end_matches(".KL").into()
                    } else {
                        self.name.trim().into()
                    };
                    self.put(s, Stock { code, name })
                } else {
                    self.notice = "Enter a valid Bursa code or search by name.".into()
                }
            }
            if ui.button("Clear").clicked() {
                self.query.clear();
                self.name.clear();
                self.edit.clear();
                self.results.clear();
                self.search = None
            }
        });
        if !self.edit.is_empty() {
            ui.label("Changing the stock code removes alerts for the old code.");
        }
        if let Some(rx) = &self.search {
            match rx.try_recv() {
                Ok(result) => {
                    self.search = None;
                    self.results.clear();
                    match result {
                        Ok(v) => {
                            self.notice = if v.is_empty() {
                                "No Bursa results. Try the stock code.".into()
                            } else {
                                String::new()
                            };
                            self.results = v
                        }
                        Err(e) => self.notice = e,
                    }
                }
                _ => {
                    ui.spinner();
                }
            }
        }
        ScrollArea::vertical().show(ui, |ui| {
            for x in self.results.clone() {
                if ui.button(format!("+   {}    {}", x.name, x.code)).clicked() {
                    self.put(s, x);
                    break;
                }
            }
            ui.separator();
            ui.heading("Saved stocks");
            self.manager.manage(ui, &mut s.cfg.lists);
            for x in s.cfg.stocks.clone() {
                ui.horizontal_wrapped(|ui| {
                    ui.add_sized([94., 28.], Label::new(&x.code));
                    ui.add_sized([130., 28.], Label::new(&x.name).truncate());
                    s.cfg.lists.membership(ui, &x.code);
                    if ui.button("Edit").clicked() {
                        self.edit = x.code.clone();
                        self.query = x.code.clone();
                        self.name = x.name.clone();
                        self.results.clear();
                    }
                    if ui.button("Chart").clicked() {
                        self.selected = x.code.clone();
                        self.page = 1
                    }
                    if s.cfg.positions.contains_key(&x.code) {
                        ui.weak("Held in Portfolio");
                    } else if self.confirm == x.code {
                        if ui.button("Remove stock and alerts").clicked() {
                            s.cfg.lists.replace(&x.code, None);
                            s.cfg.stocks.retain(|v| v.code != x.code);
                            s.cfg.alerts.retain(|a| a.code != x.code);
                            s.rows.remove(&x.code);
                            self.confirm.clear();
                            if self.edit == x.code {
                                self.edit.clear();
                                self.query.clear();
                                self.name.clear()
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm.clear()
                        }
                    } else if ui.button("Remove").clicked() {
                        self.confirm = x.code.clone()
                    }
                });
            }
            if ui.button("Add missing original stocks").clicked() {
                for x in Config::default().stocks {
                    if !s.cfg.stocks.iter().any(|v| v.code == x.code) {
                        s.cfg.stocks.push(x)
                    }
                }
                s.force = true
            }
        });
    }
    fn alerts(&mut self, ui: &mut Ui, s: &mut State) {
        ui.heading("Price alerts");
        ui.label("One notification per rule. Alerts check fresh quotes dated today while the app is running. Rearm a hit to use it again.");
        if !self.tray {
            ui.label("Windows tray unavailable. Alerts will appear inside the app.");
        }
        ui.horizontal_wrapped(|ui| {
            self.picker(ui, s);
            ComboBox::from_id_salt("rule")
                .selected_text(RULES[self.kind])
                .show_ui(ui, |ui| {
                    for (i, r) in RULES.iter().enumerate() {
                        ui.selectable_value(&mut self.kind, i, *r);
                    }
                });
            ui.add(
                TextEdit::singleline(&mut self.target)
                    .desired_width(110.)
                    .hint_text(if self.kind < 2 { "RM" } else { "Percent" }),
            );
            if self.kind >= 2 {
                for pct in [-5, -3, 3, 5] {
                    if ui.small_button(format!("{pct:+}%")).clicked() {
                        self.kind = if pct < 0 { 3 } else { 2 };
                        self.target = pct.to_string();
                    }
                }
            }
            if primary(ui, &s.cfg, "Add alert") {
                if let Some(v) = self.target.trim().parse::<f64>().ok().filter(|x| {
                    x.is_finite() && (self.kind >= 2 || *x > 0.) && !self.selected.is_empty()
                }) {
                    if s.cfg.alerts.iter().any(|a| {
                        !a.hit && a.kind == self.kind && a.code == self.selected && a.target == v
                    }) {
                        self.notice = "This alert is already armed".into();
                        return;
                    }
                    s.cfg.alerts.push(Alert {
                        code: self.selected.clone(),
                        kind: self.kind,
                        target: v,
                        hit: false,
                    });
                    self.target.clear();
                    self.notice = "Alert armed for the next refresh".into();
                } else {
                    self.notice = "Select a stock and enter a valid threshold.".into()
                }
            }
        });
        ScrollArea::vertical().show(ui, |ui| {
            let mut remove = None;
            for (i, a) in s.cfg.alerts.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(&a.code);
                        ui.label(format!("{}   {}", RULES[a.kind], a.target));
                        if a.hit {
                            ui.label("Triggered");
                            if ui.button("Rearm").clicked() {
                                a.hit = false
                            }
                        } else {
                            ui.colored_label(green(s.cfg.light), "Armed");
                        }
                        if ui.button("Remove").clicked() {
                            remove = Some(i)
                        }
                    });
                });
            }
            if let Some(i) = remove {
                s.cfg.alerts.remove(i);
            }
            ui.separator();
            ui.heading("Alert history");
            ui.weak("Latest 500 triggers, saved locally in Malaysia time");
            if s.cfg.history.is_empty() { ui.label("No recorded triggers yet."); }
            for h in &s.cfg.history {
                ui.label(h);
            }
        });
    }
    fn settings(&mut self, ui: &mut Ui, s: &mut State) {
        let c = &mut s.cfg;
        ScrollArea::vertical().show(ui,|ui|{
ui.heading("Preferences");self.updates.settings(ui,c);theme::picker(ui,c);typography::controls(ui,c);
if self.manager.backup.show(ui,c) {
    self.editor = Default::default();
    self.manager = Default::default();
    self.edit.clear();
    self.confirm.clear();
    self.name.clear();
    self.query.clear();
    self.results.clear();
    self.search = None;
    self.filter.clear();
    self.selected.clear();
    self.target.clear();
    s.rows.retain(|code,_| c.stocks.iter().any(|x| &x.code==code));
    s.message.clear();
    s.force = !s.paused;
    self.notice = "Backup restored. A safety copy is in backups.".into();
}
ui.weak("Ctrl+1–6 opens a page in menu order. Ctrl+Page Up / Page Down switches watchlist tabs.");
ui.horizontal_wrapped(|ui|{
    ui.strong("Row spacing");
    for (i, title) in ["Auto", "Compact", "Standard", "Spacious"].iter().enumerate() {
        ui.selectable_value(&mut c.row_spacing, i as u8, *title);
    }
});
ui.horizontal_wrapped(|ui|{ui.strong("Graph style");c.chart.select(ui);});
ui.separator();
ui.horizontal_wrapped(|ui|{
ui.checkbox(&mut c.top,"Always on top");ui.checkbox(&mut c.minimize,"Minimize to tray");
});
ui.horizontal_wrapped(|ui|{ui.label("Refresh every");interval_menu(ui,c,"settings_interval");ui.weak("Applies throughout the day, including outside trading hours.");});
ui.collapsing("Market holidays · editable MYT dates",|ui|{
ui.label("Full closures, YYYY-MM-DD separated by spaces. Includes estimated 2027 dates. Update for special closures and later years.");
ui.add(TextEdit::multiline(&mut c.holidays).desired_width(f32::INFINITY));});
ui.separator();ui.horizontal(|ui|{ui.heading("Dashboard columns");if ui.button("Reset columns").clicked(){c.cols=Config::default().cols}});
ui.label("Drag a header divider to resize or double-click it to fit the contents. Columns expand to fill available space.");
let mut swap=None;let len=c.cols.len();
for(i,col)in c.cols.iter_mut().enumerate(){ui.push_id(i,|ui|{ui.horizontal(|ui|{
ui.add_sized([135.,24.],Checkbox::new(&mut col.visible,HEAD[col.id]));
ui.add(Slider::new(&mut col.width,70.0..=220.).integer().suffix(" px"));
if ui.add_enabled(i>0,Button::new("Earlier")).clicked(){swap=Some((i,i-1))}
if ui.add_enabled(i+1<len,Button::new("Later")).clicked(){swap=Some((i,i+1))}
});});}if let Some((a,b))=swap{c.cols.swap(a,b)}
if ui.add(Label::new(concat!("BursaDeck ",env!("CARGO_PKG_VERSION"),"   •   Settings, cache and CSV files stay beside the executable.")).sense(Sense::click())).double_clicked(){self.diagnostics.visible=true;}
});
    }
}
fn level(ctx: &Context, top: bool) {
    ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if top {
        WindowLevel::AlwaysOnTop
    } else {
        WindowLevel::Normal
    }))
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.frame(ctx);
        #[cfg(windows)]
        {
            if std::mem::take(&mut self.fit_requested) {
                let cfg = self.state.lock().unwrap().cfg.clone();
                self.window.place(&cfg, None);
                ctx.request_repaint();
            }
            self.window.capture();
        }
    }
}
#[cfg(windows)]
pub fn run() -> eframe::Result {
    let rgba = include_bytes!("../assets/BursaDeck.rgba").to_vec();
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1370., 876.])
            .with_min_inner_size([680., 420.])
            .with_icon(IconData {
                rgba,
                width: 128,
                height: 128,
            }),
        ..Default::default()
    };
    eframe::run_native(
        concat!("BursaDeck ", env!("CARGO_PKG_VERSION"), "  ·  Bursa Malaysia"),
        opts,
        Box::new(|cc| {
            let s = State::load();
            typography::install_font(&cc.egui_ctx, s.cfg.font);
            let window = window::Window::open(cc, &s.cfg);
            level(&cc.egui_ctx, s.cfg.top);
            tray::HIDE.store(s.cfg.minimize, std::sync::atomic::Ordering::SeqCst);
            let state = Arc::new(Mutex::new(s));
            let mut app = App::new(state.clone());
            app.window = window;
            app.tray = tray::install(cc);
            if state.lock().unwrap().cfg.updates {
                app.updates.check(cc.egui_ctx.clone());
            }
            if let Some(gl) = cc.gl.as_ref() {
                use eframe::glow::HasContext;
                let v = gl.version();
                app.diagnostics.gl = Some((v.major as u32, v.minor as u32));
            }
            start(state, cc.egui_ctx.clone());
            Ok(Box::new(app))
        }),
    )
}
#[cfg(test)]
mod ui_tests {
    use super::*;
    fn sample() -> Quote {
        let raw = serde_json::json!({"chart":{"result":[{"meta":{"symbol":"8869.KL","currency":"MYR"},"timestamp":[now()-86400,now()],"indicators":{"quote":[{"open":[1,1],"high":[1.03,1.17],"low":[0.99,0.98],"close":[1,1.12]}]}}]}});
        parse(raw.to_string().as_bytes(), "8869.KL").unwrap()
    }
    #[test]
    fn saved_window_stays_inside_current_monitor() {
        let area = Placement { x: -1600, y: 40, width: 1600, height: 860 };
        let p = Placement { x: 2400, y: -200, width: 2000, height: 700 }.inside(area);
        assert_eq!((p.x, p.y, p.width, p.height), (-1600, 40, 1600, 700));
        let old = Placement { x: -1300, y: 100, width: 1100, height: 620 };
        let saved: Placement = serde_json::from_slice(&serde_json::to_vec(&old).unwrap()).unwrap();
        let p = saved.inside(area);
        assert_eq!((p.x, p.y, p.width, p.height), (-1300, 100, 1100, 620));
    }
    #[test]
    fn dashboard_tabs_and_keyboard() {
        let mut s = State::new();
        s.cfg.lists = serde_json::from_value(serde_json::json!({
            "active":1,"tabs":[{"name":"Power","codes":["5347.KL"]}],
            "grouped":true,"sectors":{"5347.KL":"Utilities"}
        })).unwrap();
        assert!(csv(&s).contains("TENAGA"));
        assert!(!csv(&s).contains("PMETAL"));
        let mut app=App::new(Arc::new(Mutex::new(s)));
        let ctx=Context::default();
        typography::install(&ctx);
        let out=ctx.run(RawInput {
            screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(1374.,876.))),
            ..Default::default()
        }, |ctx| app.frame(ctx));
        assert_eq!(app.diagnostics.rows,Some((1,1)));
        assert!(out.shapes.iter().any(|x| matches!(&x.shape, Shape::Text(t) if t.galley.text()=="Utilities")));
        let modifiers=Modifiers { ctrl:true, command:true, ..Default::default() };
        for (key,page) in [(Key::Num3,5),(Key::PageDown,0)] {
            let _=ctx.run(RawInput {
                modifiers, events:vec![Event::Key { key,physical_key:None,pressed:true,repeat:false,modifiers }],
                ..Default::default()
            }, |ctx| app.frame(ctx));
            assert_eq!(app.page,page);
        }
        assert_eq!(app.state.lock().unwrap().cfg.lists.active,0);
    }
    #[test]
    fn row_spacing_and_fit_respect_watchlist_length() {
        let mut c: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(c.row_spacing, 0);
        let room = vec2(1920., 1400.);
        let original = launch_size(&c, room);
        c.stocks.push(c.stocks[0].clone());
        assert!(launch_size(&c, room).y > original.y);
        for (value, expected) in [(1, 29.), (2, 46.), (3, 56.)] {
            c.row_spacing = value;
            assert_eq!(row_pitch(300., &c), expected);
            let restored: Config = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
            assert_eq!(restored.row_spacing, value);
        }
        assert_eq!(launch_size(&c, vec2(1024., 640.)), vec2(1024., 640.));
    }
    #[test]
    fn default_watchlist_fits_launch_area() {
        for available in [vec2(1904., 990.), vec2(1520., 780.), vec2(1350., 680.), vec2(1264., 640.)] {
            let mut state = State::new();
            state.last = now();
            let size = launch_size(&state.cfg, available);
            assert!(size.x <= available.x && size.y <= available.y);
            let mut app = App::new(Arc::new(Mutex::new(state)));
            let ctx = Context::default();
            typography::install(&ctx);
            let out = ctx.run(RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            }, |ctx| app.frame(ctx));
            assert_eq!(app.diagnostics.rows, Some((LIST.len(), LIST.len())), "{size:?}");
            for (_, name) in LIST {
                assert!(out.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
                    if t.galley.text() == name && t.pos.y >= s.clip_rect.top() - 1.
                    && t.pos.y + t.galley.size().y <= s.clip_rect.bottom() + 1.
                    && t.pos.y + t.galley.size().y <= size.y)),
                    "Stock {name} clipped at {size:?}");
            }
        }
    }

    #[test]
    fn font_preferences() {
        use typography::Typeface::*;
        let mut c: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(c.font, Nunito);
        for font in [Nunito, Inter, Mixed] {
            c.font = font;
            let restored: Config = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
            assert_eq!(restored.font, font);
            let ctx = Context::default();
            typography::install_font(&ctx, font);
            let _ = ctx.run(Default::default(), |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    typography::controls(ui, &mut c);
                    ui.label(RichText::new("+1.67%").font(font.numbers(true, 15.)));
                });
            });
        }
    }

    #[test]
    fn interval_dropdown() {
        let state = State::new();
        let mut app = App::new(Arc::new(Mutex::new(state)));
        let ctx = Context::default();
        typography::install(&ctx);
        let frame = |app: &mut App, events| {
            ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200., 714.))),
                    events,
                    ..Default::default()
                },
                |ctx| app.frame(ctx),
            )
        };
        let pos = |output: &FullOutput, title: &str| {
            output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == title => {
                        Some(t.pos + t.galley.size() / 2.)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {title}"))
        };
        let click = |app: &mut App, point| {
            for pressed in [true, false] {
                let _ = frame(app, vec![Event::PointerMoved(point), Event::PointerButton {
                    pos: point, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE,
                }]);
            }
        };
        let _ = frame(&mut app, vec![]);
        let header = frame(&mut app, vec![]);
        click(&mut app, pos(&header, "30 sec"));
        let _ = frame(&mut app, vec![]);
        let menu = frame(&mut app, vec![]);
        for seconds in INTERVALS {
            pos(&menu, &format!("{seconds} sec"));
        }
        click(&mut app, pos(&menu, "15 sec"));
        assert_eq!(app.state.lock().unwrap().cfg.seconds, 15);
        app.page = 4;
        let settings = frame(&mut app, vec![]);
        assert!(settings.shapes.iter().filter(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text()=="15 sec")).count() >= 2);
    }
    #[test]
    fn pinned_watchlist() {
        let mut state = State::new();
        state.cfg.row_spacing = 2;
        // More than twelve stocks are needed to exercise vertical scrolling.
        for i in 0..6 {
            state.cfg.stocks.push(Stock { code: format!("900{i}.KL"), name: format!("Extra{i}") });
        }
        for stock in &state.cfg.stocks {
            state.rows.insert(
                stock.code.clone(),
                Row {
                    q: Some(Arc::new(sample())),
                    error: String::new(),
                },
            );
        }
        let mut app = App::new(Arc::new(Mutex::new(state)));
        let ctx = Context::default();
        typography::install(&ctx);
        let frame = |app: &mut App, events| {
            ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200., 714.))),
                    events,
                    ..Default::default()
                },
                |ctx| app.frame(ctx),
            )
        };
        let pos = |output: &FullOutput, title: &str| {
            output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == title => {
                        Some(t.pos + t.galley.size() / 2.)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {title}"))
        };
        let pointer = pos2(580., 420.);
        let _ = frame(&mut app, vec![Event::PointerMoved(pointer)]);
        let before = frame(&mut app, vec![]);
        let wheel = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(-65., -19.),
            modifiers: Modifiers::NONE,
        };
        let _ = frame(&mut app, vec![wheel]);
        let mut after = frame(&mut app, vec![]);
        for _ in 0..24 {
            after = frame(&mut app, vec![]);
        }
        let title = "Stock   /   Code";
        let trend = "1M trend";
        assert!(pos(&before, title).distance(pos(&after, title)) < 1.);
        assert!((pos(&before, trend).y - pos(&after, trend).y).abs() < 1.);
        assert!(pos(&before, trend).x - pos(&after, trend).x > 25.);
        assert!((pos(&before, "PMBTECH").x - pos(&after, "PMBTECH").x).abs() < 1.);
        assert!(pos(&before, "PMBTECH").y - pos(&after, "PMBTECH").y > 10.);
        let click = |app: &mut App, p: Pos2| {
            let _ = frame(app, vec![Event::PointerMoved(p)]);
            let button = |pressed| Event::PointerButton {
                pos: p,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            let _ = frame(app, vec![Event::PointerMoved(p), button(true)]);
            let _ = frame(app, vec![button(false)]);
        };
        click(
            &mut app,
            pos2(pos(&after, trend).x, pos(&after, "PMBTECH").y),
        );
        assert_eq!(app.state.lock().unwrap().cfg.chart, chart::Mode::Area);
        click(&mut app, pos(&after, "Open"));
        assert_eq!(app.sort, 5);
        assert_eq!(app.page, 0);
    }
    #[test]
    fn graph_clicks() {
        let mut state = State::new();
        state.rows.insert(
            "8869.KL".into(),
            Row {
                q: Some(Arc::new(sample())),
                error: String::new(),
            },
        );
        let mut app = App::new(Arc::new(Mutex::new(state)));
        let ctx = Context::default();
        typography::install(&ctx);
        let frame = |app: &mut App, events| {
            ctx.run(
                RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1370., 805.))),
                    ..Default::default()
                },
                |ctx| app.frame(ctx),
            )
        };
        let click = |app: &mut App, pos| {
            let ev = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            let _ = frame(app, vec![Event::PointerMoved(pos), ev(true)]);
            let _ = frame(app, vec![ev(false)]);
        };
        let out = frame(&mut app, vec![]);
        let loc = |t: &str| {
            out.shapes
                .iter()
                .find_map(|x| match &x.shape {
                    Shape::Text(s) if s.galley.text() == t => Some(s.pos + s.galley.size() / 2.),
                    _ => None,
                })
                .unwrap()
        };
        let row = loc("PMETAL");
        click(&mut app, pos2(loc("1M trend").x, row.y));
        assert_eq!(app.page, 0);
        assert_eq!(app.state.lock().unwrap().cfg.chart, chart::Mode::Area);
        click(&mut app, row);
        assert_eq!(app.page, 1);
        let _ = frame(&mut app, vec![]);
        for expected in [
            chart::Mode::Candlesticks,
            chart::Mode::Line,
            chart::Mode::Area,
        ] {
            click(&mut app, pos2(620., 390.));
            assert_eq!(app.state.lock().unwrap().cfg.chart, expected);
        }
    }
    #[test]
    fn candle_integrity() {
        let raw = serde_json::json!({"chart":{"result":[{"meta":{"symbol":"8869.KL","currency":"MYR"},"timestamp":[10,20,30,40],"indicators":{"quote":[{"open":[1,2,null,3],"high":[1.2,2.5,5,4],"low":[0.9,1,2,2],"close":[1.15,null,3,2.5]}]}}]}});
        let q = parse(raw.to_string().as_bytes(), "8869.KL").unwrap();
        assert_eq!(q.dates, vec![10, 30, 40]);
        assert_eq!(
            q.candles,
            vec![Some([1., 1.2, 0.9]), None, Some([3., 4., 2.])]
        );
        let mut cfg = Config::default();
        cfg.chart = chart::Mode::Candlesticks;
        let graph = chart::Plot::new(&q, 0, chart::Look::new(&cfg));
        assert_eq!((graph.lo, graph.hi), (0.9, 4.));
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(400., 230.));
        for i in 0..3 {
            assert_eq!(graph.nearest(rect, graph.x(rect, i)), i);
        }
        let mut old = serde_json::to_value(&q).unwrap();
        old.as_object_mut().unwrap().remove("candles");
        let cached: Quote = serde_json::from_value(old).unwrap();
        assert_eq!(
            chart::Plot::new(&cached, 0, chart::Look::new(&cfg)).mode,
            chart::Mode::Line
        );
    }
    #[test]
    fn preferences_for_charts() {
        let c: Config =
            serde_json::from_str(r#"{"bloom":100,"chart":"Area","seconds":45}"#).unwrap();
        assert_eq!(c.chart, chart::Mode::Area);
        let saved = serde_json::to_value(&c).unwrap();
        assert!(saved.get("bloom").is_none());
        let loaded: Config = serde_json::from_value(saved).unwrap();
        assert_eq!((loaded.chart, loaded.seconds), (chart::Mode::Area, 45));
    }
    #[test]
    fn screens() {
        let mut state = State::new();
        state.cfg.positions.insert(
            "8869.KL".into(),
            extras::Position {
                shares: 100,
                average: 1.0,
            },
        );
        state.cfg.averages = [true; 3];
        for stock in &state.cfg.stocks {
            state.rows.insert(
                stock.code.clone(),
                Row {
                    q: Some(Arc::new(sample())),
                    error: String::new(),
                },
            );
        }
        let mut app = App::new(Arc::new(Mutex::new(state)));
        for (palette, light) in [(0, false), (0, true), (6, false), (6, true), (7, true), (8, false), (9, true)] {
            {
                let mut s = app.state.lock().unwrap();
                s.cfg.palette = palette;
                s.cfg.light = light;
            }
            for (width, height, size, bold) in [
                (820., 550., 18, true),
                (1370., 805., 15, false),
                (1024., 768., 16, false),
                (1280., 720., 14, true),
            ] {
                {
                    let mut s = app.state.lock().unwrap();
                    s.cfg.chart = match size {
                        14 => chart::Mode::Area,
                        16 | 18 => chart::Mode::Candlesticks,
                        _ => chart::Mode::Line,
                    };

                    s.cfg.text_size = size;
                    s.cfg.bold_text = bold;
                }
                for page in 0..6 {
                    app.page = page;
                    let ctx = Context::default();
                    typography::install(&ctx);
                    let input = RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, height))),
                        ..Default::default()
                    };
                    let output = ctx.run(input, |ctx| app.frame(ctx));
                    let mut labels = vec![];
                    for shape in &output.shapes {
                        if let Shape::Text(t) = &shape.shape {
                            labels.push(t.galley.text());
                        }
                    }
                    assert!(
                        labels.iter().any(|l| l.contains(
                            [
                                "PMETAL",
                                "RM 1.12",
                                "Saved stocks",
                                "Price alerts",
                                "Preferences",
                                "Portfolio"
                            ][page]
                        )),
                        "{page} {labels:?}"
                    );
                    if page == 4 {
                        for label in ["Dark", "Light", "Pop Art", "Green & Purple"] {
                            assert!(labels.iter().any(|l| l.trim() == label), "Missing {label}");
                        }
                    }
                    assert!(labels.contains(&"Exit"));
                    assert!(!ctx
                        .tessellate(output.shapes, output.pixels_per_point)
                        .is_empty());
                }
            }
        }
    }
    #[test]
    fn exit_closes_window() {
        for light in [false, true] {
            let mut state = State::new();
            state.cfg.palette = 6;
            state.cfg.light = light;
            let mut app = App::new(Arc::new(Mutex::new(state)));
            let ctx = Context::default();
            typography::install(&ctx);
            let mut run = |events| {
                ctx.run(
                    RawInput {
                        events,
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(820., 550.))),
                        ..Default::default()
                    },
                    |ctx| app.frame(ctx),
                )
            };
            let out = run(vec![]);
            let pos = out
                .shapes
                .iter()
                .find_map(|x| match &x.shape {
                    Shape::Text(t) if t.galley.text() == "Exit" => {
                        Some(t.pos + t.galley.size() / 2.)
                    }
                    _ => None,
                })
                .unwrap();
            assert!(pos.x < 820.);
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            run(vec![Event::PointerMoved(pos), button(true)]);
            let out = run(vec![button(false)]);
            assert!(out.viewport_output.values().any(|o| o
                .commands
                .iter()
                .any(|cmd| matches!(cmd, ViewportCommand::Close))));
        }
    }
    #[test]
    fn preferences() {
        let old: Config = serde_json::from_str(r#"{"light":true,"seconds":45}"#).unwrap();
        assert_eq!((old.text_size, old.bold_text), (15, false));
        assert!(old.light && old.palette == 0 && old.seconds == 45);
        for light in [false, true] {
            for palette in 0..theme::NAMES.len() {
                let mut c = old.clone();
                c.light = light;
                c.palette = palette;
                let copy: Config =
                    serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
                assert!(copy == c);
            }
        }
    }
    #[test]
    fn export() {
        let mut s = State::new();
        s.cfg.stocks[0].name = "=EXAMPLE".into();
        assert!(csv(&s).contains("'=EXAMPLE"));
        assert_eq!(csv(&s).lines().count(), LIST.len() + 1);
    }
    #[test]
    fn triggers() {
        let q = sample();
        let mut a = Alert {
            code: "8869.KL".into(),
            kind: 0,
            target: 1.12,
            hit: false,
        };
        assert!(a.matches(&q));
        a.kind = 3;
        a.target = 11.;
        assert!(!a.matches(&q));
        let mut s = State::new();
        s.cfg.alerts.push(Alert { kind: 2, ..a });
        assert_eq!(s.accept("8869.KL", Ok(q.clone())).len(), 1);
        assert!(s.accept("8869.KL", Ok(q)).is_empty());
        let saved: Config = serde_json::from_slice(&serde_json::to_vec(&s.cfg).unwrap()).unwrap();
        assert_eq!(saved.history.len(), 1);
        assert!(saved.history[0].contains("8869.KL"));
        s.accept("8869.KL", Err("HTTP 429".into()));
        assert!(s.limited && s.rows["8869.KL"].q.is_some());
    }
    #[test]
    fn schedule() {
        let c = Config::default();
        for (t, label) in [
            ("2027-01-01T09:00:00Z", "Closed"),
            ("2027-01-04T12:30:00Z", "Lunch break"),
            ("2027-01-04T14:15:00Z", "Pre-open"),
            ("2027-01-04T14:30:00Z", "Open"),
            ("2027-01-04T17:00:00Z", "Closed"),
        ] {
            assert_eq!(market(t.parse().unwrap(), &c), label)
        }
        assert!(serde_json::from_str::<Config>(&serde_json::to_string(&c).unwrap()).unwrap() == c);
    }
    #[test]
    fn lookup() {
        assert_eq!(symbol(" 0245.kl ").unwrap(), "0245.KL");
        assert_eq!(symbol("1155").unwrap(), "1155.KL");
        assert!(symbol("a/b").is_none());
        let hits = search_results(
            br#"{"quotes":[{"symbol":"1155.KL","shortname":"MAYBANK"},{"symbol":"XYZ"}]}"#,
        )
        .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].name, "MAYBANK");
    }
}
#[cfg(test)]
#[test]
fn hidden_shortcut() {
    let mut app = App::new(Arc::new(Mutex::new(State::new())));
    let ctx = Context::default();
    typography::install(&ctx);
    let modifiers = Modifiers {
        ctrl: true,
        command: true,
        shift: true,
        ..Default::default()
    };
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    let run = |app: &mut App, k| {
        ctx.run(
            RawInput {
                events: vec![key(k)],
                modifiers,
                ..Default::default()
            },
            |ctx| app.frame(ctx),
        )
    };
    assert!(!app.diagnostics.visible);
    let _ = run(&mut app, Key::D);
    assert!(app.diagnostics.visible);
    let _ = run(&mut app, Key::Escape);
    assert!(!app.diagnostics.visible);
}
