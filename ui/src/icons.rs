use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId, RichText};
const FAMILY: &str = "Material Icons";
pub const RECORD: char = '\u{e061}'; // fiber_manual_record
pub const STOP: char = '\u{e047}';

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        FAMILY.into(),
        FontData::from_static(include_bytes!("../assets/fonts/MaterialIcons-Regular.ttf")).into(),
    );
    fonts
        .families
        .insert(FontFamily::Name(FAMILY.into()), vec![FAMILY.into()]);
    ctx.set_fonts(fonts);
}

pub fn text(icon: char) -> RichText {
    RichText::new(icon.to_string()).font(FontId::new(18., FontFamily::Name(FAMILY.into())))
}
