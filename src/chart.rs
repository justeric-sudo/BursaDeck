use crate::{gui::tone, Config, Quote};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Line,
    Area,
    Candlesticks,
}
impl Mode {
    pub fn next(self) -> Self {
        match self {
            Self::Line => Self::Area,
            Self::Area => Self::Candlesticks,
            Self::Candlesticks => Self::Line,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Line => "Line",
            Self::Area => "Area",
            Self::Candlesticks => "Candlesticks",
        }
    }
    pub fn select(&mut self, ui: &mut Ui) {
        for m in [Self::Line, Self::Area, Self::Candlesticks] {
            ui.selectable_value(self, m, m.label());
        }
    }
}
fn tint(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a as u8)
}
#[derive(Clone, Copy)]
pub struct Look {
    light: bool,
    mode: Mode,
}
impl Look {
    pub fn new(c: &Config) -> Self {
        Self {
            light: c.light,
            mode: c.chart,
        }
    }
}
pub fn marker(p: &Painter, r: Rect, col: Color32) {
    p.rect_filled(r, 3., col);
}
pub struct Plot<'a> {
    q: &'a Quote,
    start: usize,
    look: Look,
    pub mode: Mode,
    pub lo: f64,
    pub hi: f64,
}
impl<'a> Plot<'a> {
    pub fn new(q: &'a Quote, start: usize, look: Look) -> Self {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        let mut has = false;
        for (k, &v) in q.history.iter().enumerate().skip(start) {
            lo = lo.min(v);
            hi = hi.max(v);
            if look.mode == Mode::Candlesticks {
                if let Some(Some([_, h, l])) = q.candles.get(k) {
                    lo = lo.min(*l);
                    hi = hi.max(*h);
                    has = true
                }
            }
        }
        if lo == hi {
            let pad = (lo * 0.002).max(0.002);
            lo -= pad;
            hi += pad;
        }
        let mode = if look.mode == Mode::Candlesticks && !has {
            Mode::Line
        } else {
            look.mode
        };
        Self {
            q,
            start,
            look,
            mode,
            lo,
            hi,
        }
    }
    fn n(&self) -> usize {
        self.q.history.len() - self.start
    }
    pub fn x(&self, r: Rect, i: usize) -> f32 {
        if self.n() < 2 {
            return r.center().x;
        }
        r.left()
            + r.width()
                * if self.mode == Mode::Candlesticks {
                    (i as f32 + 0.5) / self.n() as f32
                } else {
                    i as f32 / (self.n() - 1) as f32
                }
    }
    pub fn nearest(&self, r: Rect, x: f32) -> usize {
        let f = ((x - r.left()) / r.width().max(1.)).clamp(0., 1.);
        if self.mode == Mode::Candlesticks {
            ((f * self.n() as f32) as usize).min(self.n() - 1)
        } else {
            (f * (self.n() - 1) as f32).round() as usize
        }
    }
    pub fn y(&self, r: Rect, v: f64) -> f32 {
        r.bottom() - r.height() * ((v - self.lo) / (self.hi - self.lo)) as f32
    }
    pub fn paint(&self, p: &Painter, r: Rect, mini: bool) {
        let v = &self.q.history[self.start..];
        if v.is_empty() {
            return;
        }
        let light = self.look.light;
        let p = p.with_clip_rect(
            r.expand(if mini { 7. } else { 11. })
                .intersect(p.clip_rect()),
        );
        if self.mode == Mode::Candlesticks {
            let step = r.width() / self.n() as f32;
            for (i, &close) in v.iter().enumerate() {
                let x = self.x(r, i);
                let y = self.y(r, close);
                if let Some(Some([o, h, l])) = self.q.candles.get(self.start + i) {
                    let col = tone(close - o, light);
                    let open = self.y(r, *o);
                    let body = Rect::from_center_size(
                        pos2(x, (y + open) * 0.5),
                        vec2((step * 0.68).clamp(1., 18.), (open - y).abs().max(1.5)),
                    );
                    p.vline(x, self.y(r, *h)..=self.y(r, *l), Stroke::new(1_f32, col));
                    p.rect_filled(body, 0., col);
                } else {
                    p.circle_filled(pos2(x, y), 1.5, tone(0., light));
                }
            }
            return;
        }
        let color = tone(v[v.len() - 1] - v[0], light);
        let pts: Vec<_> = v
            .iter()
            .enumerate()
            .map(|(i, &val)| pos2(self.x(r, i), self.y(r, val)))
            .collect();
        if self.mode == Mode::Area && pts.len() > 1 {
            let mut mesh = Mesh::default();
            for (i, &at) in pts.iter().enumerate() {
                mesh.colored_vertex(at, tint(color, if light { 60. } else { 96. }));
                mesh.colored_vertex(pos2(at.x, r.bottom()), tint(color, 4.));
                if i > 0 {
                    let a = i as u32 * 2;
                    mesh.add_triangle(a - 2, a - 1, a);
                    mesh.add_triangle(a, a - 1, a + 1);
                }
            }
            p.add(Shape::mesh(mesh));
        }
        let tip = *pts.last().unwrap();
        if pts.len() > 1 {
            p.add(Shape::line(
                pts,
                Stroke::new(if mini { 1.6_f32 } else { 2.2_f32 }, color),
            ));
        }
        p.circle_filled(tip, if mini { 2. } else { 3.6 }, color);
    }
}

pub const WINDOWS: [usize; 3] = [20, 50, 200];
pub fn color(i: usize, light: bool) -> Color32 {
    let rgb = if light {
        [[166, 93, 0], [29, 89, 185], [131, 51, 177]]
    } else {
        [[250, 189, 72], [90, 173, 255], [207, 140, 255]]
    };
    let [r, g, b] = rgb[i];
    Color32::from_rgb(r, g, b)
}
pub fn sma(history: &[f64], idx: usize, window: usize) -> Option<f64> {
    let end = idx + 1;
    let start = end.checked_sub(window)?;
    Some(history.get(start..end)?.iter().sum::<f64>() / window as f64)
}
impl Plot<'_> {
    pub fn averages(&mut self, enabled: [bool; 3]) -> Vec<(Color32, Vec<(usize, f64)>)> {
        let mut series = vec![];
        for (j, w) in WINDOWS.into_iter().enumerate() {
            if !enabled[j] {
                continue;
            }
            let mut points = vec![];
            for k in self.start..self.q.history.len() {
                if let Some(v) = sma(&self.q.history, k, w) {
                    self.lo = self.lo.min(v);
                    self.hi = self.hi.max(v);
                    points.push((k - self.start, v));
                }
            }
            series.push((color(j, self.look.light), points));
        }
        series
    }
}
