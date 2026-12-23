use crate::theme::{
    card_frame, danger_button_enabled, empty_state, muted_label, neutral_tag, section_header,
    status_dot_label, ThemeTokens, SPACE_MD, SPACE_SM, SPACE_XS,
};
use crate::{join_args_simple, split_args_simple, BrowserRouterApp};
use browser_router_core::browsers;
use browser_router_core::config::{BrowserDef, BrowserTarget};
use eframe::egui::{self, RichText};

pub fn show(app: &mut BrowserRouterApp, ui: &mut egui::Ui, t: ThemeTokens) {
    let available_height = ui.available_height();

    ui.columns(2, |columns| {
        // Left: Configured browsers
        let left = &mut columns[0];
        section_header(
            left,
            t,
            "Configured Browsers",
            "Entries stored inside your rules.json.",
        );
        left.add_space(SPACE_SM);

        let keys: Vec<String> = app.config.browsers.keys().cloned().collect();
        let mut delete_key: Option<String> = None;
        let mut apply_rename: Option<(String, String)> = None;

        egui::ScrollArea::vertical()
            .id_salt("configured_browsers_scroll")
            .max_height((available_height - 210.0).max(160.0))
            .show(left, |ui| {
                for key in &keys {
                    let is_default = matches!(&app.config.default, BrowserTarget::Named(n) if n == key);
                    let in_use = app.browser_in_use(key);

                    card_frame(t).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let is_renaming = app
                                .rename_buffer
                                .as_ref()
                                .map(|(old_k, _)| old_k == key)
                                .unwrap_or(false);

                            if is_renaming {
                                if let Some((ref old_k, ref mut new_k)) = app.rename_buffer {
                                    let resp = ui.add(
                                        egui::TextEdit::singleline(new_k).desired_width(140.0),
                                    );
                                    let enter_pressed = resp.lost_focus()
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                    if ui.button("Apply").clicked() || enter_pressed {
                                        apply_rename =
                                            Some((old_k.clone(), new_k.trim().to_string()));
                                    }
                                    if ui.button("Cancel").on_hover_text("Cancel (Esc)").clicked() {
                                        app.rename_buffer = None;
                                    }
                                }
                            } else {
                                ui.label(RichText::new(key).color(t.text_primary).strong());
                                if ui.small_button("Rename").clicked() {
                                    app.rename_buffer = Some((key.clone(), key.clone()));
                                }
                            }

                            if is_default {
                                neutral_tag(ui, t, "default");
                            }

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let resp = danger_button_enabled(ui, t, !in_use, "Delete");
                                    if in_use {
                                        resp.on_disabled_hover_text(
                                            "In use by fallback default or a rule — reassign it first.",
                                        );
                                    } else if resp.clicked() {
                                        delete_key = Some(key.clone());
                                    }
                                },
                            );
                        });

                        ui.add_space(SPACE_XS);
                        if let Some(def) = app.config.browsers.get_mut(key) {
                            egui::Grid::new(format!("browser_fields_{key}"))
                                .num_columns(2)
                                .spacing([8.0, 6.0])
                                .show(ui, |ui| {
                                    muted_label(ui, t, "Exe");
                                    if ui
                                        .add(
                                            egui::TextEdit::singleline(&mut def.executable)
                                                .desired_width(f32::INFINITY),
                                        )
                                        .changed()
                                    {
                                        app.dirty = true;
                                    }
                                    ui.end_row();
                                    muted_label(ui, t, "Args");
                                    let mut buf = join_args_simple(&def.args);
                                    if ui
                                        .add(
                                            egui::TextEdit::singleline(&mut buf)
                                                .hint_text("--profile-directory=Default")
                                                .desired_width(f32::INFINITY),
                                        )
                                        .changed()
                                    {
                                        def.args = split_args_simple(&buf);
                                        app.dirty = true;
                                    }
                                    ui.end_row();
                                });
                        }
                    });
                    ui.add_space(6.0);
                }
            });

        if let Some(key) = delete_key {
            app.config.browsers.remove(&key);
            app.dirty = true;
            app.set_status(format!("Removed browser '{key}'."), false);
        }

        if let Some((old_k, new_k)) = apply_rename {
            if new_k.is_empty() {
                app.set_status("Browser ID cannot be empty.", true);
            } else if new_k != old_k && app.config.browsers.contains_key(&new_k) {
                app.set_status(format!("Browser ID '{new_k}' already exists."), true);
            } else {
                if let Some(def) = app.config.browsers.remove(&old_k) {
                    app.config.browsers.insert(new_k.clone(), def);
                    if matches!(&app.config.default, BrowserTarget::Named(n) if n == &old_k) {
                        app.config.default = BrowserTarget::Named(new_k.clone());
                    }
                    for rule in &mut app.config.rules {
                        if matches!(&rule.browser, BrowserTarget::Named(n) if n == &old_k) {
                            rule.browser = BrowserTarget::Named(new_k.clone());
                        }
                    }
                    app.dirty = true;
                    app.set_status(format!("Renamed '{old_k}' to '{new_k}'."), false);
                }
                app.rename_buffer = None;
            }
        }

        left.add_space(SPACE_MD);
        card_frame(t).show(left, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Add Custom Browser")
                    .color(t.text_primary)
                    .strong(),
            );
            ui.add_space(SPACE_XS);
            egui::Grid::new("add_custom_browser")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    muted_label(ui, t, "ID");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.new_browser_id)
                            .hint_text("e.g. chrome_personal")
                            .desired_width(f32::INFINITY),
                    );
                    ui.end_row();
                    muted_label(ui, t, "Exe");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.new_browser_exe)
                            .hint_text(if cfg!(windows) {
                                r"C:\Program Files\..."
                            } else {
                                "/Applications/... or /usr/bin/..."
                            })
                            .desired_width(f32::INFINITY),
                    );
                    ui.end_row();
                    muted_label(ui, t, "Args");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.new_browser_args)
                            .hint_text("--profile-directory=Default")
                            .desired_width(f32::INFINITY),
                    );
                    ui.end_row();
                });

            ui.add_space(SPACE_XS);
            if ui.button("+ Add Browser").clicked() {
                let id = app.new_browser_id.trim().to_string();
                let exe = app.new_browser_exe.trim().to_string();
                if id.is_empty() || exe.is_empty() {
                    app.set_status("Both ID and Executable path are required.", true);
                } else if app.config.browsers.contains_key(&id) {
                    app.set_status(format!("Browser ID '{id}' already exists."), true);
                } else {
                    app.config.browsers.insert(
                        id.clone(),
                        BrowserDef {
                            executable: exe,
                            args: split_args_simple(&app.new_browser_args),
                        },
                    );
                    app.new_browser_id.clear();
                    app.new_browser_exe.clear();
                    app.new_browser_args.clear();
                    app.dirty = true;
                    app.set_status(format!("Added browser '{id}'."), false);
                }
            }
        });

        // Right: Auto-detected installed browsers & profiles
        let right = &mut columns[1];
        right.horizontal(|ui| {
            section_header(
                ui,
                t,
                "Detected Browsers & Profiles",
                "Auto-discovered from standard OS locations.",
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Rescan").clicked() {
                    app.detected_browsers = browsers::detect_installed_browsers();
                    app.set_status(
                        format!(
                            "Found {} browser/profile entries.",
                            app.detected_browsers.len()
                        ),
                        false,
                    );
                }
            });
        });
        right.add_space(SPACE_SM);

        if app.detected_browsers.is_empty() {
            empty_state(
                right,
                t,
                "No browsers auto-detected",
                "Use 'Add Custom Browser' on the left to add an executable path manually, or click Rescan.",
            );
            return;
        }

        let mut add_detected: Option<browsers::DetectedBrowser> = None;

        egui::ScrollArea::vertical()
            .id_salt("detected_browsers_scroll")
            .max_height((available_height - 56.0).max(160.0))
            .show(right, |ui| {
                for detected in &app.detected_browsers {
                    let already_added = app.config.browsers.values().any(|def| {
                        def.executable.eq_ignore_ascii_case(&detected.executable)
                            && def.args == detected.args
                    });

                    card_frame(t).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&detected.display_name)
                                        .color(t.text_primary)
                                        .strong(),
                                );
                                ui.label(
                                    RichText::new(&detected.executable)
                                        .color(t.text_muted)
                                        .size(11.5),
                                );
                                if !detected.args.is_empty() {
                                    ui.add_space(2.0);
                                    neutral_tag(ui, t, &join_args_simple(&detected.args));
                                }
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if already_added {
                                        status_dot_label(ui, t, "Added", t.success);
                                    } else if ui.button("+ Add").clicked() {
                                        add_detected = Some(detected.clone());
                                    }
                                },
                            );
                        });
                    });
                    ui.add_space(6.0);
                }
            });

        if let Some(d) = add_detected {
            let mut id = d.suggested_id.clone();
            let mut suffix = 2usize;
            while app.config.browsers.contains_key(&id) {
                id = format!("{}_{suffix}", d.suggested_id);
                suffix += 1;
            }
            app.config.browsers.insert(
                id.clone(),
                BrowserDef {
                    executable: d.executable,
                    args: d.args,
                },
            );
            app.dirty = true;
            app.set_status(format!("Added '{}' as '{id}'.", d.display_name), false);
        }
    });
}
