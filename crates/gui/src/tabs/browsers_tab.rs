use crate::{join_args_simple, split_args_simple, BrowserRouterApp};
use browser_router_core::browsers;
use browser_router_core::config::{BrowserDef, BrowserTarget};
use eframe::egui;

pub fn show(app: &mut BrowserRouterApp, ui: &mut egui::Ui) {
    let available_height = ui.available_height();

    ui.columns(2, |columns| {
        // Left: Configured browsers
        let left = &mut columns[0];
        left.label(egui::RichText::new("Configured Browsers (rules.json)").strong());
        left.separator();

        let keys: Vec<String> = app.config.browsers.keys().cloned().collect();
        let mut delete_key: Option<String> = None;
        let mut apply_rename: Option<(String, String)> = None;

        egui::ScrollArea::vertical()
            .id_salt("configured_browsers_scroll")
            .max_height((available_height - 165.0).max(160.0))
            .show(left, |ui| {
                for key in &keys {
                    let is_default = matches!(&app.config.default, BrowserTarget::Named(n) if n == key);
                    let in_use = app.browser_in_use(key);

                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            if let Some((ref old_k, ref mut new_k)) = app.rename_buffer {
                                if old_k == key {
                                    ui.add(egui::TextEdit::singleline(new_k).desired_width(140.0));
                                    if ui.button("Apply").clicked() {
                                        apply_rename = Some((old_k.clone(), new_k.trim().to_string()));
                                    }
                                    if ui.button("Cancel").clicked() {
                                        app.rename_buffer = None;
                                    }
                                } else {
                                    ui.label(egui::RichText::new(key).strong());
                                }
                            } else {
                                ui.label(egui::RichText::new(key).strong());
                                if ui.small_button("Rename").clicked() {
                                    app.rename_buffer = Some((key.clone(), key.clone()));
                                }
                            }

                            if is_default {
                                ui.label(
                                    egui::RichText::new("[default]")
                                        .color(egui::Color32::from_rgb(37, 99, 235))
                                        .small(),
                                );
                            }

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let btn = egui::Button::new("Delete");
                                let resp = ui.add_enabled(!in_use, btn);
                                if in_use {
                                    resp.on_disabled_hover_text(
                                        "In use by default browser or a rule — reassign it first.",
                                    );
                                } else if resp.clicked() {
                                    delete_key = Some(key.clone());
                                }
                            });
                        });

                        if let Some(def) = app.config.browsers.get_mut(key) {
                            ui.horizontal(|ui| {
                                ui.label("Exe:");
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(&mut def.executable)
                                            .desired_width(f32::INFINITY),
                                    )
                                    .changed()
                                {
                                    app.dirty = true;
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label("Args:");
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
                            });
                        }
                    });
                    ui.add_space(4.0);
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

        left.add_space(8.0);
        left.group(|ui| {
            ui.label(egui::RichText::new("Add Custom Browser").strong());
            egui::Grid::new("add_custom_browser")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label("ID:");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.new_browser_id)
                            .hint_text("e.g. chrome_personal")
                            .desired_width(f32::INFINITY),
                    );
                    ui.end_row();
                    ui.label("Executable:");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.new_browser_exe)
                            .hint_text(r"C:\Program Files\...")
                            .desired_width(f32::INFINITY),
                    );
                    ui.end_row();
                    ui.label("Args:");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.new_browser_args)
                            .hint_text("--profile-directory=Default")
                            .desired_width(f32::INFINITY),
                    );
                    ui.end_row();
                });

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
            ui.label(egui::RichText::new("Detected Browsers & Profiles").strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Rescan").clicked() {
                    app.detected_browsers = browsers::detect_installed_browsers();
                    app.set_status(
                        format!("Found {} browser/profile entries.", app.detected_browsers.len()),
                        false,
                    );
                }
            });
        });
        right.separator();

        if app.detected_browsers.is_empty() {
            right.label(
                egui::RichText::new("No browsers auto-detected in standard Windows locations.")
                    .weak(),
            );
            return;
        }

        let mut add_detected: Option<browsers::DetectedBrowser> = None;

        egui::ScrollArea::vertical()
            .id_salt("detected_browsers_scroll")
            .max_height((available_height - 50.0).max(160.0))
            .show(right, |ui| {
                for detected in &app.detected_browsers {
                    let already_added = app.config.browsers.values().any(|def| {
                        def.executable.eq_ignore_ascii_case(&detected.executable)
                            && def.args == detected.args
                    });

                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(&detected.display_name).strong());
                                ui.label(egui::RichText::new(&detected.executable).weak().small());
                                if !detected.args.is_empty() {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Args: {}",
                                            join_args_simple(&detected.args)
                                        ))
                                        .small(),
                                    );
                                }
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if already_added {
                                        ui.label(
                                            egui::RichText::new("✓ Added")
                                                .color(egui::Color32::from_rgb(22, 163, 74))
                                                .small(),
                                        );
                                    } else if ui.button("+ Add").clicked() {
                                        add_detected = Some(detected.clone());
                                    }
                                },
                            );
                        });
                    });
                    ui.add_space(4.0);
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
