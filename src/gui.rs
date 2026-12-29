use super::*;
use eframe::egui::*;
use std::sync::mpsc;
const MINT: Color32 = Color32::from_rgb(64, 222, 178);
const INK: Color32 = Color32::from_rgb(12, 22, 36);
fn green(light: bool) -> Color32 {
    if light {
        Color32::from_rgb(0, 117, 85)
    } else {
        MINT
    }
}
fn tone(d: f64, light: bool) -> Color32 {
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
    for x in &s.cfg.stocks {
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
fn spark(ui: &Ui, r: Rect, points: &[f64], light: bool) {
    if points.len() < 2 {
        return;
    }
    let lo = points.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = points.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let p: Vec<_> = points
        .iter()
        .enumerate()
        .map(|(i, y)| {
            pos2(
                r.left() + r.width() * i as f32 / (points.len() - 1) as f32,
                if hi == lo {
                    r.center().y
                } else {
                    r.bottom() - r.height() * ((y - lo) / (hi - lo)) as f32
                },
            )
        })
        .collect();
    ui.painter().add(Shape::line(
        p,
        Stroke::new(1.8, tone(points.last().unwrap() - points[0], light)),
    ));
}
fn primary(ui: &mut Ui, c: &Config, s: &str) -> bool {
    ui.add(
        Button::new(
            RichText::new(s)
                .strong()
                .color(if c.light { Color32::WHITE } else { INK }),
        )
        .fill(theme::colors(c)[2])
        .min_size(vec2(90., 30.)),
    )
    .clicked()
}
fn tab(ui: &mut Ui, a: &mut usize, k: usize, label: &str) {
    ui.selectable_value(a, k, RichText::new(label).strong());
}
struct App {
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
}
impl App {
    fn new(state: Shared) -> Self {
        Self {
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
        }
    }
    fn frame(&mut self, ctx: &Context) {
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
        let accent = theme::colors(&s.cfg)[2];
        ctx.set_visuals(v);
        typography::apply(ctx, &s.cfg);
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::D)) {
            self.diagnostics.visible = !self.diagnostics.visible;
        }
        if self.diagnostics.visible {
            let limited = s.limited;
            let hide = s.cfg.minimize;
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
let compact=ui.available_width()<1020.;
if s.cfg.style>0{theme::header(ui,&s.cfg);}
let mut brand=|ui:&mut Ui|{
let logo=self.logo.get_or_insert_with(||ctx.load_texture("ReelWatch",ColorImage::from_rgba_unmultiplied([128,128],include_bytes!("../assets/ReelWatch.rgba")),TextureOptions::LINEAR));
ui.image((logo.id(),vec2(32.,32.)));
ui.label(RichText::new("ReelWatch").size(24.).strong().color(accent));
ui.add_space(14.);
};
let tabs=|ui:&mut Ui,page:&mut usize|{
for (i,n)in ["Dashboard","Details","Watchlist","Alerts","Settings"].iter().enumerate(){tab(ui,page,i,n)}
};
ui.horizontal(|ui|{
if s.cfg.style==0{brand(ui);}
if !compact{tabs(ui,&mut self.page)}

ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
if ui.add(Button::new(RichText::new("Exit").strong().color(if light{Color32::from_rgb(147,29,49)}else{Color32::from_rgb(255,161,171)})).min_size(vec2(60.,30.))).on_hover_text("Quit ReelWatch and stop monitoring").clicked(){ctx.send_viewport_cmd(ViewportCommand::Close);}
if primary(ui,&s.cfg,if s.busy{"Updating…"}else{"Refresh"})&&!s.busy&&!s.limited{s.force=true}
if ui.button(if s.paused{"Resume"}else{"Pause"}).clicked(){s.paused=!s.paused;if !s.paused{s.force=true}}
});});
if compact{ui.horizontal(|ui|tabs(ui,&mut self.page));}
ui.separator();
ui.horizontal_wrapped(|ui|{
ui.strong("BURSA MALAYSIA   /   MYR");
ui.colored_label(green(light),format!("Schedule · {status}")).on_hover_text("Estimated using MYT and editable closure dates. Special sessions may differ.");
ui.label(t.format("%d %b %Y   %H:%M:%S MYT").to_string());
let wait=s.next.saturating_duration_since(Instant::now()).as_secs()+1;
ui.label(if s.limited{format!("Rate limited · retry in {wait}s")}else if s.paused{"Paused".into()}else if s.busy{"Updating quotes".into()}else{format!("Refresh in {wait}s")});
if s.last>0{ui.label(format!("Last received {}",myt(s.last).format("%H:%M:%S")));}
ui.label("Yahoo Finance · may be delayed");
});
if !s.disk.is_empty(){ui.colored_label(Color32::from_rgb(230,135,55),&s.disk);}
if !s.message.is_empty(){ui.horizontal(|ui|{ui.strong(&s.message);if ui.small_button("Dismiss").clicked(){s.message.clear()}});}
if !self.notice.is_empty(){ui.horizontal_wrapped(|ui|{ui.label(&self.notice);if ui.small_button("Clear").clicked(){self.notice.clear()}});}
ui.add_space(6.);
match self.page{0=>self.dashboard(ui,&mut s),1=>self.details(ui,&s),2=>self.watchlist(ui,&mut s),3=>self.alerts(ui,&mut s),_=>self.settings(ui,&mut s)}
});
        if old != s.cfg {
            if old.top != s.cfg.top {
                level(ctx, s.cfg.top)
            }
            if old.seconds != s.cfg.seconds || old.slow != s.cfg.slow {
                s.force = !s.paused
            }
            #[cfg(windows)]
            tray::HIDE.store(s.cfg.minimize, std::sync::atomic::Ordering::SeqCst);
            s.save();
        }
        if !ctx.wants_keyboard_input() {
            ctx.input(|i| {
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
        }
        ctx.request_repaint_after(Duration::from_secs(1));
    }
    fn dashboard(&mut self, ui: &mut Ui, s: &mut State) {
        let mut counts = [0; 4];
        for x in &s.cfg.stocks {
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
        let narrow = ui.available_width() < 1050.;
        ui.columns(4, |cols| {
            for (i, u) in cols.iter_mut().enumerate() {
                Frame::new()
                    .fill(u.visuals().extreme_bg_color)
                    .stroke(if s.cfg.style == 0 {
                        Stroke::NONE
                    } else {
                        Stroke::new(1., theme::colors(&s.cfg)[3])
                    })
                    .corner_radius(if s.cfg.style == 1 { 0 } else { 9 })
                    .inner_margin(14)
                    .show(u, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(counts[i].to_string())
                                    .size(27.)
                                    .strong()
                                    .color(tone([1., -1., 0., 0.][i], s.cfg.light)),
                            );
                            ui.strong(if narrow {
                                ["Up", "Down", "Flat", "Prior / N/A"][i]
                            } else {
                                ["Advancing", "Declining", "Unchanged", "Prior / unavailable"][i]
                            });
                        });
                    });
            }
        });
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.heading(format!("Watchlist   {}", s.cfg.stocks.len()));
            ui.add(
                TextEdit::singleline(&mut self.filter)
                    .hint_text("Filter name or code")
                    .desired_width(170.),
            );
            if ui.button("+ Add stock").clicked() {
                self.page = 2
            }
            if ui.button("Columns").clicked() {
                self.page = 4
            }
            if ui.button("Export CSV").clicked() {
                let file = dir().join(format!(
                    "ReelWatch-{}.csv",
                    myt(now()).format("%Y%m%d-%H%M%S")
                ));
                self.notice = match write(file.clone(), csv(s).as_bytes()) {
                    Ok(()) => format!("Saved {}", file.display()),
                    Err(e) => e.to_string(),
                }
            }
            if self.sort != 99 && ui.button("Reset sort").clicked() {
                self.sort = 99
            }
        });
        let f = self.filter.trim().to_uppercase();
        let mut stocks: Vec<_> = s
            .cfg
            .stocks
            .iter()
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
        let avail = ui.available_width();
        let size = s.cfg.text_size as f32;
        let bold = s.cfg.bold_text;
        let font = typography::face(bold, size);
        let name_width = 166. + (size - 15.).max(0.) * 10.;
        let row_height = 46. + (size - 15.) * 2.;
        let scale = (size / 15.).max(1.) * if bold { 1.06 } else { 1. };
        let width = name_width
            + s.cfg
                .cols
                .iter()
                .filter(|c| c.visible)
                .map(|c| c.width * scale)
                .sum::<f32>();
        let mult = (avail / width).max(1.);
        ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0., 0.);
                let (head, _) = ui.allocate_exact_size(vec2(width * mult, 36.), Sense::hover());
                let text = ui.visuals().text_color();

                let painter = ui.painter().clone();
                painter.text(
                    head.left_center() + vec2(9., 0.),
                    Align2::LEFT_CENTER,
                    "Stock   /   Code",
                    font.clone(),
                    text,
                );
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
                            Sense::drag(),
                        )
                        .on_hover_cursor(CursorIcon::ResizeHorizontal);
                    painter.vline(
                        end - 2.,
                        head.y_range().shrink(10.),
                        Stroke::new(1., text.gamma_multiply(0.35)),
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
                for (idx, item) in stocks.iter().enumerate() {
                    let (r, resp) =
                        ui.allocate_exact_size(vec2(width * mult, row_height), Sense::click());
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let bg = ui.visuals().extreme_bg_color;
                    painter.rect_filled(
                        r.shrink2(vec2(0., 1.)),
                        if s.cfg.style == 1 { 0. } else { 4. },
                        if resp.hovered() {
                            ui.visuals().selection.bg_fill
                        } else if idx % 2 == 0 {
                            bg
                        } else {
                            bg.gamma_multiply(0.65)
                        },
                    );
                    if resp.clicked() {
                        self.selected = item.code.clone();
                        self.page = 1
                    }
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
                    painter.rect_filled(
                        Rect::from_min_size(r.min + vec2(0., 7.), vec2(3., row_height - 14.)),
                        2.,
                        color,
                    );
                    let first = painter.with_clip_rect(
                        Rect::from_min_size(r.min, vec2(name_width * mult - 4., row_height))
                            .intersect(ui.clip_rect()),
                    );
                    first.text(
                        r.min + vec2(10., 5.),
                        Align2::LEFT_TOP,
                        item.name.chars().take(16).collect::<String>(),
                        typography::face(true, size),
                        text,
                    );
                    first.text(
                        r.min + vec2(10., size + 8.),
                        Align2::LEFT_TOP,
                        format!("{}   {tag}", item.code),
                        typography::face(s.cfg.bold_text, s.cfg.text_size as f32 - 1.),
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
                    let mut x = r.left() + name_width * mult;
                    for c in s.cfg.cols.iter().filter(|c| c.visible) {
                        let cell = Rect::from_min_size(
                            pos2(x, r.top()),
                            vec2(c.width * scale * mult, r.height()),
                        );
                        x = cell.right();
                        if c.id == 3 {
                            if let Some(v) = q {
                                spark(
                                    ui,
                                    cell.shrink2(vec2(11., 11.)),
                                    &v.history[v.history.len().saturating_sub(22)..],
                                    s.cfg.light,
                                )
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
                        painter.with_clip_rect(cell.intersect(ui.clip_rect())).text(
                            cell.right_center() - vec2(10., 0.),
                            Align2::RIGHT_CENTER,
                            val,
                            font.clone(),
                            if c.id < 3 { color } else { text },
                        );
                    }
                    resp.on_hover_text(format!("{}   {}   Click for history", item.code, error));
                }
                if stocks.is_empty() {
                    ui.label("No matching stocks. Clear the filter or add a stock.");
                }
            });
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
    fn details(&mut self, ui: &mut Ui, s: &State) {
        ui.horizontal_wrapped(|ui| {
            self.picker(ui, s);
            for (i, l) in ["1W", "1M", "3M", "6M", "1Y"].iter().enumerate() {
                ui.selectable_value(&mut self.range, i, *l);
            }
            if ui.button("Set alert").clicked() {
                self.page = 3
            }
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
            Sense::hover(),
        );
        let plot = r.shrink2(vec2(58., 23.));
        let p = ui.painter();
        let text = ui.visuals().text_color();
        p.rect_filled(r, 10., ui.visuals().extreme_bg_color);
        let lo = pts.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = pts.iter().copied().fold(0., f64::max);
        for k in 0..5 {
            let f = k as f32 / 4.;
            let y = plot.bottom() - f * plot.height();
            p.hline(
                plot.x_range(),
                y,
                Stroke::new(1., text.gamma_multiply(0.12)),
            );
            p.text(
                pos2(plot.left() - 6., y),
                Align2::RIGHT_CENTER,
                money(Some(lo + (hi - lo) * f as f64)),
                typography::face(s.cfg.bold_text, s.cfg.text_size as f32 - 1.),
                text,
            );
        }
        spark(ui, plot, pts, s.cfg.light);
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
            let f = ((pos.x - plot.left()) / plot.width()).clamp(0., 1.);
            let i = (f * (pts.len() - 1) as f32).round() as usize;
            let x = plot.left() + i as f32 * plot.width() / (pts.len() - 1).max(1) as f32;
            p.vline(x, plot.y_range(), Stroke::new(1., text));
            resp.on_hover_text_at_pointer(format!(
                "{}   RM {}",
                myt(q.dates[start + i]).format("%d %b %Y"),
                money(Some(pts[i]))
            ));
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
    fn put(&mut self, s: &mut State, x: Stock) {
        if s.cfg
            .stocks
            .iter()
            .any(|v| v.code == x.code && v.code != self.edit)
        {
            self.notice = "That stock is already on your watchlist.".into();
            return;
        }
        if let Some(v) = s.cfg.stocks.iter_mut().find(|v| v.code == self.edit) {
            if v.code != x.code {
                s.cfg.alerts.retain(|a| a.code != v.code);
                s.rows.remove(&v.code);
            }
            *v = x.clone()
        } else {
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
            for x in s.cfg.stocks.clone() {
                ui.horizontal(|ui| {
                    ui.add_sized([115., 28.], Label::new(&x.code));
                    ui.add_sized([190., 28.], Label::new(&x.name).truncate());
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
                    if self.confirm == x.code {
                        if ui.button("Remove stock and alerts").clicked() {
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
            if primary(ui, &s.cfg, "Add alert") {
                if let Some(v) = self.target.trim().parse::<f64>().ok().filter(|x| {
                    x.is_finite() && (self.kind >= 2 || *x > 0.) && !self.selected.is_empty()
                }) {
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
            ui.heading("This session");
            for h in &s.log {
                ui.label(h);
            }
        });
    }
    fn settings(&mut self, ui: &mut Ui, s: &mut State) {
        let c = &mut s.cfg;
        ScrollArea::vertical().show(ui,|ui|{
ui.heading("Preferences");theme::picker(ui,c);typography::controls(ui,c);
ui.horizontal_wrapped(|ui|{
ui.checkbox(&mut c.top,"Always on top");ui.checkbox(&mut c.minimize,"Minimize to tray");
});
ui.horizontal_wrapped(|ui|{ui.label("Refresh every");ui.add(DragValue::new(&mut c.seconds).range(15..=3600).suffix(" seconds"));ui.checkbox(&mut c.slow,"Use at least 5 minutes outside trading hours");});
ui.collapsing("Market holidays · editable MYT dates",|ui|{
ui.label("Full closures, YYYY-MM-DD separated by spaces. Includes estimated 2027 dates. Update for special closures and later years.");
ui.add(TextEdit::multiline(&mut c.holidays).desired_width(f32::INFINITY));});
ui.separator();ui.horizontal(|ui|{ui.heading("Dashboard columns");if ui.button("Reset columns").clicked(){c.cols=Config::default().cols}});
ui.label("Drag a header divider to resize. Columns expand to fill available space.");
let mut swap=None;let len=c.cols.len();
for(i,col)in c.cols.iter_mut().enumerate(){ui.push_id(i,|ui|{ui.horizontal(|ui|{
ui.add_sized([135.,24.],Checkbox::new(&mut col.visible,HEAD[col.id]));
ui.add(Slider::new(&mut col.width,70.0..=220.).integer().suffix(" px"));
if ui.add_enabled(i>0,Button::new("Earlier")).clicked(){swap=Some((i,i-1))}
if ui.add_enabled(i+1<len,Button::new("Later")).clicked(){swap=Some((i,i+1))}
});});}if let Some((a,b))=swap{c.cols.swap(a,b)}
if ui.add(Label::new("ReelWatch 0.2.4   •   Settings, cache and CSV files stay beside the executable.").sense(Sense::click())).double_clicked(){self.diagnostics.visible=true;}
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
        self.frame(ctx)
    }
}
#[cfg(windows)]
pub fn run() -> eframe::Result {
    let rgba = include_bytes!("../assets/ReelWatch.rgba").to_vec();
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1370., 805.])
            .with_min_inner_size([820., 550.])
            .with_icon(IconData {
                rgba,
                width: 128,
                height: 128,
            }),
        ..Default::default()
    };
    eframe::run_native(
        "ReelWatch 0.2.4  ·  Bursa Malaysia",
        opts,
        Box::new(|cc| {
            typography::install(&cc.egui_ctx);
            let s = State::load();
            level(&cc.egui_ctx, s.cfg.top);
            tray::HIDE.store(s.cfg.minimize, std::sync::atomic::Ordering::SeqCst);
            let state = Arc::new(Mutex::new(s));
            let mut app = App::new(state.clone());
            app.tray = tray::install(cc);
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
        let raw = serde_json::json!({"chart":{"result":[{"meta":{"symbol":"8869.KL","currency":"MYR"},"timestamp":[now()-86400,now()],"indicators":{"quote":[{"open":[1,1],"close":[1,1.12]}]}}]}});
        parse(raw.to_string().as_bytes(), "8869.KL").unwrap()
    }
    #[test]
    fn screens() {
        let mut state = State::new();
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
        for (style, light) in [(0, false), (0, true), (1, true), (2, true)] {
            {
                let mut s = app.state.lock().unwrap();
                s.cfg.style = style;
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
                    s.cfg.text_size = size;
                    s.cfg.bold_text = bold;
                }
                for page in 0..5 {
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
                                "Preferences"
                            ][page]
                        )),
                        "{page} {labels:?}"
                    );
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
        for style in 0..=2 {
            let mut state = State::new();
            state.cfg.style = style;
            state.cfg.light = style > 0;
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
        assert!(old.light && old.style == 0 && old.palette == 0 && old.seconds == 45);
        for style in 0..=2 {
            for palette in 0..6 {
                let mut c = old.clone();
                c.style = style;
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
