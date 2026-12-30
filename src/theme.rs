use super::Config;
use eframe::egui::*;

const STANDARD: usize = 6;
pub const NAMES: [&str; 10] = [
    "Theme default", "Ocean blue", "Sage green", "Warm sand", "Dusty plum", "Slate",
    "Green & Purple", "Purple & Green", "Pink & Cyan", "Orange & Blue",
];

// Dark and light foreground colors are chosen separately to keep button labels legible.
const DARK: [u32; NAMES.len()] = [
    0x40deb2, 0x73caff, 0xa6deb3, 0xffcf90, 0xe6a9eb, 0xc1d6eb,
    0x76ff65, 0xc096ff, 0xff78c2, 0xffac51,
];
const LIGHT: [u32; NAMES.len()] = [
    0x007555, 0x194c73, 0x2e5c46, 0x785027, 0x684568, 0x364d5c,
    0x007035, 0x7028cf, 0xb60064, 0xb43f00,
];

fn rgb(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}

fn pair(light: bool, index: usize) -> (Color32, Option<Color32>) {
    let palette = if light { LIGHT } else { DARK };
    let primary = rgb(*palette.get(index).unwrap_or(&palette[0]));
    let second = match index {
        6 => palette[7],
        7 => palette[6],
        8 => if light { 0x00728a } else { 0x43eaff },
        9 => if light { 0x174ed7 } else { 0x6caaff },
        _ => return (primary, None),
    };
    (primary, Some(rgb(second)))
}

pub fn accent(c: &Config) -> Color32 {
    pair(c.light, c.palette).0
}

pub fn card_stroke(c: &Config) -> Stroke {
    let (_, second) = pair(c.light, c.palette);
    second.map_or(Stroke::NONE, |color| Stroke::new(1.5_f32, color))
}

pub fn apply(v: &mut Visuals, c: &Config) {
    let (accent, second) = pair(c.light, c.palette);
    v.hyperlink_color = accent;
    v.selection.stroke = Stroke::new(1_f32, accent);
    if c.palette == 0 {
        return;
    }
    let tint = second.unwrap_or(accent);
    let blend = if second.is_some() { 0.06 } else if c.light { 0.12 } else { 0.045 };
    v.panel_fill = v.panel_fill.lerp_to_gamma(tint, blend);
    v.extreme_bg_color = v.extreme_bg_color.lerp_to_gamma(tint, blend);
    v.selection.bg_fill = v.panel_fill.lerp_to_gamma(tint, 0.26);
    v.widgets.inactive.weak_bg_fill = v.panel_fill.lerp_to_gamma(tint, 0.13);
    v.widgets.inactive.bg_fill = v.widgets.inactive.weak_bg_fill;
    if let Some(color) = second {
        v.window_fill = v.panel_fill;
        for w in [&mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.bg_stroke = Stroke::new(1.5_f32, color);
            w.weak_bg_fill = v.panel_fill.lerp_to_gamma(color, 0.20);
            w.bg_fill = w.weak_bg_fill;
        }
    }
}

fn swatch(ui: &mut Ui, c: &mut Config, i: usize) {
    let (first, second) = pair(c.light, i);
    let padding = if second.is_some() { "         " } else { "     " };
    let response = ui.selectable_label(c.palette == i, format!("{padding}{}", NAMES[i]));
    let center = response.rect.left_center() + vec2(11., 0.);
    ui.painter().circle_filled(center, 4.5, first);
    if let Some(color) = second {
        ui.painter().circle_filled(center + vec2(11., 0.), 4.5, color);
    }
    if response.clicked() {
        c.palette = i;
    }
}

pub fn picker(ui: &mut Ui, c: &mut Config) {
    ui.horizontal_wrapped(|ui| {
        ui.strong("Theme");
        ui.selectable_value(&mut c.light, false, "Dark");
        ui.selectable_value(&mut c.light, true, "Light");
    });
    ui.horizontal_wrapped(|ui| {
        ui.strong("Color");
        for i in 0..STANDARD {
            swatch(ui, c, i);
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.strong("Pop Art");
        for i in STANDARD..NAMES.len() {
            swatch(ui, c, i);
        }
    });
    ui.separator();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Color32) -> f64 {
        let [r, g, b] = [color.r(), color.g(), color.b()].map(|channel| {
            let v = f64::from(channel) / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    #[test]
    fn readable_primary_buttons_and_distinct_pairs() {
        for light in [false, true] {
            let text = luminance(rgb(if light { 0xffffff } else { 0x0c1624 }));
            for i in 0..NAMES.len() {
                let (primary, secondary) = pair(light, i);
                let fill = luminance(primary);
                let ratio = (text.max(fill) + 0.05) / (text.min(fill) + 0.05);
                assert!(ratio >= 4.5, "{} button contrast {ratio}", NAMES[i]);
                assert_eq!(secondary.is_some(), i >= STANDARD);
                assert_ne!(secondary, Some(primary));
            }
        }
    }
}
