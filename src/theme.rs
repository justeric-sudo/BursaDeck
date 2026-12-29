use super::Config;
use eframe::egui::*;
pub const NAMES: [&str; 6] = [
    "Theme default",
    "Ocean blue",
    "Sage green",
    "Warm sand",
    "Dusty plum",
    "Slate",
];
const COLORS: [[u32; 7]; 7] = [
    [
        0xc0c0c0, 0xffffff, 0x000080, 0x777777, 0x404040, 0xffffff, 0xc0c0c0,
    ],
    [
        0xc7d6e2, 0xf3f8fc, 0x194c73, 0x859cae, 0x435c72, 0xf4f9fc, 0xdce8f2,
    ],
    [
        0xcbd9cd, 0xf5faf4, 0x2e5c46, 0x8ca58d, 0x49604b, 0xf6fbf4, 0xe0eadd,
    ],
    [
        0xe1d5c2, 0xfffbf3, 0x785027, 0xb3a188, 0x77634d, 0xfff9ec, 0xf1e7d5,
    ],
    [
        0xdacfdc, 0xfdf8fd, 0x684568, 0xaa91ae, 0x6c526e, 0xfcf6fc, 0xece0ee,
    ],
    [
        0xbac4cb, 0xf0f4f6, 0x364d5c, 0x818e97, 0x43505a, 0xf5f8fa, 0xd3dce2,
    ],
    [
        0xd5d6da, 0xfafafa, 0x435770, 0x94969e, 0x555968, 0xf6f7fa, 0xe4e5ea,
    ],
];
fn rgb(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}
pub fn colors(c: &Config) -> [Color32; 7] {
    let k = if c.style == 2 && c.palette == 0 {
        6
    } else {
        c.palette
    };
    let mut p = COLORS[k].map(rgb);
    if c.style == 0 {
        if c.light {
            if k == 0 {
                p[2] = rgb(0x007555)
            }
        } else {
            p[2] = rgb([0x40deb2, 0x73caff, 0xa6deb3, 0xffcf90, 0xe6a9eb, 0xc1d6eb][k]);
        }
    }
    p
}
pub fn apply(v: &mut Visuals, c: &Config) {
    let [panel, field, accent, shadow, edge, _, button] = colors(c);
    v.hyperlink_color = accent;
    v.selection.stroke = Stroke::new(1., accent);
    if c.style > 0 {
        v.panel_fill = panel;
        v.window_fill = panel;
        v.override_text_color = Some(rgb(0x181818));
        v.extreme_bg_color = field;
        v.selection.bg_fill = button.lerp_to_gamma(accent, 0.18);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1., shadow);
        for (w, bg) in [
            (&mut v.widgets.inactive, button),
            (&mut v.widgets.hovered, field),
            (&mut v.widgets.active, panel),
            (&mut v.widgets.open, panel),
        ] {
            w.weak_bg_fill = bg;
            w.bg_fill = bg;
            w.bg_stroke = Stroke::new(1., edge);
            w.corner_radius = CornerRadius::same(if c.style == 1 { 0 } else { 5 });
            w.expansion = 0.;
        }
    } else if c.palette != 0 {
        let blend = if c.light { 0.12 } else { 0.045 };
        v.panel_fill = v.panel_fill.lerp_to_gamma(accent, blend);
        v.extreme_bg_color = v.extreme_bg_color.lerp_to_gamma(accent, blend);
        v.selection.bg_fill = v.panel_fill.lerp_to_gamma(accent, 0.26);
        v.widgets.inactive.weak_bg_fill = v.panel_fill.lerp_to_gamma(accent, 0.13);
        v.widgets.inactive.bg_fill = v.widgets.inactive.weak_bg_fill;
    }
}
pub fn header(ui: &mut Ui, c: &Config) {
    let [panel, _, accent, shadow, _, shine, _] = colors(c);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::hover());
    let p = ui.painter();
    if c.style == 1 {
        p.rect_filled(r, 0., accent);
        p.text(
            r.left_center() + vec2(10., 0.),
            Align2::LEFT_CENTER,
            "ReelWatch   /   Bursa Malaysia",
            FontId::proportional(17.),
            Color32::WHITE,
        );
    } else {
        p.rect_filled(r, 0., panel);
        p.rect_stroke(r, 0., Stroke::new(1., shadow), StrokeKind::Inside);
        let title = p.text(
            r.center(),
            Align2::CENTER_CENTER,
            "ReelWatch",
            FontId::proportional(19.),
            Color32::from_gray(24),
        );
        for range in [
            r.left() + 12. ..=title.left() - 14.,
            title.right() + 14. ..=r.right() - 12.,
        ] {
            for i in [-5., 0., 5.] {
                let y = r.center().y + i;
                p.hline(range.clone(), y, Stroke::new(1., shadow));
                p.hline(range.clone(), y + 1., Stroke::new(1., shine));
            }
        }
    }
}
pub fn picker(ui: &mut Ui, c: &mut Config) {
    ui.horizontal_wrapped(|ui| {
        ui.strong("Theme");
        for (label, style, light) in [
            ("ReelWatch dark", 0, false),
            ("ReelWatch light", 0, true),
            ("Classic retro", 1, true),
            ("Platinum-inspired", 2, true),
        ] {
            if ui
                .selectable_label(c.style == style && c.light == light, label)
                .clicked()
            {
                c.style = style;
                c.light = light;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.strong("Color");
        for (i, label) in NAMES.iter().enumerate() {
            let mut sample = c.clone();
            sample.palette = i;
            let col = colors(&sample)[2];
            let text = RichText::new(format!("     {label}"));
            let response = ui.selectable_label(c.palette == i, text);
            ui.painter()
                .circle_filled(response.rect.left_center() + vec2(11., 0.), 4.5, col);
            if response.clicked() {
                c.palette = i;
            }
        }
    });
    ui.separator();
}
