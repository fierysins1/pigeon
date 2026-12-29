#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod curl;
mod http_client;
mod interop;
mod models;
mod storage;
mod theme;
mod ui;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, RichText, Stroke, Vec2};
use egui_phosphor::regular as icons;
use image::imageops::FilterType;
use tokio::sync::mpsc as tokio_mpsc;

use crate::models::{
    ApiRequest, ApiResponse, Collection, Environment, HistoryEntry, HttpMethod, push_history_entry,
};
use crate::storage::{Storage, WorkspaceState};
use crate::theme::Palette;
use crate::ui::request_pane::{RequestTab, show_request_pane};
use crate::ui::response_pane::{CachedResponse, ResponseTab, show_response_pane};
use crate::ui::sidebar::{
    SidebarTab, show_environments_modal, show_import_curl_modal, show_import_postman_modal,
    show_sidebar,
};

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

struct HttpJob {
    seq: u64,
    request_id: String,
    request: ApiRequest,
    env: Option<Environment>,
    repaint_ctx: egui::Context,
}

struct ResponseMessage {
    seq: u64,
    request_id: String,
    executed_request: ApiRequest,
    response: ApiResponse,
}

/// Spawns a single lightweight OS thread running a `current_thread` Tokio runtime
/// and a single shared `reqwest::Client`.
fn spawn_http_worker(resp_tx: Sender<ResponseMessage>) -> tokio_mpsc::UnboundedSender<HttpJob> {
    let (job_tx, mut job_rx) = tokio_mpsc::unbounded_channel::<HttpJob>();

    std::thread::Builder::new()
        .name("pigeon-http".to_string())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("Failed to initialize single-threaded Tokio runtime");

            runtime.block_on(async move {
                let shared_client = http_client::build_shared_client();

                while let Some(job) = job_rx.recv().await {
                    let client = shared_client.clone();
                    let tx = resp_tx.clone();

                    tokio::spawn(async move {
                        let executed_request = job.request.clone();
                        let response =
                            http_client::execute_request(client, job.request, job.env).await;
                        let _ = tx.send(ResponseMessage {
                            seq: job.seq,
                            request_id: job.request_id,
                            executed_request,
                            response,
                        });
                        job.repaint_ctx.request_repaint();
                    });
                }
            });
        })
        .expect("Failed to spawn Pigeon HTTP worker thread");

    job_tx
}

struct PigeonApp {
    job_tx: tokio_mpsc::UnboundedSender<HttpJob>,
    storage: Storage,
    app_icon: Option<egui::TextureHandle>,
    url_input_id: egui::Id,
    filter_input_id: egui::Id,

    collections: Vec<Collection>,
    history: Vec<HistoryEntry>,
    environments: Vec<Environment>,
    active_env_id: Option<String>,
    selected_col: usize,
    selected_req: usize,

    responses: HashMap<String, CachedResponse>,
    is_loading: bool,
    active_request_seq: u64,
    rx: Receiver<ResponseMessage>,

    sidebar_tab: SidebarTab,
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
    show_import_postman_modal: bool,
    import_postman_input: String,
    import_postman_error: Option<String>,

    search_query: String,
    renaming_col_id: Option<String>,
    json_format_error: Option<String>,
    curl_copied_until: Option<f64>,
    copied_until: Option<f64>,
    status_toast: Option<(String, Color32, f64)>,
    save_error: Option<String>,
}

impl PigeonApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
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

        let (resp_tx, resp_rx) = mpsc::channel();
        let job_tx = spawn_http_worker(resp_tx);

        Self {
            job_tx,
            storage,
            app_icon,
            url_input_id: egui::Id::unique("pigeon_url_input"),
            filter_input_id: egui::Id::unique("pigeon_sidebar_filter"),
            collections: loaded.collections,
            history: loaded.history,
            environments: loaded.environments,
            active_env_id,
            selected_col,
            selected_req,
            responses: HashMap::new(),
            is_loading: false,
            active_request_seq: 0,
            rx: resp_rx,
            sidebar_tab: SidebarTab::Collections,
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
            show_import_postman_modal: false,
            import_postman_input: String::new(),
            import_postman_error: None,
            search_query: String::new(),
            renaming_col_id: None,
            json_format_error: None,
            curl_copied_until: None,
            copied_until: None,
            status_toast: None,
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

    fn persist_history(&mut self) {
        if let Err(err) = self.storage.save_history(&self.history) {
            self.save_error = Some(err);
        }
    }

    fn set_toast(&mut self, ctx: &egui::Context, msg: impl Into<String>, color: Color32) {
        let now = ctx.input(|i| i.time);
        self.status_toast = Some((msg.into(), color, now + 2.5));
    }

    fn focus_and_select_url(&self, ctx: &egui::Context) {
        let url_id = self.url_input_id;
        ctx.memory_mut(|m| m.request_focus(url_id));
        if let Some(req) = self.current_request()
            && let Some(mut state) = egui::text_edit::TextEditState::load(ctx, url_id)
        {
            let char_len = req.url.chars().count();
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(char_len),
                )));
            state.store(ctx, url_id);
        }
    }

    fn create_new_request(&mut self) {
        self.ensure_valid_selection();
        let c_idx = self.selected_col;
        let next_num = self.collections[c_idx].requests.len() + 1;
        self.collections[c_idx]
            .requests
            .push(ApiRequest::new(format!("New Request {next_num}")));
        self.selected_req = self.collections[c_idx].requests.len() - 1;
        self.sidebar_tab = SidebarTab::Collections;
        self.json_format_error = None;
    }

    /// Dispatches the active request to the single-threaded Tokio worker without blocking egui.
    fn send_current_request(&mut self, ctx: &egui::Context) {
        let Some(request) = self.current_request().cloned() else {
            return;
        };

        self.active_request_seq = self.active_request_seq.wrapping_add(1);
        let job = HttpJob {
            seq: self.active_request_seq,
            request_id: request.id.clone(),
            request,
            env: self.active_environment().cloned(),
            repaint_ctx: ctx.clone(),
        };

        self.is_loading = true;
        let _ = self.job_tx.send(job);
    }

    fn poll_responses(&mut self) {
        let mut history_dirty = false;
        while let Ok(msg) = self.rx.try_recv() {
            let entry = HistoryEntry::from_execution(msg.executed_request, &msg.response);
            push_history_entry(&mut self.history, entry);
            history_dirty = true;

            self.responses
                .insert(msg.request_id, CachedResponse::from(msg.response));
            if msg.seq == self.active_request_seq {
                self.is_loading = false;
            }
        }
        if history_dirty {
            self.persist_history();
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

        // --- Global Keyboard Shortcuts (consumed cleanly to avoid double handling) ---
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)) {
            trigger_send = true;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::L)) {
            self.focus_and_select_url(&ctx);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::N)) {
            self.create_new_request();
            self.focus_and_select_url(&ctx);
            dirty = true;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
            self.sidebar_tab = SidebarTab::Collections;
            ctx.memory_mut(|m| m.request_focus(self.filter_input_id));
        }

        // --- Left Sidebar ---
        let mut export_collection_idx: Option<usize> = None;
        let mut load_history_action: Option<(HistoryEntry, bool)> = None;
        let mut clear_history = false;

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
                    self.filter_input_id,
                    &mut self.sidebar_tab,
                    &mut self.collections,
                    &self.history,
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
                if outcome.open_import_postman_modal {
                    self.show_import_postman_modal = true;
                    self.import_postman_error = None;
                }
                if outcome.export_collection_idx.is_some() {
                    export_collection_idx = outcome.export_collection_idx;
                }
                if outcome.load_history_entry.is_some() {
                    load_history_action = outcome.load_history_entry;
                }
                if outcome.clear_history {
                    clear_history = true;
                }
                if outcome.selection_changed {
                    self.json_format_error = None;
                    dirty = true;
                }
            });

        if clear_history {
            self.history.clear();
            self.persist_history();
        }

        if let Some((entry, replay_now)) = load_history_action {
            self.ensure_valid_selection();
            let req = &mut self.collections[self.selected_col].requests[self.selected_req];
            let keep_id = req.id.clone();
            *req = entry.request;
            req.id = keep_id;
            self.json_format_error = None;
            dirty = true;
            if replay_now {
                trigger_send = true;
            }
        }

        if let Some(c_idx) = export_collection_idx
            && let Some(col) = self.collections.get(c_idx)
        {
            match interop::export_postman_v2_1(col) {
                Ok(json_out) => {
                    let safe_name: String = col
                        .name
                        .chars()
                        .map(|c| {
                            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                                c
                            } else {
                                '_'
                            }
                        })
                        .collect();
                    let default_file = format!(
                        "{}.postman_collection.json",
                        if safe_name.is_empty() {
                            "collection"
                        } else {
                            safe_name.as_str()
                        }
                    );
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(&default_file)
                        .add_filter("Postman Collection JSON", &["json"])
                        .save_file()
                    {
                        match std::fs::write(&path, format!("{json_out}\n")) {
                            Ok(()) => {
                                self.set_toast(
                                    &ctx,
                                    format!("Exported to {}", path.display()),
                                    Palette::GREEN,
                                );
                            }
                            Err(err) => {
                                self.set_toast(
                                    &ctx,
                                    format!("Export failed: {err}"),
                                    Palette::RED,
                                );
                            }
                        }
                    }
                }
                Err(err) => {
                    self.set_toast(&ctx, err, Palette::RED);
                }
            }
        }

        // --- Central Workspace ---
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

                            let gap = ui.spacing().item_spacing.x;
                            let send_w = 104.0;
                            let split_btn_w = 34.0;
                            let url_w =
                                (ui.available_width() - send_w - split_btn_w - gap * 2.0)
                                    .max(140.0);

                            let url_resp = ui
                                .add_sized(
                                    [url_w, 32.0],
                                    egui::TextEdit::singleline(&mut req.url)
                                        .id(self.url_input_id)
                                        .desired_width(url_w)
                                        .hint_text(
                                            "https://api.example.com/v1/resource or {{BASE_URL}}/posts",
                                        )
                                        .font(FontId::monospace(13.5))
                                        .text_color(Palette::TEXT_PRIMARY),
                                )
                                .on_hover_text(
                                    "Request URL (Ctrl+L) — press Enter to send, or paste a cURL command",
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
                                    req.body_mode = parsed.body_mode;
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
                                .on_hover_text("Send request (Ctrl+Enter)")
                                .clicked()
                            };

                            if send_clicked {
                                trigger_send = true;
                            }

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

                // Brief status toast / storage warning (only repaints while active)
                if let Some((msg, color, until)) = self.status_toast.clone() {
                    let now = ctx.input(|i| i.time);
                    if now < until {
                        ui.add_space(4.0);
                        ui.label(RichText::new(msg).size(11.5).color(color));
                        ctx.request_repaint_after(std::time::Duration::from_millis(250));
                    } else {
                        self.status_toast = None;
                    }
                } else if let Some(err) = self.save_error.as_deref() {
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
            self.sidebar_tab = SidebarTab::Collections;
            self.json_format_error = None;
            dirty = true;
        }

        // --- Import Postman v2.1 Modal ---
        if let Some(imported_col) = show_import_postman_modal(
            &ctx,
            &mut self.show_import_postman_modal,
            &mut self.import_postman_input,
            &mut self.import_postman_error,
        ) {
            let count = imported_col.requests.len();
            let name = imported_col.name.clone();
            self.collections.push(imported_col);
            self.selected_col = self.collections.len() - 1;
            self.selected_req = 0;
            self.sidebar_tab = SidebarTab::Collections;
            self.json_format_error = None;
            self.set_toast(
                &ctx,
                format!("Imported '{name}' ({count} requests)"),
                Palette::GREEN,
            );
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
    let tex = ctx.load_texture("pigeon_app_icon", color_image, egui::TextureOptions::LINEAR);
    // Temporary `img` and `color_image` RGBA buffers are dropped immediately on return.
    Some(tex)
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
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        ..Default::default()
    };

    eframe::run_native(
        "Pigeon",
        native_options,
        Box::new(move |cc| {
            theme::apply_pigeon_theme(&cc.egui_ctx);
            theme::apply_custom_fonts(&cc.egui_ctx);
            Ok(Box::new(PigeonApp::new(cc)))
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
