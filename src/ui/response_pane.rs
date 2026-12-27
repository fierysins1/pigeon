use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, RichText, Stroke};
use egui_extras::{Column, TableBuilder};
use egui_phosphor::regular as icons;

use crate::models::ApiResponse;
use crate::theme::{self, Palette};
use crate::ui::{status_badge, tab_button};

/// Skip per-token highlighting for massive payloads (>512 KB) to preserve 60fps and low RAM.
const MAX_HIGHLIGHT_BYTES: usize = 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResponseTab {
    #[default]
    Body,
    Headers,
}

/// Holds an `ApiResponse` alongside its precomputed pretty-printed JSON so the UI never
/// re-parses JSON on every 60fps egui repaint.
#[derive(Debug, Clone)]
pub struct CachedResponse {
    pub response: ApiResponse,
    pub pretty_body: String,
    pub is_json: bool,
    pub formatted_size: String,
}

impl From<ApiResponse> for CachedResponse {
    fn from(response: ApiResponse) -> Self {
        let (pretty_body, is_json) = response.pretty_body();
        let formatted_size = response.formatted_size();
        Self {
            response,
            pretty_body,
            is_json,
            formatted_size,
        }
    }
}

/// Lightweight, zero-dependency JSON syntax highlighter returning an `egui::text::LayoutJob`.
///
/// Colors:
/// - Object keys: `Palette::SKY`
/// - String values: `Palette::GREEN`
/// - Numbers: `Palette::AMBER`
/// - Booleans & `null`: `Palette::PURPLE`
/// - Brackets, braces, commas, colons: `Palette::TEXT_MUTED`
pub fn highlight_json(text: &str, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;

    let font_id = FontId::new(13.0, FontFamily::Monospace);

    if text.len() > MAX_HIGHLIGHT_BYTES {
        job.append(text, 0.0, TextFormat::simple(font_id, Palette::TEXT_PRIMARY));
        return job;
    }

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len {
        let b = bytes[i];

        // Whitespace run
        if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
            let start = i;
            i += 1;
            while i < len && matches!(bytes[i], b' ' | b'\t' | b'\r' | b'\n') {
                i += 1;
            }
            job.append(
                &text[start..i],
                0.0,
                TextFormat::simple(font_id.clone(), Palette::TEXT_PRIMARY),
            );
            continue;
        }

        // JSON string (object key or string value)
        if b == b'"' {
            let start = i;
            i += 1;
            while i < len {
                match bytes[i] {
                    b'\\' => {
                        i = (i + 2).min(len);
                    }
                    b'"' => {
                        i += 1;
                        break;
                    }
                    _ => {
                        i += 1;
                    }
                }
            }

            // Look ahead past whitespace for `:` to identify object keys.
            let mut look = i;
            while look < len && matches!(bytes[look], b' ' | b'\t' | b'\r' | b'\n') {
                look += 1;
            }
            let color = if look < len && bytes[look] == b':' {
                Palette::SKY
            } else {
                Palette::GREEN
            };

            job.append(
                &text[start..i],
                0.0,
                TextFormat::simple(font_id.clone(), color),
            );
            continue;
        }

        // Structural punctuation: braces, brackets, commas, colons
        if matches!(b, b'{' | b'}' | b'[' | b']' | b',' | b':') {
            let start = i;
            i += 1;
            while i < len && matches!(bytes[i], b'{' | b'}' | b'[' | b']' | b',' | b':') {
                i += 1;
            }
            job.append(
                &text[start..i],
                0.0,
                TextFormat::simple(font_id.clone(), Palette::TEXT_MUTED),
            );
            continue;
        }

        // Numbers: optional leading '-', digits, decimal point, exponent
        if b == b'-' || b.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_digit()
                    || matches!(bytes[i], b'.' | b'e' | b'E' | b'+' | b'-'))
            {
                i += 1;
            }
            job.append(
                &text[start..i],
                0.0,
                TextFormat::simple(font_id.clone(), Palette::AMBER),
            );
            continue;
        }

        // Keywords: true, false, null
        if text[i..].starts_with("true") {
            let end = i + 4;
            if is_token_boundary(bytes, end) {
                job.append(
                    &text[i..end],
                    0.0,
                    TextFormat::simple(font_id.clone(), Palette::PURPLE),
                );
                i = end;
                continue;
            }
        } else if text[i..].starts_with("false") {
            let end = i + 5;
            if is_token_boundary(bytes, end) {
                job.append(
                    &text[i..end],
                    0.0,
                    TextFormat::simple(font_id.clone(), Palette::PURPLE),
                );
                i = end;
                continue;
            }
        } else if text[i..].starts_with("null") {
            let end = i + 4;
            if is_token_boundary(bytes, end) {
                job.append(
                    &text[i..end],
                    0.0,
                    TextFormat::simple(font_id.clone(), Palette::PURPLE),
                );
                i = end;
                continue;
            }
        }

        // Fallback: advance by a full UTF-8 character safely
        let ch_len = text[i..].chars().next().map_or(1, char::len_utf8);
        job.append(
            &text[i..i + ch_len],
            0.0,
            TextFormat::simple(font_id.clone(), Palette::TEXT_PRIMARY),
        );
        i += ch_len;
    }

    job
}

fn is_token_boundary(bytes: &[u8], pos: usize) -> bool {
    pos >= bytes.len() || !bytes[pos].is_ascii_alphanumeric() && bytes[pos] != b'_'
}

#[allow(clippy::too_many_arguments)]
pub fn show_response_pane(
    ui: &mut egui::Ui,
    cached: Option<&CachedResponse>,
    is_loading: bool,
    active_tab: &mut ResponseTab,
    show_raw_body: &mut bool,
    copied_until: &mut Option<f64>,
) {
    if is_loading {
        ui.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.add(egui::Spinner::new().size(28.0).color(Palette::ACCENT_HOVER));
                ui.add_space(10.0);
                ui.label(
                    RichText::new("Sending request...")
                        .size(13.5)
                        .color(Palette::TEXT_MUTED),
                );
            });
        });
        return;
    }

    let Some(cached) = cached else {
        ui.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("No response yet")
                        .size(15.0)
                        .strong()
                        .color(Palette::TEXT_MUTED),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Enter a URL above and press Enter or click Send (Ctrl+Enter).")
                        .size(12.0)
                        .color(Palette::TEXT_MUTED),
                );
            });
        });
        return;
    };

    let resp = &cached.response;

    // --- Error Callout ---
    if let Some(err) = resp.error.as_deref() {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("RESPONSE")
                    .size(10.5)
                    .strong()
                    .color(Palette::TEXT_MUTED),
            );
            ui.add_space(8.0);
            egui::Frame::new()
                .fill(Palette::RED.gamma_multiply(0.16))
                .stroke(Stroke::new(1.0, Palette::RED.gamma_multiply(0.5)))
                .corner_radius(CornerRadius::same(5))
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("ERROR")
                            .font(FontId::monospace(11.5))
                            .strong()
                            .color(Palette::RED),
                    );
                });
            ui.label(
                RichText::new(format!("{} ms", resp.duration_ms))
                    .font(FontId::monospace(12.0))
                    .color(Palette::TEXT_MUTED),
            );
        });
        ui.add_space(10.0);
        egui::Frame::new()
            .fill(Palette::RED.gamma_multiply(0.08))
            .stroke(Stroke::new(1.0, Palette::RED.gamma_multiply(0.4)))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Request Error").strong().color(Palette::RED));
                ui.add_space(4.0);
                ui.label(
                    RichText::new(err)
                        .font(FontId::monospace(12.5))
                        .color(Palette::TEXT_PRIMARY),
                );
            });
        return;
    }

    // --- Metadata & Tab Bar ---
    let status_color = theme::status_color(resp.status);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("RESPONSE")
                .size(10.5)
                .strong()
                .color(Palette::TEXT_MUTED),
        );
        ui.add_space(4.0);

        status_badge(ui, resp.status, resp.status_reason(), status_color);

        ui.add_space(6.0);
        ui.label(
            RichText::new(format!("{} ms", resp.duration_ms))
                .font(FontId::monospace(12.0))
                .strong()
                .color(Palette::TEXT_PRIMARY),
        )
        .on_hover_text("Round-trip latency");

        ui.label(RichText::new("·").color(Palette::TEXT_MUTED));

        ui.label(
            RichText::new(&cached.formatted_size)
                .font(FontId::monospace(12.0))
                .color(Palette::TEXT_MUTED),
        )
        .on_hover_text(format!("{} bytes", resp.size_bytes));
    });

    ui.add_space(4.0);

    let headers_label = format!("Headers ({})", resp.headers.len());
    let body_label = if cached.is_json { "Body (JSON)" } else { "Body" };

    ui.horizontal(|ui| {
        if tab_button(ui, body_label, *active_tab == ResponseTab::Body).clicked() {
            *active_tab = ResponseTab::Body;
        }
        if tab_button(ui, &headers_label, *active_tab == ResponseTab::Headers).clicked() {
            *active_tab = ResponseTab::Headers;
        }

        if *active_tab == ResponseTab::Body {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let now = ui.ctx().input(|i| i.time);
                let is_copied = copied_until.is_some_and(|until| now < until);

                let copy_label = if is_copied {
                    format!("{} Copied", icons::CHECK)
                } else {
                    format!("{} Copy", icons::COPY)
                };
                let copy_color = if is_copied {
                    Palette::GREEN
                } else {
                    Palette::TEXT_PRIMARY
                };

                if ui
                    .add(egui::Button::new(
                        RichText::new(&copy_label).size(11.5).color(copy_color),
                    ))
                    .clicked()
                {
                    let to_copy = if *show_raw_body || !cached.is_json {
                        &resp.body
                    } else {
                        &cached.pretty_body
                    };
                    ui.ctx().copy_text(to_copy.clone());
                    *copied_until = Some(now + 1.6);
                }

                if cached.is_json {
                    let mode_label = if *show_raw_body { "Raw" } else { "Pretty" };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(mode_label)
                                    .size(11.5)
                                    .color(Palette::TEXT_MUTED),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0, Palette::BORDER)),
                        )
                        .on_hover_text("Toggle between Pretty JSON and Raw response")
                        .clicked()
                    {
                        *show_raw_body = !*show_raw_body;
                    }
                }
            });
        }
    });

    ui.separator();
    ui.add_space(4.0);

    // --- Tab Content ---
    match *active_tab {
        ResponseTab::Body => {
            let mut body_slice: &str = if *show_raw_body || !cached.is_json {
                resp.body.as_str()
            } else {
                cached.pretty_body.as_str()
            };

            if body_slice.is_empty() {
                ui.add_space(12.0);
                ui.label(
                    RichText::new("(Empty response body)")
                        .color(Palette::TEXT_MUTED)
                        .italics(),
                );
            } else {
                let avail = ui.available_size();
                let is_json = cached.is_json;
                egui::ScrollArea::both()
                    .id_salt("response_body_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let editor_size = [avail.x.max(200.0), (avail.y - 6.0).max(120.0)];
                        if is_json {
                            let mut layouter =
                                |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                                    let job = highlight_json(buf.as_str(), wrap_width);
                                    ui.fonts_mut(|f| f.layout_job(job))
                                };
                            ui.add_sized(
                                editor_size,
                                egui::TextEdit::multiline(&mut body_slice)
                                    .code_editor()
                                    .font(FontId::monospace(13.0))
                                    .layouter(&mut layouter),
                            );
                        } else {
                            ui.add_sized(
                                editor_size,
                                egui::TextEdit::multiline(&mut body_slice)
                                    .code_editor()
                                    .font(FontId::monospace(13.0))
                                    .text_color(Palette::TEXT_PRIMARY),
                            );
                        }
                    });
            }
        }
        ResponseTab::Headers => {
            if resp.headers.is_empty() {
                ui.add_space(12.0);
                ui.label(
                    RichText::new("No response headers returned.")
                        .color(Palette::TEXT_MUTED)
                        .italics(),
                );
            } else {
                egui::Frame::new()
                    .fill(Palette::CANVAS)
                    .stroke(Stroke::new(1.0, Palette::BORDER))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        let avail_w = ui.available_width();
                        TableBuilder::new(ui)
                            .id_salt("response_headers_table")
                            .striped(true)
                            .resizable(true)
                            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                            .column(
                                Column::initial((avail_w * 0.34).clamp(140.0, 280.0))
                                    .at_least(100.0),
                            )
                            .column(Column::remainder().at_least(160.0))
                            .header(22.0, |mut header| {
                                header.col(|ui| {
                                    ui.label(
                                        RichText::new("HEADER")
                                            .size(10.5)
                                            .strong()
                                            .color(Palette::TEXT_MUTED),
                                    );
                                });
                                header.col(|ui| {
                                    ui.label(
                                        RichText::new("VALUE")
                                            .size(10.5)
                                            .strong()
                                            .color(Palette::TEXT_MUTED),
                                    );
                                });
                            })
                            .body(|body| {
                                body.rows(24.0, resp.headers.len(), |mut row| {
                                    let (k, v) = &resp.headers[row.index()];
                                    row.col(|ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(k)
                                                    .font(FontId::monospace(12.0))
                                                    .strong()
                                                    .color(Palette::ACCENT_HOVER),
                                            )
                                            .selectable(true),
                                        );
                                    });
                                    row.col(|ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(v)
                                                    .font(FontId::monospace(12.0))
                                                    .color(Palette::TEXT_PRIMARY),
                                            )
                                            .selectable(true),
                                        );
                                    });
                                });
                            });
                    });
            }
        }
    }

    // Repaint smoothly while "Copied" feedback badge is active so it clears on time.
    if let Some(until) = *copied_until {
        let now = ui.ctx().input(|i| i.time);
        if now < until {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        } else {
            *copied_until = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_json_tokens_with_palette_colors() {
        let sample = r#"{"name": "pigeon", "count": 42, "ok": true, "meta": null}"#;
        let job = highlight_json(sample, f32::INFINITY);

        let color_of = |needle: &str| {
            job.sections
                .iter()
                .find(|s| &job.text[s.byte_range.start.0..s.byte_range.end.0] == needle)
                .map(|s| s.format.color)
        };

        assert_eq!(color_of("\"name\""), Some(Palette::SKY));
        assert_eq!(color_of("\"pigeon\""), Some(Palette::GREEN));
        assert_eq!(color_of("42"), Some(Palette::AMBER));
        assert_eq!(color_of("true"), Some(Palette::PURPLE));
        assert_eq!(color_of("null"), Some(Palette::PURPLE));
        assert_eq!(color_of("{"), Some(Palette::TEXT_MUTED));
        assert_eq!(color_of(":"), Some(Palette::TEXT_MUTED));
    }
}
