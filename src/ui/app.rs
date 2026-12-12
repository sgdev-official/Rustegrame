//! Rustegrams GUI shell.

use std::time::Duration;

use eframe::egui::{self, Align, Align2, Color32, FontId, Layout, Rect, RichText, Sense, Vec2};

use crate::config::{paths, Settings, Theme};
use crate::telegram::auth::AuthState;
use crate::telegram::client::{Command, UiEvent, Worker};
use crate::telegram::models::{clock_time, relative_time, truncate, ChatKind, ChatSummary, MessageSummary};

use super::doodle;
use super::panels;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    All,
    Unread,
    Groups,
    Channels,
    Bots,
}

pub struct App {
    settings: Settings,
    theme: Theme,
    worker: Option<Worker>,
    auth: AuthState,
    ghost: bool,

    dialogs: Vec<ChatSummary>,
    open_chat: Option<String>,
    messages: Vec<MessageSummary>,
    has_more: bool,
    loading_older: bool,

    tab: Tab,
    search: String,
    draft: String,
    reply_to: Option<i32>,
    editing_id: Option<i32>,
    forward_msg: Option<i32>,

    show_settings: bool,
    show_theme: bool,
    settings_draft: Settings,
    theme_draft: Theme,
    keywords_buf: String,
    regexes_buf: String,

    login_phone: String,
    login_code: String,
    login_password: String,

    status: String,
    error: Option<String>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        paths::ensure_dirs();
        let settings = Settings::load();
        let theme = Theme::load();

        let mut app = Self {
            ghost: settings.ghost_mode,
            login_phone: settings.phone.clone(),
            settings_draft: settings.clone(),
            theme_draft: theme.clone(),
            keywords_buf: settings.mute_keywords.join("\n"),
            regexes_buf: settings.mute_regexes.join("\n"),
            settings,
            theme,
            worker: None,
            auth: AuthState::NeedsPhone,
            dialogs: Vec::new(),
            open_chat: None,
            messages: Vec::new(),
            has_more: false,
            loading_older: false,
            tab: Tab::All,
            search: String::new(),
            draft: String::new(),
            reply_to: None,
            editing_id: None,
            forward_msg: None,
            show_settings: false,
            show_theme: false,
            login_code: String::new(),
            login_password: String::new(),
            status: String::new(),
            error: None,
        };

        app.apply_theme(&cc.egui_ctx);
        if app.settings.api_configured() {
            app.start_worker(&cc.egui_ctx);
        }
        app
    }

    fn start_worker(&mut self, ctx: &egui::Context) {
        if self.worker.is_none() && self.settings.api_configured() {
            self.worker = Some(Worker::spawn(self.settings.clone(), ctx.clone()));
            self.status = "Connecting to Telegram…".to_string();
        }
    }

    fn send(&self, command: Command) {
        if let Some(worker) = &self.worker {
            worker.send(command);
        }
    }

    fn apply_theme(&self, ctx: &egui::Context) {
        let accent = self.theme.accent();
        let border = self.theme.border();
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = self.theme.bg();
        visuals.window_fill = self.theme.surface();
        visuals.extreme_bg_color = self.theme.bg();
        visuals.faint_bg_color = self.theme.surface_alt();
        visuals.override_text_color = Some(self.theme.text());
        visuals.selection.bg_fill = accent.gamma_multiply(0.35);
        visuals.selection.stroke = egui::Stroke::new(1.0_f32, accent);
        visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, border);
        visuals.widgets.inactive.weak_bg_fill = self.theme.surface_alt();
        visuals.widgets.inactive.bg_fill = self.theme.surface_alt();
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, border);
        visuals.widgets.hovered.weak_bg_fill = self.theme.surface_alt();
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, accent);
        visuals.widgets.active.weak_bg_fill = self.theme.surface();
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, self.theme.accent_alt());
        ctx.set_visuals(visuals);
        ctx.style_mut(|style| {
            style.spacing.item_spacing = egui::vec2(8.0, 6.0);
            style.spacing.button_padding = egui::vec2(10.0, 6.0);
        });
    }

    fn draw_frame(&mut self, ctx: &egui::Context) {
        self.poll_events();
        if self.worker.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        if self.settings.api_configured() && self.worker.is_none() {
            self.start_worker(ctx);
        }

        egui::TopBottomPanel::top("topbar")
            .frame(
                egui::Frame::none()
                    .fill(self.theme.surface())
                    .inner_margin(egui::Margin::symmetric(12.0, 8.0)),
            )
            .show(ctx, |ui| self.top_bar(ui));

        if let Some(error) = self.error.clone() {
            egui::TopBottomPanel::top("errorbar")
                .frame(
                    egui::Frame::none()
                        .fill(Color32::from_rgb(56, 12, 12))
                        .inner_margin(egui::Margin::symmetric(12.0, 6.0)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(error)
                                .size(12.0)
                                .color(Color32::from_rgb(255, 150, 150)),
                        );
                        if ui.small_button("Dismiss").clicked() {
                            self.error = None;
                        }
                    });
                });
        }

        if !self.settings.api_configured() {
            egui::CentralPanel::default()
                .frame(egui::Frame::none())
                .show(ctx, |ui| self.setup_screen(ui, ctx));
        } else if self.auth != AuthState::Authorized {
            egui::CentralPanel::default()
                .frame(egui::Frame::none())
                .show(ctx, |ui| self.login_screen(ui));
        } else {
            egui::SidePanel::left("chats")
                .resizable(true)
                .default_width(304.0)
                .width_range(252.0..=440.0)
                .frame(
                    egui::Frame::none()
                        .fill(self.theme.surface())
                        .inner_margin(egui::Margin::symmetric(8.0, 8.0)),
                )
                .show(ctx, |ui| self.sidebar(ui));

            egui::CentralPanel::default()
                .frame(egui::Frame::none())
                .show(ctx, |ui| self.chat_area(ui));
        }

        self.settings_window(ctx);
        self.theme_window(ctx);
        self.forward_window(ctx);
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Rustegrams")
                    .size(19.0)
                    .strong()
                    .color(self.theme.accent()),
            );
            ui.label(
                RichText::new("100% Rust")
                    .size(10.0)
                    .color(self.theme.text_muted()),
            );
            ui.add_space(12.0);
            if ui.button("Settings").clicked() {
                self.open_settings();
            }
            if ui.button("Theme").clicked() {
                self.theme_draft = self.theme.clone();
                self.show_theme = true;
            }
            let ghost_label = if self.settings.ghost_mode {
                "Ghost: ON"
            } else {
                "Ghost: OFF"
            };
            if ui.button(ghost_label).clicked() {
                self.toggle_global_ghost();
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let status = if self.status.is_empty() {
                    "idle".to_string()
                } else {
                    self.status.clone()
                };
                ui.label(
                    RichText::new(truncate(&status, 70))
                        .size(11.0)
                        .color(self.theme.text_muted()),
                );
                if self.ghost {
                    ui.label(
                        RichText::new("● offline")
                            .size(11.0)
                            .color(self.theme.accent()),
                    );
                }
            });
        });
    }

    fn setup_screen(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let rect = ui.max_rect();
        doodle::wallpaper(
            ui.painter(),
            rect,
            &self.theme,
            self.settings.show_doodle_wallpaper,
        );

        ui.vertical_centered(|ui| {
            ui.add_space(56.0);
            ui.set_max_width(520.0);
            ui.heading(
                RichText::new("Rustegrams")
                    .size(30.0)
                    .color(self.theme.accent()),
            );
            ui.label(
                RichText::new(
                    "A pure-Rust Telegram desktop client: no webview, no JavaScript, no Electron.",
                )
                .color(self.theme.text_muted()),
            );
            ui.add_space(18.0);
            ui.label("Create an application at my.telegram.org, then paste its credentials:");
            ui.horizontal(|ui| {
                ui.label("api_id");
                ui.add(egui::DragValue::new(&mut self.settings_draft.api_id).range(0..=99_999_999));
            });
            ui.horizontal(|ui| {
                ui.label("api_hash");
                ui.add(
                    egui::TextEdit::singleline(&mut self.settings_draft.api_hash)
                        .desired_width(320.0),
                );
            });
            ui.add_space(10.0);
            if ui
                .add(
                    egui::Button::new(RichText::new("Save credentials").color(Color32::BLACK))
                        .fill(self.theme.accent()),
                )
                .clicked()
            {
                self.settings_draft.sanitize();
                if self.settings_draft.api_configured() {
                    self.settings = self.settings_draft.clone();
                    let _ = self.settings.save();
                    self.start_worker(ctx);
                    self.status = "Credentials saved. Connecting…".to_string();
                } else {
                    self.error =
                        Some("api_id must be positive and api_hash must not be empty.".to_string());
                }
            }
            ui.add_space(12.0);
            ui.label(
                RichText::new("Your API credentials stay on this device in settings.toml.")
                    .size(11.0)
                    .color(self.theme.text_muted()),
            );
        });
    }

    fn login_screen(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        doodle::wallpaper(
            ui.painter(),
            rect,
            &self.theme,
            self.settings.show_doodle_wallpaper,
        );

        ui.vertical_centered(|ui| {
            ui.add_space(76.0);
            ui.set_max_width(420.0);
            ui.label(
                RichText::new("Sign in to Telegram")
                    .size(24.0)
                    .strong()
                    .color(self.theme.text()),
            );
            ui.add_space(10.0);

            match self.auth {
                AuthState::NeedsPhone => {
                    ui.label("Enter your phone number in international format.");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.login_phone)
                            .hint_text("+15551234567")
                            .desired_width(300.0),
                    );
                    ui.add_space(8.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Send login code").color(Color32::BLACK),
                            )
                            .fill(self.theme.accent()),
                        )
                        .clicked()
                    {
                        let phone = self.login_phone.trim().to_string();
                        if phone.is_empty() {
                            self.error = Some("Phone number is required.".to_string());
                        } else {
                            self.status = "Requesting login code…".to_string();
                            self.send(Command::RequestCode { phone });
                        }
                    }
                }
                AuthState::NeedsCode => {
                    ui.label("Telegram sent a login code to your account.");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.login_code)
                            .hint_text("12345")
                            .desired_width(200.0),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Sign in").color(Color32::BLACK),
                                )
                                .fill(self.theme.accent()),
                            )
                            .clicked()
                        {
                            let code = self.login_code.trim().to_string();
                            if !code.is_empty() {
                                self.send(Command::SubmitCode { code });
                            }
                        }
                        if ui.button("Back").clicked() {
                            self.auth = AuthState::NeedsPhone;
                        }
                    });
                }
                AuthState::NeedsPassword => {
                    ui.label("Two-step verification is enabled for this account.");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.login_password)
                            .password(true)
                            .hint_text("password")
                            .desired_width(300.0),
                    );
                    ui.add_space(8.0);
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Unlock").color(Color32::BLACK))
                                .fill(self.theme.accent()),
                        )
                        .clicked()
                    {
                        let password = self.login_password.clone();
                        if !password.is_empty() {
                            self.send(Command::SubmitPassword { password });
                        }
                    }
                    ui.label(
                        RichText::new(
                            "The password is sent directly to Telegram and never stored.",
                        )
                        .size(11.0)
                        .color(self.theme.text_muted()),
                    );
                }
                AuthState::Authorized => {
                    ui.label("Connected. Loading chats…");
                }
            }

            ui.add_space(14.0);
            if ui.button("Edit API credentials").clicked() {
                self.open_settings();
            }
        });
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search chats"));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let tabs = [
                (Tab::All, "All"),
                (Tab::Unread, "Unread"),
                (Tab::Groups, "Groups"),
                (Tab::Channels, "Channels"),
                (Tab::Bots, "Bots"),
            ];
            for (tab, label) in tabs {
                if ui.selectable_label(self.tab == tab, label).clicked() {
                    self.tab = tab;
                }
            }
        });
        ui.separator();

        let dialogs = self.filter_dialogs();
        let selected = self.open_chat.clone();
        let mut pick: Option<String> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if dialogs.is_empty() {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("No chats match this view.")
                                .color(self.theme.text_muted()),
                        );
                    });
                }
                for chat in &dialogs {
                    if self.chat_row(ui, chat, selected.as_deref() == Some(chat.id.as_str())) {
                        pick = Some(chat.id.clone());
                    }
                }
            });

        if let Some(id) = pick {
            self.open_chat = Some(id.clone());
            self.messages.clear();
            self.has_more = false;
            self.loading_older = false;
            self.editing_id = None;
            self.reply_to = None;
            self.draft.clear();
            self.send(Command::OpenChat {
                chat_id: id,
                limit: self.settings.history_page_size,
            });
        }
    }

    fn filter_dialogs(&self) -> Vec<ChatSummary> {
        let query = self.search.trim().to_lowercase();
        self.dialogs
            .iter()
            .filter(|chat| {
                let tab_ok = match self.tab {
                    Tab::All => true,
                    Tab::Unread => chat.unread > 0,
                    Tab::Groups => matches!(chat.kind, ChatKind::Group | ChatKind::Community),
                    Tab::Channels => matches!(chat.kind, ChatKind::Channel),
                    Tab::Bots => matches!(chat.kind, ChatKind::Bot),
                };
                let query_ok = query.is_empty() || chat.title.to_lowercase().contains(&query);
                tab_ok && query_ok
            })
            .cloned()
            .collect()
    }

    fn chat_row(&self, ui: &mut egui::Ui, chat: &ChatSummary, selected: bool) -> bool {
        let width = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 66.0), Sense::click());
        let painter = ui.painter();

        if selected {
            painter.rect_filled(rect, 12.0, self.theme.surface_alt());
            painter.rect_filled(
                Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())),
                1.5,
                self.theme.accent(),
            );
        } else if response.hovered() {
            painter.rect_filled(rect, 12.0, self.theme.surface());
        }

        if chat.pinned {
            painter.circle_filled(
                rect.left_top() + Vec2::new(7.0, 9.0),
                3.0,
                self.theme.accent_alt(),
            );
        }

        painter.text(
            rect.min + Vec2::new(16.0, 9.0),
            Align2::LEFT_TOP,
            truncate(&chat.title, 26),
            FontId::proportional(15.0),
            self.theme.text(),
        );

        let mut preview = chat.last_text.clone();
        if matches!(chat.kind, ChatKind::Bot) {
            preview = format!("bot · {preview}");
        }
        painter.text(
            rect.min + Vec2::new(16.0, 33.0),
            Align2::LEFT_TOP,
            truncate(&preview, 34),
            FontId::proportional(12.0),
            self.theme.text_muted(),
        );

        if !chat.pinned {
            painter.text(
                rect.right_top() + Vec2::new(-14.0, 11.0),
                Align2::RIGHT_TOP,
                relative_time(chat.last_secs),
                FontId::proportional(10.5),
                self.theme.text_muted(),
            );
        }

        if chat.unread > 0 {
            let center = rect.right_top() + Vec2::new(-18.0, 38.0);
            painter.circle_filled(center, 9.0, self.theme.accent());
            let text = if chat.unread > 99 {
                "99+".to_string()
            } else {
                chat.unread.to_string()
            };
            painter.text(
                center,
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(9.5),
                Color32::BLACK,
            );
        }

        response.clicked()
    }

    fn chat_area(&mut self, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        doodle::wallpaper(
            ui.painter(),
            rect,
            &self.theme,
            self.settings.show_doodle_wallpaper,
        );

        let Some(chat_id) = self.open_chat.clone() else {
            ui.allocate_ui_at_rect(rect, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(rect.height() * 0.34);
                    ui.label(
                        RichText::new("Select a chat")
                            .size(26.0)
                            .color(self.theme.text_muted()),
                    );
                    ui.label(
                        RichText::new("Ghost mode and the ad filter stay on locally.")
                            .size(12.0)
                            .color(self.theme.text_muted()),
                    );
                });
            });
            return;
        };

        let header_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 56.0));
        let composer_rect = Rect::from_min_max(
            egui::pos2(rect.left(), rect.bottom() - 84.0),
            rect.max,
        );
        let history_rect = Rect::from_min_max(
            egui::pos2(rect.left(), rect.top() + 56.0),
            egui::pos2(rect.right(), rect.bottom() - 84.0),
        );

        ui.allocate_ui_at_rect(header_rect, |ui| self.chat_header(ui, &chat_id));
        ui.allocate_ui_at_rect(history_rect, |ui| self.history(ui));
        ui.allocate_ui_at_rect(composer_rect, |ui| self.composer(ui));
    }

    fn chat_header(&mut self, ui: &mut egui::Ui, chat_id: &str) {
        let chat = self.dialogs.iter().find(|c| c.id == chat_id).cloned();
        let title = chat
            .as_ref()
            .map(|c| c.title.clone())
            .unwrap_or_else(|| "Chat".to_string());
        let kind = chat.as_ref().map(|c| c.kind.label()).unwrap_or("chat");

        ui.horizontal(|ui| {
            ui.add_space(14.0);
            ui.label(
                RichText::new(truncate(&title, 44))
                    .size(17.0)
                    .strong()
                    .color(self.theme.text()),
            );
            ui.label(
                RichText::new(kind)
                    .size(11.0)
                    .color(self.theme.text_muted()),
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(10.0);
                let is_ghost = self.is_chat_ghost(chat_id);
                if ui
                    .button(if is_ghost { "Ghost: ON" } else { "Ghost: OFF" })
                    .clicked()
                {
                    self.toggle_chat_ghost(chat_id);
                }
                if ui.button("Mark read").clicked() {
                    self.send(Command::MarkRead {
                        chat_id: chat_id.to_string(),
                    });
                }
                if ui.button("Reload").clicked() {
                    self.send(Command::OpenChat {
                        chat_id: chat_id.to_string(),
                        limit: self.settings.history_page_size,
                    });
                }
            });
        });
    }

    fn history(&mut self, ui: &mut egui::Ui) {
        let messages = self.messages.clone();
        let oldest = messages.first().map(|m| m.id);
        let page = self.settings.history_page_size;
        let has_more = self.has_more;
        let mut load_older = false;

        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if has_more && !messages.is_empty() {
                    ui.vertical_centered(|ui| {
                        let label = if self.loading_older {
                            "Loading older messages…"
                        } else {
                            "Load older messages"
                        };
                        if ui.button(label).clicked() {
                            load_older = true;
                        }
                    });
                    ui.add_space(6.0);
                }

                if messages.is_empty() {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("No messages loaded yet.")
                                .color(self.theme.text_muted()),
                        );
                    });
                }

                for message in &messages {
                    self.message_row(ui, message);
                }
            });

        if load_older && !self.loading_older {
            if let (Some(chat_id), Some(oldest_id)) = (self.open_chat.clone(), oldest) {
                self.loading_older = true;
                self.send(Command::LoadOlder {
                    chat_id,
                    oldest_id,
                    page,
                });
            }
        }
    }

    fn message_row(&mut self, ui: &mut egui::Ui, msg: &MessageSummary) {
        let outgoing = msg.outgoing;
        let align = if outgoing {
            Layout::right_to_left(Align::TOP)
        } else {
            Layout::left_to_right(Align::TOP)
        };

        ui.with_layout(align, |ui| {
            let fill = if outgoing {
                self.theme.bubble_out()
            } else {
                self.theme.bubble_in()
            };
            let mut frame = egui::Frame::none()
                .fill(fill)
                .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                .rounding(self.theme.bubble_radius);
            if outgoing {
                frame = frame.stroke(egui::Stroke::new(
                    1.0,
                    self.theme.accent().gamma_multiply(0.25),
                ));
            }

            let response = frame
                .show(ui, |ui| {
                    ui.set_max_width((ui.available_width() * 0.78).max(220.0));
                    ui.vertical(|ui| {
                        if !outgoing {
                            ui.label(
                                RichText::new(truncate(&msg.sender, 26))
                                    .size(10.5)
                                    .color(self.theme.accent_alt()),
                            );
                        }
                        if let Some(reply) = msg.reply_to {
                            ui.label(
                                RichText::new(format!("↳ reply #{reply}"))
                                    .size(10.0)
                                    .color(self.theme.text_muted()),
                            );
                        }
                        ui.label(
                            RichText::new(msg.preview())
                                .size(self.theme.font_size)
                                .color(self.theme.text()),
                        );
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(clock_time(msg.date_secs))
                                    .size(9.0)
                                    .color(self.theme.text_muted()),
                            );
                            if msg.edited {
                                ui.label(
                                    RichText::new("edited")
                                        .size(9.0)
                                        .color(self.theme.text_muted()),
                                );
                            }
                            if msg.reactions > 0 {
                                ui.label(
                                    RichText::new(format!("· 👍 {}", msg.reactions))
                                        .size(9.0)
                                        .color(self.theme.accent()),
                                );
                            }
                        });
                    });
                })
                .response;

            response.context_menu(|ui| self.message_menu(ui, msg));
        });
        ui.add_space(5.0);
    }

    fn message_menu(&mut self, ui: &mut egui::Ui, msg: &MessageSummary) {
        if ui.button("Reply").clicked() {
            self.reply_to = Some(msg.id);
            self.editing_id = None;
            ui.close_menu();
        }

        if msg.outgoing && ui.button("Edit").clicked() {
            self.editing_id = Some(msg.id);
            self.draft = msg.text.clone();
            self.reply_to = None;
            ui.close_menu();
        }

        if ui.button("Copy text").clicked() {
            let text = msg.text.clone();
            ui.output_mut(|out| out.copied_text = text);
            ui.close_menu();
        }

        ui.menu_button("React", |ui| {
            for emoji in ["👍", "❤️", "🔥", "😂", "🎉"] {
                if ui.button(emoji).clicked() {
                    if let Some(chat_id) = self.open_chat.clone() {
                        self.send(Command::React {
                            chat_id,
                            id: msg.id,
                            emoji: emoji.to_string(),
                        });
                    }
                    ui.close_menu();
                }
            }
        });

        if ui.button("Forward…").clicked() {
            self.forward_msg = Some(msg.id);
            ui.close_menu();
        }

        ui.menu_button("Delete", |ui| {
            ui.label(
                RichText::new("Delete for everyone?")
                    .size(11.0)
                    .color(self.theme.text_muted()),
            );
            if ui.button("Yes, delete").clicked() {
                if let Some(chat_id) = self.open_chat.clone() {
                    self.send(Command::DeleteMessage {
                        chat_id,
                        id: msg.id,
                    });
                }
                ui.close_menu();
            }
        });
    }

    fn composer(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);

        if let Some(id) = self.reply_to {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Replying to #{id}"))
                        .size(11.0)
                        .color(self.theme.text_muted()),
                );
                if ui.small_button("✕").clicked() {
                    self.reply_to = None;
                }
            });
        }

        if let Some(id) = self.editing_id {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Editing #{id}"))
                        .size(11.0)
                        .color(self.theme.accent_alt()),
                );
                if ui.small_button("✕").clicked() {
                    self.editing_id = None;
                    self.draft.clear();
                }
            });
        }

        ui.horizontal(|ui| {
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.draft)
                    .hint_text("Write a message…")
                    .margin(egui::Margin::symmetric(10.0, 8.0))
                    .desired_width(f32::INFINITY),
            );
            let label = if self.editing_id.is_some() {
                "Save"
            } else {
                "Send"
            };
            let send = ui
                .add(
                    egui::Button::new(RichText::new(label).color(Color32::BLACK))
                        .fill(self.theme.accent()),
                )
                .clicked();
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            if send || (enter && response.has_focus()) {
                self.submit();
            }
        });
    }

    fn submit(&mut self) {
        let text = self.draft.trim().to_string();
        if text.is_empty() {
            return;
        }
        let Some(chat_id) = self.open_chat.clone() else {
            return;
        };

        if let Some(id) = self.editing_id.take() {
            self.send(Command::EditMessage { chat_id, id, text });
        } else {
            let reply_to = self.reply_to.take();
            self.send(Command::SendMessage {
                chat_id,
                text,
                reply_to,
            });
        }
        self.draft.clear();
    }

    fn poll_events(&mut self) {
        let events = match &self.worker {
            Some(worker) => worker.drain(),
            None => return,
        };
        for event in events {
            self.handle_event(event);
        }
    }

    fn handle_event(&mut self, event: UiEvent) {
        match event {
            UiEvent::Auth(state) => {
                self.auth = state;
            }
            UiEvent::LoggedIn => {
                self.status = "Connected.".to_string();
                // Re-apply local privacy settings on the fresh session.
                self.send(Command::ApplySettings(Box::new(self.settings.clone())));
            }
            UiEvent::Dialogs(dialogs) => {
                self.dialogs = dialogs;
                self.sort_dialogs();
            }
            UiEvent::ChatHistory { chat_id, messages } => {
                if self.open_chat.as_deref() == Some(chat_id.as_str()) {
                    self.has_more = messages.len() >= self.settings.history_page_size;
                    self.messages = messages;
                    self.loading_older = false;
                }
            }
            UiEvent::OlderHistory { chat_id, messages } => {
                if self.open_chat.as_deref() == Some(chat_id.as_str()) {
                    let existing: std::collections::HashSet<i32> =
                        self.messages.iter().map(|m| m.id).collect();
                    let mut older: Vec<MessageSummary> = messages
                        .into_iter()
                        .filter(|m| !existing.contains(&m.id))
                        .collect();
                    let got = older.len();
                    older.extend(std::mem::take(&mut self.messages));
                    self.messages = older;
                    if got == 0 {
                        self.has_more = false;
                    }
                    self.loading_older = false;
                }
            }
            UiEvent::NewMessage { chat_id, message } => {
                if let Some(dialog) = self.dialogs.iter_mut().find(|c| c.id == chat_id) {
                    dialog.last_text = truncate(&message.preview(), 92);
                    dialog.last_secs = message.date_secs;
                    if self.open_chat.as_deref() != Some(chat_id.as_str()) && !message.outgoing {
                        dialog.unread = (dialog.unread + 1).max(1);
                    }
                }
                if self.open_chat.as_deref() == Some(chat_id.as_str())
                    && !self.messages.iter().any(|m| m.id == message.id)
                {
                    self.messages.push(message);
                }
                self.sort_dialogs();
            }
            UiEvent::MessageEdited { chat_id, message } => {
                if self.open_chat.as_deref() == Some(chat_id.as_str()) {
                    if let Some(existing) = self.messages.iter_mut().find(|m| m.id == message.id) {
                        *existing = message;
                    }
                }
            }
            UiEvent::MessagesDeleted { ids, .. } => {
                self.messages.retain(|message| !ids.contains(&message.id));
            }
            UiEvent::AutoReplied { rule, text, .. } => {
                self.status = format!("Auto-replied via \"{}\": {}", rule, truncate(&text, 48));
            }
            UiEvent::GhostApplied(enabled) => {
                self.ghost = enabled;
                self.status = if enabled {
                    "Ghost mode active — account forced offline.".to_string()
                } else {
                    "Ghost mode off.".to_string()
                };
            }
            UiEvent::Status(status) => {
                self.status = status;
            }
            UiEvent::Error(error) => {
                self.error = Some(error);
            }
        }
    }

    fn sort_dialogs(&mut self) {
        self.dialogs.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.last_secs.cmp(&a.last_secs))
        });
    }

    fn open_settings(&mut self) {
        self.settings_draft = self.settings.clone();
        self.keywords_buf = self.settings.mute_keywords.join("\n");
        self.regexes_buf = self.settings.mute_regexes.join("\n");
        self.show_settings = true;
    }

    fn save_settings(&mut self, ctx: &egui::Context) {
        let old_api = (self.settings.api_id, self.settings.api_hash.clone());

        self.settings_draft.mute_keywords = split_lines(&self.keywords_buf);
        self.settings_draft.mute_regexes = split_lines(&self.regexes_buf);
        self.settings_draft.sanitize();
        self.settings = self.settings_draft.clone();
        let _ = self.settings.save();

        self.ghost = self.settings.ghost_mode;
        self.show_settings = false;
        self.status = "Settings saved.".to_string();
        self.apply_theme(ctx);

        let api_changed =
            old_api.0 != self.settings.api_id || old_api.1 != self.settings.api_hash;
        if api_changed {
            self.worker = None;
            self.auth = AuthState::NeedsPhone;
            self.dialogs.clear();
            self.messages.clear();
            self.open_chat = None;
            self.start_worker(ctx);
        } else {
            self.send(Command::ApplySettings(Box::new(self.settings.clone())));
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let mut open = true;
        let mut save = false;
        egui::Window::new("Settings")
            .open(&mut open)
            .resizable(true)
            .default_width(480.0)
            .max_height(640.0)
            .show(ctx, |ui| {
                save = panels::settings_body(
                    ui,
                    &mut self.settings_draft,
                    &mut self.keywords_buf,
                    &mut self.regexes_buf,
                );
            });
        if save {
            self.save_settings(ctx);
        }
        if !open {
            self.show_settings = false;
        }
    }

    fn theme_window(&mut self, ctx: &egui::Context) {
        if !self.show_theme {
            return;
        }
        let mut open = true;
        let mut save = false;
        egui::Window::new("Theme")
            .open(&mut open)
            .resizable(true)
            .default_width(460.0)
            .max_height(640.0)
            .show(ctx, |ui| {
                save = panels::theme_body(ui, &mut self.theme_draft);
            });
        if save {
            self.save_theme(ctx);
        }
        if !open {
            self.show_theme = false;
        }
    }

    fn save_theme(&mut self, ctx: &egui::Context) {
        self.theme = self.theme_draft.clone().sanitized();
        let _ = self.theme.save();
        self.apply_theme(ctx);
        self.show_theme = false;
        self.status = "Theme applied.".to_string();
    }

    fn forward_window(&mut self, ctx: &egui::Context) {
        let Some(id) = self.forward_msg else {
            return;
        };

        let mut open = true;
        let mut target: Option<String> = None;
        egui::Window::new("Forward message")
            .open(&mut open)
            .default_width(380.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Pick a destination chat")
                        .size(12.0)
                        .color(self.theme.text_muted()),
                );
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .show(ui, |ui| {
                        for chat in &self.dialogs {
                            if ui.button(truncate(&chat.title, 40)).clicked() {
                                target = Some(chat.id.clone());
                            }
                        }
                    });
            });

        if let Some(target_id) = target {
            if let Some(chat_id) = self.open_chat.clone() {
                self.send(Command::ForwardMessage {
                    chat_id,
                    id,
                    target_id,
                });
                self.status = "Forwarding…".to_string();
            }
            self.forward_msg = None;
        } else if !open {
            self.forward_msg = None;
        }
    }

    fn is_chat_ghost(&self, chat_id: &str) -> bool {
        self.settings.ghost_chats.iter().any(|c| c == chat_id)
    }

    fn toggle_chat_ghost(&mut self, chat_id: &str) {
        if let Some(pos) = self
            .settings
            .ghost_chats
            .iter()
            .position(|c| c == chat_id)
        {
            self.settings.ghost_chats.remove(pos);
        } else {
            self.settings.ghost_chats.push(chat_id.to_string());
        }
        let _ = self.settings.save();
        let enabled = self.is_chat_ghost(chat_id);
        self.status = format!(
            "Ghost for this chat: {}",
            if enabled { "ON" } else { "OFF" }
        );
        self.send(Command::ApplySettings(Box::new(self.settings.clone())));
    }

    fn toggle_global_ghost(&mut self) {
        self.settings.ghost_mode = !self.settings.ghost_mode;
        self.ghost = self.settings.ghost_mode;
        let _ = self.settings.save();
        self.status = if self.ghost {
            "Ghost mode enabled — forcing offline.".to_string()
        } else {
            "Ghost mode disabled.".to_string()
        };
        self.send(Command::ApplySettings(Box::new(self.settings.clone())));
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.draw_frame(ctx);
    }
}

fn split_lines(buffer: &str) -> Vec<String> {
    buffer
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}
