mod curl;
mod http_client;
mod models;
mod storage;
mod theme;
mod ui;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, RichText, Stroke, Vec2};
use egui_phosphor::regular as icons;
use image::imageops::FilterType;

use crate::models::{ApiRequest, ApiResponse, Collection, Environment, HttpMethod};
use crate::storage::{Storage, WorkspaceState};
use crate::theme::Palette;
use crate::ui::request_pane::{RequestTab, show_request_pane};
use crate::ui::response_pane::{CachedResponse, ResponseTab, show_response_pane};
use crate::ui::sidebar::{show_environments_modal, show_import_curl_modal, show_sidebar};

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

struct ResponseMessage {
    seq: u64,
    request_id: String,
    response: ApiResponse,
}

struct PigeonApp {
    runtime: tokio::runtime::Runtime,
    http_client: reqwest::Client,
    storage: Storage,
    app_icon: Option<egui::TextureHandle>,

    collections: Vec<Collection>,
    environments: Vec<Environment>,
    active_env_id: Option<String>,
    selected_col: usize,
    selected_req: usize,

    responses: HashMap<String, CachedResponse>,
    is_loading: bool,
    active_request_seq: u64,
    tx: Sender<ResponseMessage>,
    rx: Receiver<ResponseMessage>,

    request_tab: RequestTab,
    response_tab: ResponseTab,
    show_auth_secrets: bool,
    show_raw_body: bool,
    split_side_by_side: bool,

    show_env_modal: bool,
    editing_env_idx: usize,
    show_import_curl_modal: bool,
    import_curl_input: String,
    import_curl_error: Option<String>,
    search_query: String,
    renaming_col_id: Option<String>,
    json_format_error: Option<String>,
    curl_copied_until: Option<f64>,
    copied_until: Option<f64>,
    save_error: Option<String>,
}

impl PigeonApp {
    fn new(cc: &eframe::CreationContext<'_>, runtime: tokio::runtime::Runtime) -> Self {
        let storage = Storage::default_local();
        let loaded = storage.load_all();
        let app_icon = load_sidebar_icon_texture(&cc.egui_ctx);

        let (selected_col, selected_req) = resolve_initial_selection(
            &loaded.collections,
            loaded.workspace.selected_collection_id.as_deref(),
            loaded.workspace.selected_request_id.as_deref(),
        );

        let active_env_id = loaded
            .workspace
            .active_environment_id
            .filter(|id| loaded.environments.iter().any(|e| &e.id == id))
            .or_else(|| loaded.environments.first().map(|e| e.id.clone()));

        let http_client = reqwest::Client::builder()
            .user_agent("Pigeon/0.1 (Native Rust API Client)")
            .timeout(Duration::from_secs(60))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        let (tx, rx) = mpsc::channel();

        Self {
            runtime,
            http_client,
            storage,
            app_icon,
            collections: loaded.collections,
            environments: loaded.environments,
            active_env_id,
            selected_col,
            selected_req,
            responses: HashMap::new(),
            is_loading: false,
            active_request_seq: 0,
            tx,
            rx,
            request_tab: RequestTab::Params,
            response_tab: ResponseTab::Body,
            show_auth_secrets: false,
            show_raw_body: false,
            split_side_by_side: false,
            show_env_modal: false,
            editing_env_idx: 0,
            show_import_curl_modal: false,
            import_curl_input: String::new(),
            import_curl_error: None,
            search_query: String::new(),
            renaming_col_id: None,
            json_format_error: None,
            curl_copied_until: None,
            copied_until: None,
            save_error: None,
        }
    }

    fn active_environment(&self) -> Option<&Environment> {
        let id = self.active_env_id.as_deref()?;
        self.environments.iter().find(|e| e.id == id)
    }

    fn current_request(&self) -> Option<&ApiRequest> {
        self.collections
            .get(self.selected_col)
            .and_then(|c| c.requests.get(self.selected_req))
    }

    fn ensure_valid_selection(&mut self) {
        if self.collections.is_empty() {
            let mut col = Collection::new("My Collection");
            col.requests.push(ApiRequest::new("New Request"));
            self.collections.push(col);
            self.selected_col = 0;
            self.selected_req = 0;
            return;
        }
        if self.selected_col >= self.collections.len() {
            self.selected_col = self.collections.len() - 1;
        }
        if self.collections[self.selected_col].requests.is_empty() {
            self.collections[self.selected_col]
                .requests
                .push(ApiRequest::new("New Request"));
        }
        if self.selected_req >= self.collections[self.selected_col].requests.len() {
            self.selected_req = self.collections[self.selected_col].requests.len() - 1;
        }
    }

    fn persist(&mut self) {
        let workspace = WorkspaceState {
            active_environment_id: self.active_env_id.clone(),
            selected_collection_id: self.collections.get(self.selected_col).map(|c| c.id.clone()),
            selected_request_id: self.current_request().map(|r| r.id.clone()),
        };

        match self
            .storage
            .save_all(&self.collections, &self.environments, &workspace)
        {
            Ok(()) => self.save_error = None,
            Err(err) => self.save_error = Some(err),
        }
    }

    /// Spawns the active request asynchronously on the Tokio runtime without ever blocking egui.
    fn send_current_request(&mut self, ctx: &egui::Context) {
        let Some(request) = self.current_request().cloned() else {
            return;
        };

        self.active_request_seq = self.active_request_seq.wrapping_add(1);
        let seq = self.active_request_seq;
        let request_id = request.id.clone();
        let active_env = self.active_environment().cloned();
        let client = self.http_client.clone();
        let tx = self.tx.clone();
        let repaint_ctx = ctx.clone();

        self.is_loading = true;

        self.runtime.spawn(async move {
            let response = http_client::execute_request(client, request, active_env).await;
            let _ = tx.send(ResponseMessage {
                seq,
                request_id,
                response,
            });
            repaint_ctx.request_repaint();
        });
    }

    fn poll_responses(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            self.responses
                .insert(msg.request_id, CachedResponse::from(msg.response));
            if msg.seq == self.active_request_seq {
                self.is_loading = false;
            }
        }
    }
}

impl eframe::App for PigeonApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_responses();
        self.ensure_valid_selection();

        let ctx = ui.ctx().clone();
        let mut dirty = false;
        let mut trigger_send = false;

        // Global shortcut: Ctrl+Enter sends current request
        if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Enter)) {
            trigger_send = true;
        }

        // --- Left Sidebar (default 260px, resizable >= 220px, SURFACE fill) ---
        egui::Panel::left("pigeon_sidebar")
            .resizable(true)
            .default_size(260.0)
            .size_range(220.0..=420.0)
            .frame(
                egui::Frame::new()
                    .fill(Palette::SURFACE)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::same(12)),
            )
            .show(ui, |ui| {
                let outcome = show_sidebar(
                    ui,
                    self.app_icon.as_ref(),
                    &mut self.collections,
                    &self.environments,
                    &self.active_env_id,
                    &mut self.selected_col,
                    &mut self.selected_req,
                    &mut self.search_query,
                    &mut self.renaming_col_id,
                );
                if outcome.dirty {
                    dirty = true;
                }
                if outcome.open_env_modal {
                    self.show_env_modal = true;
                }
                if outcome.open_import_curl_modal {
                    self.show_import_curl_modal = true;
                    self.import_curl_error = None;
                }
                if outcome.selection_changed {
                    self.json_format_error = None;
                    dirty = true;
                }
            });

        // --- Central Workspace (CANVAS background + SURFACE cards) ---
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Palette::CANVAS)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::same(14)),
            )
            .show(ui, |ui| {
                let active_env_clone = self.active_environment().cloned();
                let current_req_id = self.collections[self.selected_col].requests
                    [self.selected_req]
                    .id
                    .clone();

                // --- Top URL & Send Bar ---
                egui::Frame::new()
                    .fill(Palette::SURFACE)
                    .stroke(Stroke::new(1.0, Palette::BORDER))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let req = &mut self.collections[self.selected_col].requests
                                [self.selected_req];

                            // HTTP Method Dropdown colored via theme::method_color
                            egui::ComboBox::from_id_salt("http_method_selector")
                                .width(88.0)
                                .selected_text(
                                    RichText::new(req.method.as_str())
                                        .font(FontId::monospace(13.0))
                                        .strong()
                                        .color(theme::method_color(req.method.as_str())),
                                )
                                .show_ui(ui, |ui| {
                                    for method in HttpMethod::ALL {
                                        let label = RichText::new(method.as_str())
                                            .font(FontId::monospace(13.0))
                                            .strong()
                                            .color(theme::method_color(method.as_str()));
                                        if ui
                                            .selectable_value(&mut req.method, method, label)
                                            .changed()
                                        {
                                            dirty = true;
                                        }
                                    }
                                });

                            // URL Input (fills remaining width minus Send & Layout buttons)
                            let gap = ui.spacing().item_spacing.x;
                            let send_w = 104.0;
                            let split_btn_w = 34.0;
                            let url_w =
                                (ui.available_width() - send_w - split_btn_w - gap * 2.0)
                                    .max(140.0);

                            let url_resp = ui.add_sized(
                                [url_w, 32.0],
                                egui::TextEdit::singleline(&mut req.url)
                                    .desired_width(url_w)
                                    .hint_text(
                                        "https://api.example.com/v1/resource or {{BASE_URL}}/posts",
                                    )
                                    .font(FontId::monospace(13.5))
                                    .text_color(Palette::TEXT_PRIMARY),
                            );
                            if url_resp.changed() {
                                if curl::looks_like_curl_command(&req.url)
                                    && let Ok(parsed) = curl::parse_curl(&req.url)
                                {
                                    req.method = parsed.method;
                                    req.url = parsed.url;
                                    req.params = parsed.params;
                                    req.headers = parsed.headers;
                                    req.auth = parsed.auth;
                                    req.body = parsed.body;
                                    if req.name.trim().is_empty()
                                        || req.name.starts_with("New Request")
                                    {
                                        req.name = parsed.name;
                                    }
                                    self.json_format_error = None;
                                }
                                dirty = true;
                            }
                            if url_resp.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            {
                                trigger_send = true;
                            }

                            // Primary Accent Send Button (Palette::ACCENT fill + WHITE text)
                            let send_clicked = if self.is_loading {
                                egui::Frame::new()
                                    .fill(Palette::ACCENT.gamma_multiply(0.82))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::symmetric(10, 6))
                                    .show(ui, |ui| {
                                        ui.set_min_size(Vec2::new(send_w - 20.0, 20.0));
                                        ui.horizontal_centered(|ui| {
                                            ui.add(
                                                egui::Spinner::new()
                                                    .size(14.0)
                                                    .color(Color32::WHITE),
                                            );
                                            ui.label(
                                                RichText::new("Sending")
                                                    .strong()
                                                    .color(Color32::WHITE),
                                            );
                                        });
                                    });
                                false
                            } else {
                                ui.add_sized(
                                    [send_w, 32.0],
                                    egui::Button::new(
                                        RichText::new(format!(
                                            "{} Send",
                                            icons::PAPER_PLANE_RIGHT
                                        ))
                                        .strong()
                                        .color(Color32::WHITE),
                                    )
                                    .fill(Palette::ACCENT)
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(send_w, 32.0)),
                                )
                                .clicked()
                            };

                            if send_clicked {
                                trigger_send = true;
                            }

                            // Layout orientation toggle (Top/Bottom vs Left/Right)
                            let split_icon = if self.split_side_by_side {
                                icons::ROWS
                            } else {
                                icons::COLUMNS
                            };
                            let split_tip = if self.split_side_by_side {
                                "Switch to Top / Bottom split"
                            } else {
                                "Switch to Left / Right split"
                            };
                            let split_clicked = ui
                                .scope(|ui| {
                                    ui.spacing_mut().button_padding = Vec2::new(4.0, 4.0);
                                    ui.add_sized(
                                        [split_btn_w, 32.0],
                                        egui::Button::new(
                                            RichText::new(split_icon)
                                                .size(16.0)
                                                .color(Palette::TEXT_PRIMARY),
                                        )
                                        .fill(Palette::ELEVATED)
                                        .stroke(Stroke::new(1.0, Palette::BORDER))
                                        .min_size(Vec2::new(split_btn_w, 32.0)),
                                    )
                                    .on_hover_text(split_tip)
                                    .clicked()
                                })
                                .inner;

                            if split_clicked {
                                self.split_side_by_side = !self.split_side_by_side;
                            }
                        });
                    });

                if let Some(err) = self.save_error.as_deref() {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("Storage warning: {err}"))
                            .size(11.5)
                            .color(Palette::RED),
                    );
                }

                ui.add_space(10.0);

                // --- Main Split View: Request Pane & Response Pane ---
                let avail = ui.available_size();
                let pane_frame = egui::Frame::new()
                    .fill(Palette::SURFACE)
                    .stroke(Stroke::new(1.0, Palette::BORDER))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(12));

                let cached_resp = self.responses.get(&current_req_id);

                if self.split_side_by_side {
                    let gap = 10.0;
                    let half_w = ((avail.x - gap) * 0.5).max(200.0);
                    let full_h = avail.y.max(200.0);

                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(half_w, full_h),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                pane_frame.show(ui, |ui| {
                                    ui.set_min_size(Vec2::new(half_w - 24.0, full_h - 24.0));
                                    let req = &mut self.collections[self.selected_col].requests
                                        [self.selected_req];
                                    if show_request_pane(
                                        ui,
                                        req,
                                        active_env_clone.as_ref(),
                                        &mut self.request_tab,
                                        &mut self.show_auth_secrets,
                                        &mut self.json_format_error,
                                        &mut self.curl_copied_until,
                                    ) {
                                        dirty = true;
                                    }
                                });
                            },
                        );

                        ui.add_space(gap - 8.0);

                        ui.allocate_ui_with_layout(
                            Vec2::new(half_w, full_h),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                pane_frame.show(ui, |ui| {
                                    ui.set_min_size(Vec2::new(half_w - 24.0, full_h - 24.0));
                                    show_response_pane(
                                        ui,
                                        cached_resp,
                                        self.is_loading,
                                        &mut self.response_tab,
                                        &mut self.show_raw_body,
                                        &mut self.copied_until,
                                    );
                                });
                            },
                        );
                    });
                } else {
                    let gap = 10.0;
                    let top_h = ((avail.y - gap) * 0.48).max(160.0);
                    let bottom_h = (avail.y - gap - top_h).max(160.0);
                    let full_w = avail.x.max(240.0);

                    ui.allocate_ui_with_layout(
                        Vec2::new(full_w, top_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            pane_frame.show(ui, |ui| {
                                ui.set_min_size(Vec2::new(full_w - 24.0, top_h - 24.0));
                                let req = &mut self.collections[self.selected_col].requests
                                    [self.selected_req];
                                if show_request_pane(
                                    ui,
                                    req,
                                    active_env_clone.as_ref(),
                                    &mut self.request_tab,
                                    &mut self.show_auth_secrets,
                                    &mut self.json_format_error,
                                    &mut self.curl_copied_until,
                                ) {
                                    dirty = true;
                                }
                            });
                        },
                    );

                    ui.add_space(gap - 6.0);

                    ui.allocate_ui_with_layout(
                        Vec2::new(full_w, bottom_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            pane_frame.show(ui, |ui| {
                                ui.set_min_size(Vec2::new(full_w - 24.0, bottom_h - 24.0));
                                show_response_pane(
                                    ui,
                                    cached_resp,
                                    self.is_loading,
                                    &mut self.response_tab,
                                    &mut self.show_raw_body,
                                    &mut self.copied_until,
                                );
                            });
                        },
                    );
                }
            });

        // --- Environments Modal ---
        if show_environments_modal(
            &ctx,
            &mut self.show_env_modal,
            &mut self.environments,
            &mut self.active_env_id,
            &mut self.editing_env_idx,
        ) {
            dirty = true;
        }

        // --- Import cURL Modal ---
        if let Some(imported_req) = show_import_curl_modal(
            &ctx,
            &mut self.show_import_curl_modal,
            &mut self.import_curl_input,
            &mut self.import_curl_error,
        ) {
            self.ensure_valid_selection();
            let c_idx = self.selected_col;
            self.collections[c_idx].requests.push(imported_req);
            self.selected_req = self.collections[c_idx].requests.len() - 1;
            self.json_format_error = None;
            dirty = true;
        }

        if dirty {
            self.persist();
        }

        if trigger_send {
            self.send_current_request(&ctx);
        }
    }
}

fn load_viewport_icon() -> Option<Arc<egui::IconData>> {
    let img = image::load_from_memory(APP_ICON_PNG)
        .ok()?
        .resize_exact(64, 64, FilterType::Lanczos3)
        .into_rgba8();
    let (width, height) = img.dimensions();
    Some(Arc::new(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    }))
}

fn load_sidebar_icon_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let img = image::load_from_memory(APP_ICON_PNG)
        .ok()?
        .resize_exact(32, 32, FilterType::Lanczos3)
        .into_rgba8();
    let (width, height) = img.dimensions();
    let color_image =
        egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], img.as_raw());
    Some(ctx.load_texture("pigeon_app_icon", color_image, egui::TextureOptions::LINEAR))
}

fn resolve_initial_selection(
    collections: &[Collection],
    col_id: Option<&str>,
    req_id: Option<&str>,
) -> (usize, usize) {
    if collections.is_empty() {
        return (0, 0);
    }

    let c_idx = col_id
        .and_then(|id| collections.iter().position(|c| c.id == id))
        .unwrap_or(0);

    let r_idx = req_id
        .and_then(|id| collections[c_idx].requests.iter().position(|r| r.id == id))
        .unwrap_or(0);

    (c_idx, r_idx)
}

fn main() -> eframe::Result {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("Failed to initialize Tokio runtime");

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Pigeon — Offline-First API Client")
        .with_inner_size([1240.0, 820.0])
        .with_min_inner_size([840.0, 560.0]);

    if let Some(icon) = load_viewport_icon() {
        viewport = viewport.with_icon(icon);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "Pigeon",
        native_options,
        Box::new(move |cc| {
            theme::apply_pigeon_theme(&cc.egui_ctx);
            theme::apply_custom_fonts(&cc.egui_ctx);
            Ok(Box::new(PigeonApp::new(cc, runtime)))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_icon_decodes_cleanly() {
        let icon = load_viewport_icon().expect("assets/icon.png should decode cleanly");
        assert_eq!(icon.width, 64);
        assert_eq!(icon.height, 64);
        assert_eq!(icon.rgba.len(), (icon.width * icon.height * 4) as usize);
    }
}
