use egui::{Color32, CornerRadius, FontId, Margin, RichText, Stroke, Vec2};
use egui_phosphor::regular as icons;

use crate::models::{ApiRequest, Collection, Environment, HistoryEntry};
use crate::theme::{self, Palette};
use crate::ui::{icon_button, key_value_editor, method_badge, tab_button};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SidebarTab {
    #[default]
    Collections,
    History,
}

pub struct SidebarOutcome {
    pub dirty: bool,
    pub open_env_modal: bool,
    pub open_import_curl_modal: bool,
    pub open_import_postman_modal: bool,
    pub export_collection_idx: Option<usize>,
    pub load_history_entry: Option<(HistoryEntry, bool)>,
    pub clear_history: bool,
    pub selection_changed: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn show_sidebar(
    ui: &mut egui::Ui,
    app_icon: Option<&egui::TextureHandle>,
    filter_input_id: egui::Id,
    sidebar_tab: &mut SidebarTab,
    collections: &mut Vec<Collection>,
    history: &[HistoryEntry],
    environments: &[Environment],
    active_env_id: &Option<String>,
    selected_col: &mut usize,
    selected_req: &mut usize,
    search_query: &mut String,
    renaming_col_id: &mut Option<String>,
) -> SidebarOutcome {
    let mut outcome = SidebarOutcome {
        dirty: false,
        open_env_modal: false,
        open_import_curl_modal: false,
        open_import_postman_modal: false,
        export_collection_idx: None,
        load_history_entry: None,
        clear_history: false,
        selection_changed: false,
    };

    let sidebar_w = ui.available_width();

    // --- Brand Header with 20x20 App Icon ---
    ui.horizontal(|ui| {
        if let Some(tex) = app_icon {
            ui.add(
                egui::Image::new((tex.id(), Vec2::splat(20.0)))
                    .corner_radius(CornerRadius::same(4)),
            );
        }
        ui.label(
            RichText::new("PIGEON")
                .size(16.0)
                .strong()
                .color(Palette::TEXT_PRIMARY),
        );
    });

    ui.add_space(6.0);

    // --- Primary Actions: + New Request & New Collection ---
    ui.horizontal(|ui| {
        let gap = ui.spacing().item_spacing.x;
        let col_btn_w = 34.0;
        let req_btn_w = (sidebar_w - col_btn_w - gap).max(96.0);

        let new_req_btn = egui::Button::new(
            RichText::new(format!("{} New Request", icons::PLUS))
                .size(13.0)
                .strong()
                .color(Color32::WHITE),
        )
        .fill(Palette::ACCENT)
        .stroke(Stroke::NONE)
        .truncate()
        .min_size(Vec2::new(req_btn_w, 30.0));

        if ui
            .add_sized([req_btn_w, 30.0], new_req_btn)
            .on_hover_text("New Request (Ctrl+N)")
            .clicked()
        {
            if collections.is_empty() {
                collections.push(Collection::new("My Collection"));
                *selected_col = 0;
            }
            let c_idx = (*selected_col).min(collections.len() - 1);
            let next_num = collections[c_idx].requests.len() + 1;
            collections[c_idx]
                .requests
                .push(ApiRequest::new(format!("New Request {next_num}")));
            *selected_col = c_idx;
            *selected_req = collections[c_idx].requests.len() - 1;
            *sidebar_tab = SidebarTab::Collections;
            outcome.dirty = true;
            outcome.selection_changed = true;
        }

        let new_col_clicked = ui
            .scope(|ui| {
                ui.spacing_mut().button_padding = Vec2::new(4.0, 4.0);
                let new_col_btn = egui::Button::new(
                    RichText::new(icons::FOLDER_PLUS)
                        .size(15.0)
                        .color(Palette::TEXT_PRIMARY),
                )
                .fill(Palette::ELEVATED)
                .stroke(Stroke::new(1.0, Palette::BORDER))
                .min_size(Vec2::new(col_btn_w, 30.0));

                ui.add_sized([col_btn_w, 30.0], new_col_btn)
                    .on_hover_text("New Collection")
                    .clicked()
            })
            .inner;

        if new_col_clicked {
            let next_num = collections.len() + 1;
            let mut col = Collection::new(format!("Collection {next_num}"));
            col.requests.push(ApiRequest::new("New Request"));
            collections.push(col);
            *selected_col = collections.len() - 1;
            *selected_req = 0;
            *sidebar_tab = SidebarTab::Collections;
            outcome.dirty = true;
            outcome.selection_changed = true;
        }
    });

    ui.add_space(4.0);

    // --- Import Row: cURL + Postman v2.1 ---
    ui.horizontal(|ui| {
        let gap = ui.spacing().item_spacing.x;
        let half_w = ((sidebar_w - gap) * 0.5).max(80.0);

        let import_curl_btn = egui::Button::new(
            RichText::new(format!("{} cURL", icons::TERMINAL))
                .size(12.0)
                .color(Palette::TEXT_PRIMARY),
        )
        .truncate()
        .min_size(Vec2::new(half_w, 28.0));

        if ui
            .add_sized([half_w, 28.0], import_curl_btn)
            .on_hover_text("Import a request from a cURL command")
            .clicked()
        {
            outcome.open_import_curl_modal = true;
        }

        let import_postman_btn = egui::Button::new(
            RichText::new(format!("{} Postman", icons::DOWNLOAD_SIMPLE))
                .size(12.0)
                .color(Palette::TEXT_PRIMARY),
        )
        .truncate()
        .min_size(Vec2::new(half_w, 28.0));

        if ui
            .add_sized([half_w, 28.0], import_postman_btn)
            .on_hover_text("Import Postman Collection v2.1 JSON")
            .clicked()
        {
            outcome.open_import_postman_modal = true;
        }
    });

    ui.add_space(4.0);

    // --- Active Environment Button ---
    let active_env_name = active_env_id
        .as_ref()
        .and_then(|id| environments.iter().find(|e| &e.id == id))
        .map(|e| e.name.as_str())
        .unwrap_or("No Environment");

    let env_btn = egui::Button::new(
        RichText::new(format!("{}  Environments · {active_env_name}", icons::GEAR))
            .size(12.5)
            .color(Palette::TEXT_PRIMARY),
    )
    .fill(Palette::ELEVATED)
    .stroke(Stroke::new(1.0, Palette::BORDER))
    .truncate()
    .min_size(Vec2::new(sidebar_w, 28.0));

    if ui
        .add_sized([sidebar_w, 28.0], env_btn)
        .on_hover_text("Edit environments and {{VARIABLE}} values")
        .clicked()
    {
        outcome.open_env_modal = true;
    }

    ui.add_space(6.0);

    // --- Collections / History Tab Switcher ---
    let hist_label = if history.is_empty() {
        format!("{} History", icons::CLOCK_COUNTER_CLOCKWISE)
    } else {
        format!("{} History ({})", icons::CLOCK_COUNTER_CLOCKWISE, history.len())
    };
    ui.horizontal(|ui| {
        if tab_button(
            ui,
            "Collections",
            *sidebar_tab == SidebarTab::Collections,
        )
        .clicked()
        {
            *sidebar_tab = SidebarTab::Collections;
        }
        if tab_button(ui, &hist_label, *sidebar_tab == SidebarTab::History).clicked() {
            *sidebar_tab = SidebarTab::History;
        }
    });

    ui.add_space(4.0);

    match *sidebar_tab {
        SidebarTab::Collections => {
            // --- Filter Input (explicit ID for Ctrl+F focus) ---
            ui.add_sized(
                [sidebar_w, 28.0],
                egui::TextEdit::singleline(search_query)
                    .id(filter_input_id)
                    .desired_width(sidebar_w)
                    .hint_text(format!("{} Filter requests...", icons::MAGNIFYING_GLASS))
                    .font(FontId::proportional(12.5)),
            )
            .on_hover_text("Filter requests (Ctrl+F)");

            ui.add_space(4.0);
            ui.separator();
            ui.add_space(2.0);

            show_collections_tree(
                ui,
                collections,
                selected_col,
                selected_req,
                search_query,
                renaming_col_id,
                &mut outcome,
            );
        }
        SidebarTab::History => {
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    ui.label(
                        RichText::new("RECENT REQUESTS")
                            .size(10.5)
                            .strong()
                            .color(Palette::TEXT_MUTED),
                    );
                },
                |ui| {
                    if !history.is_empty()
                        && icon_button(
                            ui,
                            icons::TRASH,
                            13.0,
                            Palette::TEXT_MUTED,
                            "Clear history",
                        )
                        .clicked()
                    {
                        outcome.clear_history = true;
                    }
                },
            );

            ui.add_space(2.0);
            ui.separator();
            ui.add_space(2.0);

            show_history_list(ui, history, &mut outcome);
        }
    }

    outcome
}

fn show_collections_tree(
    ui: &mut egui::Ui,
    collections: &mut Vec<Collection>,
    selected_col: &mut usize,
    selected_req: &mut usize,
    search_query: &str,
    renaming_col_id: &mut Option<String>,
    outcome: &mut SidebarOutcome,
) {
    let filter_lower = search_query.trim().to_lowercase();
    let mut add_req_to_col: Option<usize> = None;
    let mut delete_col_idx: Option<usize> = None;
    let mut delete_req_target: Option<(usize, usize)> = None;
    let mut duplicate_req_target: Option<(usize, usize)> = None;

    egui::ScrollArea::vertical()
        .id_salt("sidebar_collections_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let total_collections = collections.len();

            for (c_idx, col) in collections.iter_mut().enumerate() {
                let col_id = col.id.clone();
                let is_renaming = renaming_col_id.as_deref() == Some(col_id.as_str());

                ui.push_id(&col_id, |ui| {
                    let header_id = ui.make_persistent_id(format!("col_open_{col_id}"));
                    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
                        ui.ctx(),
                        header_id,
                        true,
                    );

                    let mut stop_renaming = false;
                    let mut start_renaming = false;
                    let mut toggle_renaming = false;

                    let header_resp = ui
                        .scope(|ui| {
                            egui::Sides::new().shrink_left().show(
                                ui,
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    let caret = if state.is_open() {
                                        icons::CARET_DOWN
                                    } else {
                                        icons::CARET_RIGHT
                                    };
                                    if icon_button(
                                        ui,
                                        caret,
                                        12.0,
                                        Palette::TEXT_MUTED,
                                        "Toggle collection",
                                    )
                                    .clicked()
                                    {
                                        state.toggle(ui);
                                    }

                                    if is_renaming {
                                        let edit_w = ui.available_width().max(60.0);
                                        let resp = ui.add_sized(
                                            [edit_w, 22.0],
                                            egui::TextEdit::singleline(&mut col.name)
                                                .desired_width(edit_w),
                                        );
                                        if resp.changed() {
                                            outcome.dirty = true;
                                        }
                                        if resp.lost_focus()
                                            || ui.input(|i| i.key_pressed(egui::Key::Enter))
                                        {
                                            stop_renaming = true;
                                        }
                                    } else {
                                        let title_resp = ui.add(
                                            egui::Label::new(
                                                RichText::new(&col.name)
                                                    .strong()
                                                    .size(12.5)
                                                    .color(Palette::TEXT_PRIMARY),
                                            )
                                            .truncate()
                                            .sense(egui::Sense::click()),
                                        );
                                        if title_resp.double_clicked() {
                                            start_renaming = true;
                                        } else if title_resp.clicked() {
                                            state.toggle(ui);
                                        }
                                    }
                                },
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 1.0;
                                    if total_collections > 1
                                        && icon_button(
                                            ui,
                                            icons::TRASH,
                                            13.0,
                                            Palette::TEXT_MUTED,
                                            "Delete collection",
                                        )
                                        .clicked()
                                    {
                                        delete_col_idx = Some(c_idx);
                                    }

                                    if icon_button(
                                        ui,
                                        icons::EXPORT,
                                        13.0,
                                        Palette::TEXT_MUTED,
                                        "Export as Postman v2.1 JSON",
                                    )
                                    .clicked()
                                    {
                                        outcome.export_collection_idx = Some(c_idx);
                                    }

                                    if icon_button(
                                        ui,
                                        icons::PLUS,
                                        13.0,
                                        Palette::ACCENT_HOVER,
                                        "Add request to collection",
                                    )
                                    .clicked()
                                    {
                                        add_req_to_col = Some(c_idx);
                                    }

                                    if icon_button(
                                        ui,
                                        icons::PENCIL_SIMPLE,
                                        12.5,
                                        Palette::TEXT_MUTED,
                                        "Rename collection",
                                    )
                                    .clicked()
                                    {
                                        toggle_renaming = true;
                                    }
                                },
                            );
                        })
                        .response;

                    if stop_renaming {
                        *renaming_col_id = None;
                    } else if start_renaming {
                        *renaming_col_id = Some(col_id.clone());
                    } else if toggle_renaming {
                        *renaming_col_id = if is_renaming {
                            None
                        } else {
                            Some(col_id.clone())
                        };
                    }

                    state.show_body_indented(&header_resp, ui, |ui| {
                        let req_count = col.requests.len();
                        for (r_idx, req) in col.requests.iter().enumerate() {
                            if !filter_lower.is_empty()
                                && !req.name.to_lowercase().contains(&filter_lower)
                                && !req.url.to_lowercase().contains(&filter_lower)
                                && !req.method.as_str().to_lowercase().contains(&filter_lower)
                            {
                                continue;
                            }

                            let is_selected = *selected_col == c_idx && *selected_req == r_idx;
                            let row_fill = if is_selected {
                                Palette::ACCENT_BG
                            } else {
                                Color32::TRANSPARENT
                            };
                            let row_stroke = if is_selected {
                                Stroke::new(1.0, Palette::ACCENT)
                            } else {
                                Stroke::NONE
                            };
                            let icon_tint = if is_selected {
                                Palette::TEXT_PRIMARY
                            } else {
                                Palette::TEXT_MUTED
                            };

                            let frame_resp = egui::Frame::new()
                                .fill(row_fill)
                                .stroke(row_stroke)
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::symmetric(6, 4))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    egui::Sides::new().shrink_left().show(
                                        ui,
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            method_badge(ui, req.method, true);

                                            let display_name = if req.name.trim().is_empty() {
                                                "Untitled"
                                            } else {
                                                req.name.as_str()
                                            };

                                            let label_resp = ui.add(
                                                egui::Label::new(
                                                    RichText::new(display_name)
                                                        .size(12.5)
                                                        .color(if is_selected {
                                                            Palette::TEXT_PRIMARY
                                                        } else {
                                                            Palette::TEXT_MUTED
                                                        }),
                                                )
                                                .truncate()
                                                .sense(egui::Sense::click()),
                                            );

                                            if label_resp.clicked() {
                                                *selected_col = c_idx;
                                                *selected_req = r_idx;
                                                outcome.selection_changed = true;
                                            }
                                        },
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = 2.0;
                                            if (req_count > 1 || total_collections > 1)
                                                && icon_button(
                                                    ui,
                                                    icons::TRASH,
                                                    13.0,
                                                    icon_tint,
                                                    "Delete request",
                                                )
                                                .clicked()
                                            {
                                                delete_req_target = Some((c_idx, r_idx));
                                            }

                                            if icon_button(
                                                ui,
                                                icons::COPY,
                                                13.0,
                                                icon_tint,
                                                "Duplicate request",
                                            )
                                            .clicked()
                                            {
                                                duplicate_req_target = Some((c_idx, r_idx));
                                            }
                                        },
                                    );
                                });

                            if frame_resp.response.interact(egui::Sense::click()).clicked() {
                                *selected_col = c_idx;
                                *selected_req = r_idx;
                                outcome.selection_changed = true;
                            }
                        }
                    });

                    ui.add_space(4.0);
                });
            }
        });

    if let Some(c_idx) = add_req_to_col {
        let next = collections[c_idx].requests.len() + 1;
        collections[c_idx]
            .requests
            .push(ApiRequest::new(format!("New Request {next}")));
        *selected_col = c_idx;
        *selected_req = collections[c_idx].requests.len() - 1;
        outcome.dirty = true;
        outcome.selection_changed = true;
    }

    if let Some((c_idx, r_idx)) = duplicate_req_target {
        let mut cloned = collections[c_idx].requests[r_idx].clone();
        cloned.id = crate::models::generate_id("req");
        cloned.name = format!("{} (Copy)", cloned.name);
        collections[c_idx].requests.insert(r_idx + 1, cloned);
        *selected_col = c_idx;
        *selected_req = r_idx + 1;
        outcome.dirty = true;
        outcome.selection_changed = true;
    }

    if let Some((c_idx, r_idx)) = delete_req_target {
        collections[c_idx].requests.remove(r_idx);
        if collections[c_idx].requests.is_empty() {
            collections[c_idx].requests.push(ApiRequest::new("New Request"));
        }
        clamp_selection(collections, selected_col, selected_req);
        outcome.dirty = true;
        outcome.selection_changed = true;
    }

    if let Some(c_idx) = delete_col_idx
        && collections.len() > 1
    {
        collections.remove(c_idx);
        clamp_selection(collections, selected_col, selected_req);
        outcome.dirty = true;
        outcome.selection_changed = true;
    }
}

fn show_history_list(
    ui: &mut egui::Ui,
    history: &[HistoryEntry],
    outcome: &mut SidebarOutcome,
) {
    if history.is_empty() {
        ui.add_space(12.0);
        ui.label(
            RichText::new("No requests sent yet.")
                .size(12.0)
                .color(Palette::TEXT_MUTED)
                .italics(),
        );
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("sidebar_history_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for entry in history {
                ui.push_id(&entry.id, |ui| {
                    let frame_resp = egui::Frame::new()
                        .fill(Palette::CANVAS)
                        .stroke(Stroke::new(1.0, Palette::BORDER))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(7, 5))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());

                            let mut load_clicked = false;
                            let mut replay_clicked = false;
                            egui::Sides::new().shrink_left().show(
                                ui,
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    method_badge(ui, entry.request.method, true);

                                    let url_display = if entry.request.url.trim().is_empty() {
                                        entry.request.name.as_str()
                                    } else {
                                        entry.request.url.as_str()
                                    };

                                    let resp = ui.add(
                                        egui::Label::new(
                                            RichText::new(url_display)
                                                .size(12.0)
                                                .color(Palette::TEXT_PRIMARY),
                                        )
                                        .truncate()
                                        .sense(egui::Sense::click()),
                                    );
                                    if resp.clicked() {
                                        load_clicked = true;
                                    }
                                },
                                |ui| {
                                    if icon_button(
                                        ui,
                                        icons::PLAY,
                                        12.5,
                                        Palette::ACCENT_HOVER,
                                        "Load & replay immediately",
                                    )
                                    .clicked()
                                    {
                                        replay_clicked = true;
                                    }
                                },
                            );

                            if replay_clicked {
                                outcome.load_history_entry = Some((entry.clone(), true));
                            } else if load_clicked {
                                outcome.load_history_entry = Some((entry.clone(), false));
                            }

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                match entry.status {
                                    Some(code) => {
                                        ui.label(
                                            RichText::new(format!("{code}"))
                                                .font(FontId::monospace(10.5))
                                                .strong()
                                                .color(theme::status_color(code)),
                                        );
                                    }
                                    None => {
                                        ui.label(
                                            RichText::new("ERR")
                                                .font(FontId::monospace(10.5))
                                                .strong()
                                                .color(Palette::RED),
                                        );
                                    }
                                }
                                ui.label(
                                    RichText::new(format!("{} ms", entry.duration_ms))
                                        .font(FontId::monospace(10.5))
                                        .color(Palette::TEXT_MUTED),
                                );
                                // Show HH:MM:SS portion compactly
                                let short_time = entry
                                    .timestamp
                                    .split_once(' ')
                                    .map_or(entry.timestamp.as_str(), |(_, t)| t);
                                ui.label(
                                    RichText::new(short_time)
                                        .font(FontId::monospace(10.5))
                                        .color(Palette::TEXT_MUTED),
                                );
                            });
                        });

                    if frame_resp.response.interact(egui::Sense::click()).clicked() {
                        outcome.load_history_entry = Some((entry.clone(), false));
                    }
                });
                ui.add_space(4.0);
            }
        });
}

fn clamp_selection(collections: &[Collection], selected_col: &mut usize, selected_req: &mut usize) {
    if collections.is_empty() {
        *selected_col = 0;
        *selected_req = 0;
        return;
    }
    if *selected_col >= collections.len() {
        *selected_col = collections.len() - 1;
    }
    let req_len = collections[*selected_col].requests.len();
    if req_len == 0 {
        *selected_req = 0;
    } else if *selected_req >= req_len {
        *selected_req = req_len - 1;
    }
}

/// Renders the Environments Editor modal window. Returns `true` if any environment data changed.
pub fn show_environments_modal(
    ctx: &egui::Context,
    open: &mut bool,
    environments: &mut Vec<Environment>,
    active_env_id: &mut Option<String>,
    editing_env_idx: &mut usize,
) -> bool {
    if !*open {
        return false;
    }

    let mut dirty = false;
    let mut keep_open = *open;

    egui::Window::new(format!("{}  Environments", icons::GEAR))
        .open(&mut keep_open)
        .collapsible(false)
        .resizable(true)
        .default_size(Vec2::new(680.0, 440.0))
        .min_size(Vec2::new(520.0, 340.0))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            egui::Frame::window(&ctx.global_style())
                .fill(Palette::SURFACE)
                .stroke(Stroke::new(1.0, Palette::BORDER))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14)),
        )
        .show(ctx, |ui| {
            ui.label(
                RichText::new(
                    "Use {{VARIABLE}} syntax in URLs, Query Params, Headers, Auth, and Bodies.",
                )
                .size(12.0)
                .color(Palette::TEXT_MUTED),
            );
            ui.add_space(10.0);

            ui.columns(2, |columns| {
                let left = &mut columns[0];
                left.set_max_width(220.0);

                egui::Sides::new().shrink_left().show(
                    left,
                    |ui| {
                        ui.label(
                            RichText::new("ENVIRONMENTS")
                                .size(11.0)
                                .strong()
                                .color(Palette::TEXT_MUTED),
                        );
                    },
                    |ui| {
                        if ui
                            .add(egui::Button::new(
                                RichText::new(format!("{} New", icons::PLUS))
                                    .size(11.5)
                                    .color(Palette::TEXT_PRIMARY),
                            ))
                            .clicked()
                        {
                            let num = environments.len() + 1;
                            let env = Environment::new(format!("Environment {num}"));
                            environments.push(env);
                            *editing_env_idx = environments.len() - 1;
                            dirty = true;
                        }
                    },
                );

                left.add_space(6.0);

                let none_active = active_env_id.is_none();
                let none_icon = if none_active {
                    icons::CHECK_CIRCLE
                } else {
                    icons::CIRCLE
                };
                let left_w = left.available_width();
                if left
                    .add_sized(
                        [left_w, 28.0],
                        egui::Button::new(
                            RichText::new(format!("{none_icon}  No Active Environment"))
                                .size(12.0)
                                .color(if none_active {
                                    Palette::TEXT_PRIMARY
                                } else {
                                    Palette::TEXT_MUTED
                                }),
                        )
                        .fill(if none_active {
                            Palette::HOVER
                        } else {
                            Palette::CANVAS
                        })
                        .truncate()
                        .min_size(Vec2::new(left_w, 28.0)),
                    )
                    .clicked()
                {
                    *active_env_id = None;
                    dirty = true;
                }

                left.add_space(6.0);

                let mut delete_env_idx: Option<usize> = None;

                egui::ScrollArea::vertical()
                    .id_salt("env_list_scroll")
                    .show(left, |ui| {
                        for (idx, env) in environments.iter().enumerate() {
                            let is_editing = *editing_env_idx == idx;
                            let is_active = active_env_id.as_deref() == Some(env.id.as_str());

                            let fill = if is_editing {
                                Palette::ACCENT_BG
                            } else {
                                Palette::CANVAS
                            };
                            let stroke = if is_editing {
                                Stroke::new(1.0, Palette::ACCENT)
                            } else {
                                Stroke::new(1.0, Palette::BORDER)
                            };

                            egui::Frame::new()
                                .fill(fill)
                                .stroke(stroke)
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::symmetric(8, 5))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    egui::Sides::new().shrink_left().show(
                                        ui,
                                        |ui| {
                                            let marker = if is_active {
                                                icons::CHECK_CIRCLE
                                            } else {
                                                icons::CIRCLE
                                            };
                                            let marker_color = if is_active {
                                                Palette::GREEN
                                            } else {
                                                Palette::TEXT_MUTED
                                            };
                                            if icon_button(
                                                ui,
                                                marker,
                                                14.0,
                                                marker_color,
                                                "Set as active environment",
                                            )
                                            .clicked()
                                            {
                                                *active_env_id = Some(env.id.clone());
                                                dirty = true;
                                            }

                                            if ui
                                                .add(
                                                    egui::Label::new(
                                                        RichText::new(&env.name)
                                                            .color(Palette::TEXT_PRIMARY)
                                                            .size(12.5),
                                                    )
                                                    .truncate()
                                                    .sense(egui::Sense::click()),
                                                )
                                                .clicked()
                                            {
                                                *editing_env_idx = idx;
                                            }
                                        },
                                        |ui| {
                                            if icon_button(
                                                ui,
                                                icons::TRASH,
                                                13.0,
                                                Palette::RED,
                                                "Delete environment",
                                            )
                                            .clicked()
                                            {
                                                delete_env_idx = Some(idx);
                                            }
                                        },
                                    );
                                });
                            ui.add_space(4.0);
                        }
                    });

                if let Some(idx) = delete_env_idx {
                    let removed = environments.remove(idx);
                    if active_env_id.as_deref() == Some(removed.id.as_str()) {
                        *active_env_id = environments.first().map(|e| e.id.clone());
                    }
                    if *editing_env_idx >= environments.len() && !environments.is_empty() {
                        *editing_env_idx = environments.len() - 1;
                    }
                    dirty = true;
                }

                let right = &mut columns[1];
                if let Some(env) = environments.get_mut(*editing_env_idx) {
                    let is_active = active_env_id.as_deref() == Some(env.id.as_str());

                    right.horizontal(|ui| {
                        ui.label(RichText::new("Name:").color(Palette::TEXT_MUTED));
                        let name_w = (ui.available_width() - 96.0).max(100.0);
                        if ui
                            .add_sized(
                                [name_w, 26.0],
                                egui::TextEdit::singleline(&mut env.name).desired_width(name_w),
                            )
                            .changed()
                        {
                            dirty = true;
                        }

                        if is_active {
                            egui::Frame::new()
                                .fill(Palette::GREEN.gamma_multiply(0.16))
                                .stroke(Stroke::new(1.0, Palette::GREEN.gamma_multiply(0.45)))
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("Active")
                                            .size(11.5)
                                            .strong()
                                            .color(Palette::GREEN),
                                    );
                                });
                        } else if ui
                            .add(
                                egui::Button::new(RichText::new("Set Active").size(11.5))
                                    .fill(Palette::ELEVATED),
                            )
                            .clicked()
                        {
                            *active_env_id = Some(env.id.clone());
                            dirty = true;
                        }
                    });

                    right.add_space(8.0);
                    right.separator();
                    right.add_space(6.0);

                    if key_value_editor(
                        right,
                        "env_vars_table",
                        &mut env.variables,
                        "VARIABLE_NAME",
                        "value",
                        "Add Variable",
                    ) {
                        dirty = true;
                    }
                } else {
                    right.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new("Create an environment on the left to define variables.")
                                .color(Palette::TEXT_MUTED),
                        );
                    });
                }
            });
        });

    *open = keep_open;
    dirty
}

/// Renders the Import cURL modal window. Returns `Some(ApiRequest)` when a cURL command is imported.
pub fn show_import_curl_modal(
    ctx: &egui::Context,
    open: &mut bool,
    curl_input: &mut String,
    error_msg: &mut Option<String>,
) -> Option<ApiRequest> {
    if !*open {
        return None;
    }

    let mut imported: Option<ApiRequest> = None;
    let mut keep_open = *open;
    let mut close_requested = false;

    egui::Window::new(format!("{}  Import cURL", icons::TERMINAL))
        .open(&mut keep_open)
        .collapsible(false)
        .resizable(true)
        .default_size(Vec2::new(620.0, 380.0))
        .min_size(Vec2::new(460.0, 300.0))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            egui::Frame::window(&ctx.global_style())
                .fill(Palette::SURFACE)
                .stroke(Stroke::new(1.0, Palette::BORDER))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14)),
        )
        .show(ctx, |ui| {
            ui.label(
                RichText::new(
                    "Paste a cURL command (supports Chrome/Firefox DevTools, Unix \\ and Windows ^ multiline).",
                )
                .size(12.0)
                .color(Palette::TEXT_MUTED),
            );
            ui.add_space(8.0);

            let footer_h = if error_msg.is_some() { 68.0 } else { 44.0 };
            let editor_h = (ui.available_height() - footer_h).max(150.0);
            let editor_w = ui.available_width();

            egui::ScrollArea::both()
                .id_salt("import_curl_editor_scroll")
                .max_height(editor_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let resp = ui.add_sized(
                        [editor_w.max(200.0), editor_h],
                        egui::TextEdit::multiline(curl_input)
                            .code_editor()
                            .font(FontId::monospace(12.5))
                            .text_color(Palette::TEXT_PRIMARY)
                            .hint_text(
                                "curl -X POST 'https://api.example.com/v1/items' \\\n  -H 'Content-Type: application/json' \\\n  -d '{\"name\": \"pigeon\"}'",
                            )
                            .lock_focus(true),
                    );
                    if resp.changed() {
                        *error_msg = None;
                    }
                });

            if let Some(err) = error_msg.as_deref() {
                ui.add_space(6.0);
                ui.label(RichText::new(err).size(12.0).color(Palette::RED));
            }

            ui.add_space(10.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let import_btn = egui::Button::new(
                    RichText::new(format!("{} Import", icons::PLUS))
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(Palette::ACCENT)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(6));

                if ui.add(import_btn).clicked() {
                    match crate::curl::parse_curl(curl_input) {
                        Ok(req) => {
                            imported = Some(req);
                            curl_input.clear();
                            *error_msg = None;
                            close_requested = true;
                        }
                        Err(err) => {
                            *error_msg = Some(err);
                        }
                    }
                }

                if ui
                    .add(egui::Button::new(
                        RichText::new("Cancel").color(Palette::TEXT_PRIMARY),
                    ))
                    .clicked()
                {
                    *error_msg = None;
                    close_requested = true;
                }
            });
        });

    *open = keep_open && !close_requested;
    imported
}

/// Renders the Import Postman Collection v2.1 modal (file picker via `rfd` or JSON paste).
pub fn show_import_postman_modal(
    ctx: &egui::Context,
    open: &mut bool,
    json_input: &mut String,
    error_msg: &mut Option<String>,
) -> Option<Collection> {
    if !*open {
        return None;
    }

    let mut imported: Option<Collection> = None;
    let mut keep_open = *open;
    let mut close_requested = false;

    egui::Window::new(format!("{}  Import Postman Collection v2.1", icons::DOWNLOAD_SIMPLE))
        .open(&mut keep_open)
        .collapsible(false)
        .resizable(true)
        .default_size(Vec2::new(620.0, 400.0))
        .min_size(Vec2::new(460.0, 320.0))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            egui::Frame::window(&ctx.global_style())
                .fill(Palette::SURFACE)
                .stroke(Stroke::new(1.0, Palette::BORDER))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14)),
        )
        .show(ctx, |ui| {
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    ui.label(
                        RichText::new("Select a Postman v2.1 .json file or paste its JSON below.")
                            .size(12.0)
                            .color(Palette::TEXT_MUTED),
                    );
                },
                |ui| {
                    if ui
                        .add(egui::Button::new(
                            RichText::new(format!("{} Browse File...", icons::FOLDER_OPEN))
                                .size(12.0)
                                .color(Palette::TEXT_PRIMARY),
                        ))
                        .clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("Postman Collection JSON", &["json"])
                            .pick_file()
                    {
                        match std::fs::read_to_string(&path) {
                            Ok(contents) => {
                                *json_input = contents;
                                *error_msg = None;
                            }
                            Err(err) => {
                                *error_msg = Some(format!("Failed to read file: {err}"));
                            }
                        }
                    }
                },
            );

            ui.add_space(8.0);

            let footer_h = if error_msg.is_some() { 68.0 } else { 44.0 };
            let editor_h = (ui.available_height() - footer_h).max(160.0);
            let editor_w = ui.available_width();

            egui::ScrollArea::both()
                .id_salt("import_postman_editor_scroll")
                .max_height(editor_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let resp = ui.add_sized(
                        [editor_w.max(200.0), editor_h],
                        egui::TextEdit::multiline(json_input)
                            .code_editor()
                            .font(FontId::monospace(12.0))
                            .text_color(Palette::TEXT_PRIMARY)
                            .hint_text("{\n  \"info\": { \"name\": \"My API\", \"schema\": \"https://schema.getpostman.com/json/collection/v2.1.0/collection.json\" },\n  \"item\": [ ... ]\n}")
                            .lock_focus(true),
                    );
                    if resp.changed() {
                        *error_msg = None;
                    }
                });

            if let Some(err) = error_msg.as_deref() {
                ui.add_space(6.0);
                ui.label(RichText::new(err).size(12.0).color(Palette::RED));
            }

            ui.add_space(10.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let import_btn = egui::Button::new(
                    RichText::new(format!("{} Import Collection", icons::PLUS))
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(Palette::ACCENT)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(6));

                if ui.add(import_btn).clicked() {
                    match crate::interop::import_postman_v2_1(json_input) {
                        Ok(col) => {
                            imported = Some(col);
                            json_input.clear();
                            *error_msg = None;
                            close_requested = true;
                        }
                        Err(err) => {
                            *error_msg = Some(err);
                        }
                    }
                }

                if ui
                    .add(egui::Button::new(
                        RichText::new("Cancel").color(Palette::TEXT_PRIMARY),
                    ))
                    .clicked()
                {
                    *error_msg = None;
                    close_requested = true;
                }
            });
        });

    *open = keep_open && !close_requested;
    imported
}
