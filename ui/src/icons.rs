use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId, RichText};
const FAMILY: &str = "Material Icons";
pub const BUTTON_HEIGHT: f32 = 28.;

pub const RECORD: char = '\u{e061}'; // fiber_manual_record
pub const STOP: char = '\u{e047}';
pub const FIT: char = '\u{ea10}'; // fit_screen
pub const ZOOM_OUT: char = '\u{e900}';
pub const ZOOM_IN: char = '\u{e8ff}';
pub const SAVE: char = '\u{e161}';
pub const FOLDER_OPEN: char = '\u{e2c8}'; // folder_open
pub const OPEN_FILE: char = '\u{e24d}'; // insert_drive_file
pub const CLEAR: char = '\u{e5cd}'; // close
pub const CLEAR_ALL: char = '\u{e0b8}'; // clear_all
pub const ADD: char = '\u{e145}'; // add
pub const THEME_SYSTEM: char = '\u{e30a}'; // computer
pub const THEME_LIGHT: char = '\u{e518}'; // light_mode
pub const THEME_DARK: char = '\u{e51c}'; // dark_mode
pub const EXAMPLE: char = '\u{ea4b}'; // science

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

pub fn button_width(ui: &egui::Ui) -> f32 {
    let font = FontId::new(18., FontFamily::Name(FAMILY.into()));
    let glyph_width = ui.fonts_mut(|fonts| fonts.glyph_width(&font, ADD));
    (glyph_width + 2. * ui.spacing().button_padding.x).max(BUTTON_HEIGHT)
}

pub fn button(
    ui: &mut egui::Ui,
    enabled: bool,
    icon: char,
    label: &str,
    tooltip: &str,
) -> egui::Response {
    let response = ui.add_enabled(
        enabled,
        egui::Button::new(text(icon)).min_size(egui::Vec2::splat(BUTTON_HEIGHT)),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    response
        .on_hover_text(tooltip)
        .on_disabled_hover_text(tooltip)
}
