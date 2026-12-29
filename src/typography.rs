use crate::Config;
use eframe::egui::*;

fn strong() -> FontFamily {
    FontFamily::Name("Inter Bold".into())
}

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let mut fallback = fonts.families[&FontFamily::Proportional].clone();
    for (face, raw) in [
        (
            "Inter",
            include_bytes!("../fonts/Inter_400Regular.ttf").as_slice(),
        ),
        (
            "Inter Bold",
            include_bytes!("../fonts/Inter_700Bold.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(face.into(), FontData::from_static(raw).into());
    }
    fallback.insert(0, "Inter".into());
    fonts
        .families
        .insert(FontFamily::Proportional, fallback.clone());
    fallback.insert(0, "Inter Bold".into());
    fonts.families.insert(strong(), fallback);
    ctx.set_fonts(fonts);
    ctx.tessellation_options_mut(|o| o.round_text_to_pixels = true);
}
pub fn face(bold: bool, size: f32) -> FontId {
    FontId::new(
        size,
        if bold {
            strong()
        } else {
            FontFamily::Proportional
        },
    )
}
pub fn apply(ctx: &Context, c: &Config) {
    let size = c.text_size as f32;
    ctx.style_mut(|style| {
        for (key, font) in [
            (TextStyle::Body, face(c.bold_text, size)),
            (TextStyle::Button, face(c.bold_text, size)),
            (TextStyle::Small, face(c.bold_text, size - 1.)),
            (TextStyle::Heading, face(true, size + 4.)),
            (TextStyle::Monospace, FontId::monospace(size)),
        ] {
            style.text_styles.insert(key, font);
        }
    });
}
pub fn controls(ui: &mut Ui, c: &mut Config) {
    ui.horizontal_wrapped(|ui| {
        ui.strong("Text size");
        for (size, label) in [
            (14, "Compact"),
            (15, "Standard"),
            (16, "Large"),
            (18, "Extra large"),
        ] {
            ui.selectable_value(&mut c.text_size, size, label);
        }
        ui.checkbox(&mut c.bold_text, "Bold text");
    });
    ui.label("Inter    •    PMETAL    8869.KL    RM 6.610    +0.61%");
    ui.separator();
}
