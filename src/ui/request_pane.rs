use egui::{Color32, FontId, RichText, Stroke};
use egui_phosphor::regular as icons;

use crate::http_client::substitute_variables;
use crate::models::{ApiRequest, AuthConfig, Environment, KeyValue};
use crate::theme::{self, Palette};
use crate::ui::{icon_button, key_value_editor, tab_button};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RequestTab {
    #[default]
    Params,
    Headers,
    Auth,
    Body,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AuthKind {
    None,
    Bearer,
    Basic,
    ApiKey,
}

impl AuthKind {
    fn from_config(cfg: &AuthConfig) -> Self {
        match cfg {
            AuthConfig::None => AuthKind::None,
            AuthConfig::Bearer { .. } => AuthKind::Bearer,
            AuthConfig::Basic { .. } => AuthKind::Basic,
            AuthConfig::ApiKey { .. } => AuthKind::ApiKey,
        }
    }

    fn label(self) -> &'static str {
        match self {
            AuthKind::None => "No Auth",
            AuthKind::Bearer => "Bearer Token",
            AuthKind::Basic => "Basic Auth",
            AuthKind::ApiKey => "API Key",
        }
    }
}

/// Renders the Request Pane (Name bar, Tabs for Params / Headers / Auth / Body, and tab content).
/// Returns `true` if the request was modified.
#[allow(clippy::too_many_arguments)]
pub fn show_request_pane(
    ui: &mut egui::Ui,
    request: &mut ApiRequest,
    active_env: Option<&Environment>,
    active_tab: &mut RequestTab,
    show_auth_secrets: &mut bool,
    json_format_error: &mut Option<String>,
    curl_copied_until: &mut Option<f64>,
) -> bool {
    let mut dirty = false;

    // --- Request Title, Variable Resolution Preview, & Copy as cURL ---
    let mut copy_as_curl = false;
    egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            ui.label(
                RichText::new(request.method.as_str())
                    .font(FontId::monospace(11.5))
                    .strong()
                    .color(theme::method_color(request.method.as_str())),
            );
            let name_resp = ui.add_sized(
                [220.0, 24.0],
                egui::TextEdit::singleline(&mut request.name)
                    .desired_width(220.0)
                    .hint_text("Request name...")
                    .font(FontId::proportional(13.0)),
            );
            if name_resp.changed() {
                dirty = true;
            }

            if request.url.contains("{{") {
                let resolved = substitute_variables(&request.url, active_env);
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("{} {resolved}", icons::ARROW_RIGHT))
                            .size(12.0)
                            .color(Palette::TEXT_MUTED),
                    )
                    .truncate(),
                )
                .on_hover_text("Resolved URL with active environment variables");
            }
        },
        |ui| {
            let now = ui.ctx().input(|i| i.time);
            let is_copied = curl_copied_until.is_some_and(|until| now < until);

            let (label, color) = if is_copied {
                (format!("{} Copied!", icons::CHECK), Palette::GREEN)
            } else {
                (format!("{} cURL", icons::TERMINAL), Palette::TEXT_PRIMARY)
            };

            // Subtle secondary button (uses theme's ELEVATED + BORDER + HOVER)
            if ui
                .add(egui::Button::new(
                    RichText::new(label).size(11.5).color(color),
                ))
                .on_hover_text("Copy as cURL")
                .clicked()
            {
                copy_as_curl = true;
            }
        },
    );

    if copy_as_curl {
        let now = ui.ctx().input(|i| i.time);
        let cmd = crate::curl::to_curl(request, active_env);
        ui.ctx().copy_text(cmd);
        *curl_copied_until = Some(now + 1.5);
    }

    if let Some(until) = *curl_copied_until {
        let now = ui.ctx().input(|i| i.time);
        if now < until {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        } else {
            *curl_copied_until = None;
        }
    }

    ui.add_space(4.0);

    // --- Tabs Strip ---
    let enabled_params = request
        .params
        .iter()
        .filter(|kv| kv.enabled && !kv.key.trim().is_empty())
        .count();
    let enabled_headers = request
        .headers
        .iter()
        .filter(|kv| kv.enabled && !kv.key.trim().is_empty())
        .count();

    let params_label = if enabled_params > 0 {
        format!("Params ({enabled_params})")
    } else {
        "Params".to_string()
    };
    let headers_label = if enabled_headers > 0 {
        format!("Headers ({enabled_headers})")
    } else {
        "Headers".to_string()
    };
    let auth_label = if request.auth.is_active() {
        "Auth •".to_string()
    } else {
        "Auth".to_string()
    };
    let body_label = if !request.body.trim().is_empty() {
        "Body •".to_string()
    } else {
        "Body".to_string()
    };

    ui.horizontal(|ui| {
        if tab_button(ui, &params_label, *active_tab == RequestTab::Params).clicked() {
            *active_tab = RequestTab::Params;
        }
        if tab_button(ui, &headers_label, *active_tab == RequestTab::Headers).clicked() {
            *active_tab = RequestTab::Headers;
        }
        if tab_button(ui, &auth_label, *active_tab == RequestTab::Auth).clicked() {
            *active_tab = RequestTab::Auth;
        }
        if tab_button(ui, &body_label, *active_tab == RequestTab::Body).clicked() {
            *active_tab = RequestTab::Body;
        }

        // Body toolbar controls aligned to the right when Body tab is active
        if *active_tab == RequestTab::Body {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("{} Clear", icons::TRASH))
                                .size(11.5)
                                .color(Palette::TEXT_MUTED),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::new(1.0, Palette::BORDER)),
                    )
                    .clicked()
                {
                    request.body.clear();
                    *json_format_error = None;
                    dirty = true;
                }

                // Secondary action button using theme's ELEVATED + BORDER + TEXT_PRIMARY + HOVER
                if ui
                    .add(egui::Button::new(
                        RichText::new(format!("{} Format JSON", icons::CODE))
                            .size(11.5)
                            .color(Palette::TEXT_PRIMARY),
                    ))
                    .clicked()
                {
                    let trimmed = request.body.trim();
                    if trimmed.is_empty() {
                        *json_format_error = None;
                    } else {
                        match serde_json::from_str::<serde_json::Value>(trimmed) {
                            Ok(val) => {
                                if let Ok(pretty) = serde_json::to_string_pretty(&val) {
                                    request.body = pretty;
                                    *json_format_error = None;
                                    dirty = true;
                                }
                            }
                            Err(err) => {
                                *json_format_error = Some(format!("Invalid JSON: {err}"));
                            }
                        }
                    }
                }
            });
        }
    });

    ui.separator();
    ui.add_space(4.0);

    // --- Tab Body ---
    match *active_tab {
        RequestTab::Params => {
            if key_value_editor(
                ui,
                "request_params_table",
                &mut request.params,
                "param_key",
                "value (supports {{VAR}})",
                "Add Param",
            ) {
                dirty = true;
            }
        }
        RequestTab::Headers => {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Presets:")
                        .size(11.0)
                        .color(Palette::TEXT_MUTED),
                );
                if ui
                    .add(egui::Button::new(
                        RichText::new(format!("{} JSON Content-Type", icons::PLUS))
                            .size(11.5)
                            .color(Palette::TEXT_PRIMARY),
                    ))
                    .clicked()
                {
                    upsert_header(&mut request.headers, "Content-Type", "application/json");
                    dirty = true;
                }
                if ui
                    .add(egui::Button::new(
                        RichText::new(format!("{} Bearer Token", icons::PLUS))
                            .size(11.5)
                            .color(Palette::TEXT_PRIMARY),
                    ))
                    .clicked()
                {
                    upsert_header(&mut request.headers, "Authorization", "Bearer {{API_TOKEN}}");
                    dirty = true;
                }
            });
            ui.add_space(4.0);

            if key_value_editor(
                ui,
                "request_headers_table",
                &mut request.headers,
                "Header-Name",
                "Header value (supports {{VAR}})",
                "Add Header",
            ) {
                dirty = true;
            }
        }
        RequestTab::Auth => {
            if show_auth_editor(ui, &mut request.auth, show_auth_secrets) {
                dirty = true;
            }
        }
        RequestTab::Body => {
            if let Some(err) = json_format_error.as_deref() {
                ui.label(RichText::new(err).size(11.5).color(Palette::RED));
                ui.add_space(4.0);
            }

            let avail = ui.available_size();
            egui::ScrollArea::both()
                .id_salt("request_body_editor_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let resp = ui.add_sized(
                        [avail.x.max(200.0), (avail.y - 6.0).max(120.0)],
                        egui::TextEdit::multiline(&mut request.body)
                            .code_editor()
                            .font(FontId::monospace(13.0))
                            .text_color(Palette::TEXT_PRIMARY)
                            .hint_text("{\n  \"key\": \"value\"\n}")
                            .lock_focus(true),
                    );
                    if resp.changed() {
                        *json_format_error = None;
                        dirty = true;
                    }
                });
        }
    }

    dirty
}

fn show_auth_editor(
    ui: &mut egui::Ui,
    auth: &mut AuthConfig,
    show_secrets: &mut bool,
) -> bool {
    let mut dirty = false;
    let current_kind = AuthKind::from_config(auth);
    let mut selected_kind = current_kind;

    egui::ScrollArea::vertical()
        .id_salt("request_auth_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Auth Type")
                        .size(12.5)
                        .color(Palette::TEXT_MUTED),
                );
                egui::ComboBox::from_id_salt("request_auth_type_selector")
                    .width(170.0)
                    .selected_text(auth.label())
                    .show_ui(ui, |ui| {
                        for kind in [
                            AuthKind::None,
                            AuthKind::Bearer,
                            AuthKind::Basic,
                            AuthKind::ApiKey,
                        ] {
                            ui.selectable_value(&mut selected_kind, kind, kind.label());
                        }
                    });

                if !matches!(auth, AuthConfig::None) {
                    let (eye_icon, tip) = if *show_secrets {
                        (icons::EYE_SLASH, "Hide secrets")
                    } else {
                        (icons::EYE, "Reveal secrets")
                    };
                    if icon_button(ui, eye_icon, 15.0, Palette::TEXT_MUTED, tip).clicked() {
                        *show_secrets = !*show_secrets;
                    }
                }
            });

            if selected_kind != current_kind {
                *auth = match selected_kind {
                    AuthKind::None => AuthConfig::None,
                    AuthKind::Bearer => AuthConfig::Bearer {
                        token: String::new(),
                    },
                    AuthKind::Basic => AuthConfig::Basic {
                        username: String::new(),
                        password: String::new(),
                    },
                    AuthKind::ApiKey => AuthConfig::ApiKey {
                        key: "X-API-Key".to_string(),
                        value: String::new(),
                        add_to_header: true,
                    },
                };
                dirty = true;
            }

            ui.add_space(10.0);

            let field_w = (ui.available_width() - 120.0).clamp(180.0, 440.0);
            let label_w = 88.0;

            match auth {
                AuthConfig::None => {
                    ui.label(
                        RichText::new("This request does not use authentication.")
                            .size(12.5)
                            .color(Palette::TEXT_MUTED)
                            .italics(),
                    );
                }
                AuthConfig::Bearer { token } => {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [label_w, 26.0],
                            egui::Label::new(
                                RichText::new("Token").color(Palette::TEXT_MUTED),
                            ),
                        );
                        if ui
                            .add_sized(
                                [field_w, 28.0],
                                egui::TextEdit::singleline(token)
                                    .desired_width(field_w)
                                    .password(!*show_secrets)
                                    .hint_text("{{API_TOKEN}} or raw JWT")
                                    .font(FontId::monospace(12.5)),
                            )
                            .changed()
                        {
                            dirty = true;
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Adds header Authorization: Bearer <token> (supports {{VARIABLE}}).",
                        )
                        .size(11.5)
                        .color(Palette::TEXT_MUTED),
                    );
                }
                AuthConfig::Basic { username, password } => {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [label_w, 26.0],
                            egui::Label::new(
                                RichText::new("Username").color(Palette::TEXT_MUTED),
                            ),
                        );
                        if ui
                            .add_sized(
                                [field_w, 28.0],
                                egui::TextEdit::singleline(username)
                                    .desired_width(field_w)
                                    .hint_text("username or {{API_USER}}")
                                    .font(FontId::monospace(12.5)),
                            )
                            .changed()
                        {
                            dirty = true;
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [label_w, 26.0],
                            egui::Label::new(
                                RichText::new("Password").color(Palette::TEXT_MUTED),
                            ),
                        );
                        if ui
                            .add_sized(
                                [field_w, 28.0],
                                egui::TextEdit::singleline(password)
                                    .desired_width(field_w)
                                    .password(!*show_secrets)
                                    .hint_text("password or {{API_PASS}}")
                                    .font(FontId::monospace(12.5)),
                            )
                            .changed()
                        {
                            dirty = true;
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Adds Base64-encoded Authorization: Basic header (supports {{VARIABLE}}).",
                        )
                        .size(11.5)
                        .color(Palette::TEXT_MUTED),
                    );
                }
                AuthConfig::ApiKey {
                    key,
                    value,
                    add_to_header,
                } => {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [label_w, 26.0],
                            egui::Label::new(RichText::new("Key").color(Palette::TEXT_MUTED)),
                        );
                        if ui
                            .add_sized(
                                [field_w, 28.0],
                                egui::TextEdit::singleline(key)
                                    .desired_width(field_w)
                                    .hint_text("X-API-Key or api_key")
                                    .font(FontId::monospace(12.5)),
                            )
                            .changed()
                        {
                            dirty = true;
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [label_w, 26.0],
                            egui::Label::new(RichText::new("Value").color(Palette::TEXT_MUTED)),
                        );
                        if ui
                            .add_sized(
                                [field_w, 28.0],
                                egui::TextEdit::singleline(value)
                                    .desired_width(field_w)
                                    .password(!*show_secrets)
                                    .hint_text("{{API_KEY}}")
                                    .font(FontId::monospace(12.5)),
                            )
                            .changed()
                        {
                            dirty = true;
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [label_w, 26.0],
                            egui::Label::new(RichText::new("Add to").color(Palette::TEXT_MUTED)),
                        );
                        if ui.radio_value(add_to_header, true, "Header").changed() {
                            dirty = true;
                        }
                        if ui.radio_value(add_to_header, false, "Query Params").changed() {
                            dirty = true;
                        }
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(if *add_to_header {
                            "Sends API key as an HTTP header (supports {{VARIABLE}})."
                        } else {
                            "Appends API key to the request query string (supports {{VARIABLE}})."
                        })
                        .size(11.5)
                        .color(Palette::TEXT_MUTED),
                    );
                }
            }
        });

    dirty
}

fn upsert_header(headers: &mut Vec<KeyValue>, key: &str, value: &str) {
    if let Some(existing) = headers
        .iter_mut()
        .find(|kv| kv.key.eq_ignore_ascii_case(key))
    {
        existing.enabled = true;
        existing.value = value.to_string();
    } else {
        headers.push(KeyValue::new(key, value));
    }
}
