use crate::Config;
use eframe::egui::*;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Typeface {
    #[default]
    Nunito,
    Inter,
    Mixed,
}
impl Typeface {
    pub fn label(self) -> &'static str {
        match self {
            Self::Nunito => "Nunito",
            Self::Inter => "Inter",
            Self::Mixed => "Nunito + Inter",
        }
    }
    pub fn numbers(self, bold: bool, size: f32) -> FontId {
        if self == Self::Mixed {
            FontId::new(size, FontFamily::Name(if bold { "Inter Bold" } else { "Inter" }.into()))
        } else {
            face(bold, size)
        }
    }
}

fn strong() -> FontFamily {
    FontFamily::Name("UI Bold".into())
}

#[cfg(test)]
pub fn install(ctx: &Context) {
    install_font(ctx, Typeface::default());
}

pub fn install_font(ctx: &Context, choice: Typeface) {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (name, raw) in [
        ("Nunito", include_bytes!("../fonts/Nunito_400Regular.ttf").as_slice()),
        ("Nunito Bold", include_bytes!("../fonts/Nunito_700Bold.ttf").as_slice()),
        ("Inter", include_bytes!("../fonts/Inter_400Regular.ttf").as_slice()),
        ("Inter Bold", include_bytes!("../fonts/Inter_700Bold.ttf").as_slice()),
    ] {
        fonts.font_data.insert(name.into(), FontData::from_static(raw).into());
        let mut chain = fallback.clone();
        chain.insert(0, name.into());
        fonts.families.insert(FontFamily::Name(name.into()), chain);
    }
    let (regular, bold) = if choice == Typeface::Inter {
        ("Inter", "Inter Bold")
    } else {
        ("Nunito", "Nunito Bold")
    };
    for (family, name) in [(FontFamily::Proportional, regular), (strong(), bold)] {
        let faces = fonts.families[&FontFamily::Name(name.into())].clone();
        fonts.families.insert(family, faces);
    }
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
        ui.strong("Font");
        ComboBox::from_id_salt("typeface")
            .selected_text(c.font.label())
            .width(150.)
            .show_ui(ui, |ui| {
                for font in [Typeface::Nunito, Typeface::Inter, Typeface::Mixed] {
                    ui.selectable_value(&mut c.font, font, font.label());
                }
            });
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
    ui.horizontal_wrapped(|ui| {
        ui.label("PMETAL");
        ui.label(RichText::new("8869.KL    RM 6.610    +0.61%")
            .font(c.font.numbers(c.bold_text, c.text_size as f32)));
    });
    ui.separator();
}
