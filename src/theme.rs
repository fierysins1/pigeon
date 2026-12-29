use std::sync::Arc;

use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke,
    Style, TextStyle, Visuals,
};

const ROBOTO_FONT: &[u8] = include_bytes!("../assets/fonts/Roboto-Regular.ttf");
const JETBRAINS_MONO_FONT: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");

/// Pigeon sötét módú színpaletta
pub struct Palette;

impl Palette {
    // Alap felületek
    pub const CANVAS: Color32 = Color32::from_rgb(14, 14, 17); // #0E0E11
    pub const SURFACE: Color32 = Color32::from_rgb(22, 22, 27); // #16161B
    pub const ELEVATED: Color32 = Color32::from_rgb(30, 30, 38); // #1E1E26
    pub const HOVER: Color32 = Color32::from_rgb(38, 38, 48); // #262630
    pub const BORDER: Color32 = Color32::from_rgb(42, 42, 53); // #2A2A35

    // Szövegek
    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(244, 244, 246); // #F4F4F6
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(142, 142, 158); // #8E8E9E

    // Fő akcentus (Pigeon Indigo)
    pub const ACCENT: Color32 = Color32::from_rgb(94, 106, 210); // #5E6AD2
    pub const ACCENT_HOVER: Color32 = Color32::from_rgb(112, 124, 228); // #707CE4
    // Properly premultiplied ~18% alpha tint of ACCENT (94, 106, 210) at alpha 45
    pub const ACCENT_BG: Color32 = Color32::from_rgba_premultiplied(17, 19, 37, 45);

    // HTTP Metódusok és Státuszkódok
    pub const GREEN: Color32 = Color32::from_rgb(34, 197, 94); // #22C55E (GET / 2xx)
    pub const AMBER: Color32 = Color32::from_rgb(245, 158, 11); // #F59E0B (POST / 4xx)
    pub const SKY: Color32 = Color32::from_rgb(56, 189, 248); // #38BDF8 (PUT / 3xx)
    pub const PURPLE: Color32 = Color32::from_rgb(168, 85, 247); // #A855F7 (PATCH)
    pub const RED: Color32 = Color32::from_rgb(239, 68, 68); // #EF4444 (DELETE / 5xx)
}

/// Alkalmazza a Pigeon témát az egui Context-re (hívd meg egyszer az app indulásakor).
pub fn apply_pigeon_theme(ctx: &Context) {
    let mut style = Style::default();
    let mut visuals = Visuals::dark();

    // Ablak és panel hátterek
    visuals.window_fill = Palette::SURFACE;
    visuals.panel_fill = Palette::CANVAS;
    visuals.faint_bg_color = Palette::SURFACE;
    visuals.extreme_bg_color = Palette::ELEVATED; // Input mezők, kódnézet

    // Keretek és elválasztók
    visuals.window_stroke = Stroke::new(1.0, Palette::BORDER);
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.menu_corner_radius = CornerRadius::same(8);

    // Kijelölés (Selection)
    visuals.selection.bg_fill = Palette::ACCENT_BG;
    visuals.selection.stroke = Stroke::new(1.0, Palette::ACCENT);

    // Widget állapotok (gombok, inputok, fülek)
    let radius = CornerRadius::same(6);

    visuals.widgets.noninteractive.bg_fill = Palette::SURFACE;
    visuals.widgets.noninteractive.weak_bg_fill = Palette::SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Palette::BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Palette::TEXT_MUTED);
    visuals.widgets.noninteractive.corner_radius = radius;

    visuals.widgets.inactive.bg_fill = Palette::ELEVATED;
    visuals.widgets.inactive.weak_bg_fill = Palette::ELEVATED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, Palette::BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, Palette::TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = radius;

    visuals.widgets.hovered.bg_fill = Palette::HOVER;
    visuals.widgets.hovered.weak_bg_fill = Palette::HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, Palette::ACCENT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, Palette::TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = radius;

    visuals.widgets.active.bg_fill = Palette::ACCENT;
    visuals.widgets.active.weak_bg_fill = Palette::ACCENT;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, Palette::ACCENT_HOVER);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.active.corner_radius = radius;

    visuals.widgets.open.bg_fill = Palette::ELEVATED;
    visuals.widgets.open.weak_bg_fill = Palette::ELEVATED;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, Palette::ACCENT);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, Palette::TEXT_PRIMARY);
    visuals.widgets.open.corner_radius = radius;

    // Tipográfia és szövegszín
    visuals.override_text_color = Some(Palette::TEXT_PRIMARY);
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(14.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(13.5));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(13.5));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(18.0));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(12.0));

    // Szellősebb, modern térközök
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.window_margin = Margin::same(12);
    style.spacing.text_edit_width = 320.0;

    style.visuals = visuals;
    ctx.set_global_style(style);
}

/// Registers custom Roboto (UI) and JetBrains Mono (code/URL) fonts plus Phosphor icon fallbacks.
/// Call once at startup inside the `eframe::run_native` creation closure.
pub fn apply_custom_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "roboto".to_owned(),
        Arc::new(FontData::from_static(ROBOTO_FONT)),
    );
    fonts.font_data.insert(
        "jetbrains_mono".to_owned(),
        Arc::new(FontData::from_static(JETBRAINS_MONO_FONT)),
    );

    // Prepend custom fonts without clearing existing fallback fonts so symbols/icons keep working.
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "roboto".to_owned());

    let mono_family = fonts.families.entry(FontFamily::Monospace).or_default();
    mono_family.insert(0, "jetbrains_mono".to_owned());
    mono_family.push("roboto".to_owned());

    // Register Phosphor vector icon font as fallback for monochrome UI icons.
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);

    ctx.set_fonts(fonts);
}

/// Szín a HTTP metódusokhoz (pl. oldalsávban és dropdownban)
pub fn method_color(method: &str) -> Color32 {
    match method.to_uppercase().as_str() {
        "GET" => Palette::GREEN,
        "POST" => Palette::AMBER,
        "PUT" => Palette::SKY,
        "PATCH" => Palette::PURPLE,
        "DELETE" => Palette::RED,
        _ => Palette::TEXT_MUTED,
    }
}

/// Szín a HTTP státuszkód badge-hez
pub fn status_color(status: u16) -> Color32 {
    match status {
        200..=299 => Palette::GREEN,
        300..=399 => Palette::SKY,
        400..=499 => Palette::AMBER,
        500..=599 => Palette::RED,
        _ => Palette::TEXT_MUTED,
    }
}
