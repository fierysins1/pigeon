pub mod request_pane;
pub mod response_pane;
pub mod sidebar;

use egui::{Color32, CornerRadius, FontId, Margin, RichText, Stroke, Vec2};
use egui_phosphor::regular as icons;

use crate::models::{HttpMethod, KeyValue};
use crate::theme::{self, Palette};

/// Renders a compact, frameless monochrome Phosphor icon button that never inflates row widths.
pub fn icon_button(
    ui: &mut egui::Ui,
    icon: &str,
    size: f32,
    color: Color32,
    tooltip: &str,
) -> egui::Response {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = Vec2::new(3.0, 2.0);
        ui.add(
            egui::Button::new(RichText::new(icon).size(size).color(color))
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE)
                .min_size(Vec2::new(20.0, 20.0)),
        )
        .on_hover_text(tooltip)
    })
    .inner
}

/// Renders a color-coded HTTP method badge pill using `theme::method_color`.
pub fn method_badge(ui: &mut egui::Ui, method: HttpMethod, compact: bool) {
    let color = theme::method_color(method.as_str());
    let bg = color.gamma_multiply(0.14);
    let label = if compact {
        method.short_label()
    } else {
        method.as_str()
    };

    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.35)))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(5, 2))
        .show(ui, |ui| {
            ui.label(
                RichText::new(label)
                    .font(FontId::monospace(if compact { 10.5 } else { 11.5 }))
                    .strong()
                    .color(color),
            );
        });
}

/// Renders a color-coded HTTP status pill (e.g. `200 OK`).
pub fn status_badge(ui: &mut egui::Ui, status: u16, reason: &str, color: Color32) {
    let bg = color.gamma_multiply(0.16);
    let text = if reason.is_empty() {
        format!("{status}")
    } else {
        format!("{status} {reason}")
    };

    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .font(FontId::monospace(12.0))
                    .strong()
                    .color(color),
            );
        });
}

/// Renders a clean tab selector button with an active Pigeon Indigo accent indicator.
pub fn tab_button(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let text = if selected {
        RichText::new(label).strong().color(Palette::TEXT_PRIMARY)
    } else {
        RichText::new(label).color(Palette::TEXT_MUTED)
    };

    let fill = if selected {
        Palette::ELEVATED
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if selected {
        Stroke::new(1.0, Palette::ACCENT.gamma_multiply(0.75))
    } else {
        Stroke::NONE
    };

    let button = egui::Button::new(text)
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(6));

    ui.add(button)
}

/// Reusable editable Key-Value table with enable checkboxes, text inputs, and row deletion.
/// Returns `true` if any value or row structure changed.
pub fn key_value_editor(
    ui: &mut egui::Ui,
    id_salt: &str,
    rows: &mut Vec<KeyValue>,
    key_hint: &str,
    value_hint: &str,
    add_label: &str,
) -> bool {
    let mut changed = false;
    let mut delete_idx: Option<usize> = None;

    egui::ScrollArea::vertical()
        .id_salt(id_salt)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if rows.is_empty() {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("No entries yet. Add one below.")
                        .color(Palette::TEXT_MUTED)
                        .italics(),
                );
                ui.add_space(6.0);
            } else {
                let avail_w = ui.available_width();
                // Reserve space for checkbox (~26), delete button (~26), and gaps (~32).
                let field_w = ((avail_w - 86.0) / 2.0).max(80.0);

                ui.horizontal(|ui| {
                    ui.add_space(28.0);
                    ui.add_sized(
                        [field_w, 16.0],
                        egui::Label::new(
                            RichText::new("KEY")
                                .size(10.5)
                                .strong()
                                .color(Palette::TEXT_MUTED),
                        ),
                    );
                    ui.add_sized(
                        [field_w, 16.0],
                        egui::Label::new(
                            RichText::new("VALUE")
                                .size(10.5)
                                .strong()
                                .color(Palette::TEXT_MUTED),
                        ),
                    );
                });
                ui.add_space(2.0);

                for (idx, row) in rows.iter_mut().enumerate() {
                    ui.push_id(idx, |ui| {
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut row.enabled, "").changed() {
                                changed = true;
                            }

                            let key_resp = ui.add_sized(
                                [field_w, 26.0],
                                egui::TextEdit::singleline(&mut row.key)
                                    .desired_width(field_w)
                                    .hint_text(key_hint)
                                    .font(FontId::monospace(12.5)),
                            );
                            if key_resp.changed() {
                                changed = true;
                            }

                            let val_resp = ui.add_sized(
                                [field_w, 26.0],
                                egui::TextEdit::singleline(&mut row.value)
                                    .desired_width(field_w)
                                    .hint_text(value_hint)
                                    .font(FontId::monospace(12.5)),
                            );
                            if val_resp.changed() {
                                changed = true;
                            }

                            if icon_button(ui, icons::TRASH, 14.0, Palette::RED, "Delete row")
                                .clicked()
                            {
                                delete_idx = Some(idx);
                            }
                        });
                    });
                }
            }

            ui.add_space(8.0);
            // Secondary action button: Palette::ELEVATED + Palette::BORDER + TEXT_PRIMARY, Palette::HOVER on hover
            if ui
                .add(egui::Button::new(
                    RichText::new(format!("{} {add_label}", icons::PLUS))
                        .color(Palette::TEXT_PRIMARY),
                ))
                .clicked()
            {
                rows.push(KeyValue::empty());
                changed = true;
            }
        });

    if let Some(idx) = delete_idx {
        rows.remove(idx);
        changed = true;
    }

    changed
}
