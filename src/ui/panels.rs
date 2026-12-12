//! Reusable settings / theme editor bodies.

use eframe::egui::{self, Align, Layout};

use crate::config::theme::parse_hex;
use crate::config::{Settings, Theme};

pub fn settings_body(
    ui: &mut egui::Ui,
    draft: &mut Settings,
    keywords: &mut String,
    regexes: &mut String,
) -> bool {
    let mut save = false;

    ui.horizontal(|ui| {
        ui.heading("Settings");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("Save settings").clicked() {
                save = true;
            }
        });
    });
    ui.separator();

    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.label(egui::RichText::new("Account & API").strong());
        ui.label("Create an application at my.telegram.org and paste its credentials.");
        ui.horizontal(|ui| {
            ui.label("api_id");
            ui.add(egui::DragValue::new(&mut draft.api_id).range(0..=99_999_999));
        });
        ui.horizontal(|ui| {
            ui.label("api_hash");
            ui.text_edit_singleline(&mut draft.api_hash);
        });
        ui.horizontal(|ui| {
            ui.label("phone");
            ui.add(
                egui::TextEdit::singleline(&mut draft.phone).hint_text("+15551234567"),
            );
        });

        ui.add_space(8.0);
        ui.separator();
        ui.label(egui::RichText::new("Privacy & stealth").strong());
        ui.checkbox(
            &mut draft.ghost_mode,
            "Ghost mode — force offline and never auto-send read receipts",
        );
        ui.checkbox(
            &mut draft.send_read_receipts,
            "Allow manual read receipts (Mark as read button)",
        );
        ui.checkbox(
            &mut draft.hide_sponsored,
            "Hide sponsored / promotional messages",
        );
        ui.label("Mute keywords (one per line)");
        ui.text_edit_multiline(keywords);
        ui.label("Mute regexes (one per line)");
        ui.text_edit_multiline(regexes);

        ui.add_space(8.0);
        ui.separator();
        ui.label(egui::RichText::new("Auto-reply").strong());
        ui.checkbox(&mut draft.auto_reply_enabled, "Enable auto-reply");
        ui.label("Rules run locally, with per-chat cooldowns and global pacing.");

        let mut remove = None;
        for (index, rule) in draft.auto_reply_rules.iter_mut().enumerate() {
            ui.push_id(index, |ui| {
                egui::CollapsingHeader::new(format!(
                    "{} ({})",
                    if rule.name.trim().is_empty() {
                        "Unnamed rule"
                    } else {
                        rule.name.as_str()
                    },
                    if rule.enabled { "on" } else { "off" }
                ))
                .show(ui, |ui| {
                    ui.checkbox(&mut rule.enabled, "Enabled");
                    ui.horizontal(|ui| {
                        ui.label("Name");
                        ui.text_edit_singleline(&mut rule.name);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Chat id (blank = any chat)");
                        ui.text_edit_singleline(&mut rule.chat_id);
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut rule.regex, "Regex pattern");
                        ui.checkbox(&mut rule.case_sensitive, "Case sensitive");
                    });
                    ui.horizontal(|ui| {
                        ui.label("Pattern");
                        ui.text_edit_singleline(&mut rule.pattern);
                    });
                    ui.label("Reply");
                    ui.text_edit_multiline(&mut rule.reply);
                    ui.add(
                        egui::Slider::new(&mut rule.cooldown_secs, 10..=3600)
                            .text("Per-chat cooldown (seconds)"),
                    );
                    if ui.button("Remove rule").clicked() {
                        remove = Some(index);
                    }
                });
            });
        }
        if let Some(index) = remove {
            draft.auto_reply_rules.remove(index);
        }
        if ui.button("+ Add auto-reply rule").clicked() {
            draft
                .auto_reply_rules
                .push(crate::features::auto_reply::AutoReplyRule::default());
        }

        ui.add_space(8.0);
        ui.separator();
        ui.label(egui::RichText::new("Memory & bandwidth").strong());
        ui.checkbox(
            &mut draft.auto_download_media,
            "Auto-download small media (lazy by default)",
        );
        ui.add(
            egui::Slider::new(&mut draft.max_auto_download_mb, 1..=100)
                .text("Auto-download limit (MB)"),
        );
        ui.add(
            egui::Slider::new(&mut draft.ram_cache_mb, 16..=180).text("RAM cache ceiling (MB)"),
        );
        ui.add(
            egui::Slider::new(&mut draft.history_page_size, 20..=200)
                .text("History page size"),
        );
        ui.checkbox(&mut draft.confirm_delete, "Confirm before deleting messages");
        ui.checkbox(
            &mut draft.show_doodle_wallpaper,
            "Show procedural doodle wallpaper",
        );

        ui.add_space(8.0);
        if ui.button("Save settings").clicked() {
            save = true;
        }
    });

    save
}

pub fn theme_body(ui: &mut egui::Ui, draft: &mut Theme) -> bool {
    let mut save = false;

    ui.horizontal(|ui| {
        ui.heading("Theme");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("Apply & save").clicked() {
                save = true;
            }
        });
    });
    ui.separator();

    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::ComboBox::from_label("Preset")
            .selected_text(draft.name.clone())
            .show_ui(ui, |ui| {
                for name in Theme::preset_names() {
                    if ui.selectable_label(draft.name == *name, *name).clicked() {
                        let opacity = draft.doodle_opacity;
                        let font = draft.font_size;
                        let radius = draft.bubble_radius;
                        *draft = Theme::preset(name);
                        draft.doodle_opacity = opacity;
                        draft.font_size = font;
                        draft.bubble_radius = radius;
                    }
                }
            });

        ui.add_space(6.0);
        ui.label(egui::RichText::new("Live hex colours").strong());
        color_row(ui, "Background", &mut draft.bg);
        color_row(ui, "Surface", &mut draft.surface);
        color_row(ui, "Surface alt", &mut draft.surface_alt);
        color_row(ui, "Border", &mut draft.border);
        color_row(ui, "Accent", &mut draft.accent);
        color_row(ui, "Accent alt", &mut draft.accent_alt);
        color_row(ui, "Text", &mut draft.text);
        color_row(ui, "Muted text", &mut draft.text_muted);
        color_row(ui, "Incoming bubble", &mut draft.bubble_in);
        color_row(ui, "Outgoing bubble", &mut draft.bubble_out);
        color_row(ui, "Wallpaper", &mut draft.wallpaper);
        color_row(ui, "Doodle ink", &mut draft.doodle);

        ui.add_space(6.0);
        ui.add(
            egui::Slider::new(&mut draft.doodle_opacity, 0..=80).text("Doodle opacity (0-80)"),
        );
        ui.add(egui::Slider::new(&mut draft.font_size, 10.0..=26.0).text("Message font size"));
        ui.add(egui::Slider::new(&mut draft.bubble_radius, 0.0..=30.0).text("Bubble radius"));

        ui.add_space(6.0);
        ui.label(format!(
            "Saved to {} and {}.json",
            crate::config::paths::theme_path().display(),
            crate::config::paths::theme_path()
                .with_extension("json")
                .display()
        ));

        ui.add_space(8.0);
        if ui.button("Apply & save").clicked() {
            save = true;
        }
    });

    save
}

fn color_row(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.horizontal(|ui| {
        ui.label(label);
        match parse_hex(value) {
            Some(color) => {
                ui.colored_label(color, "■");
            }
            None => {
                ui.colored_label(egui::Color32::from_rgb(255, 80, 80), "invalid");
            }
        }
        ui.add(egui::TextEdit::singleline(value).desired_width(110.0));
    });
}
