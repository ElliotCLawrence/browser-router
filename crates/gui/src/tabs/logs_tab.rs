use crate::BrowserRouterApp;
use browser_router_core::config::Rule;
use eframe::egui;
use std::fs;
use url::Url;

fn process_stem(name: &str) -> String {
    if name.len() > 4 {
        let split = name.len() - 4;
        if let (Some(stem), Some(ext)) = (name.get(..split), name.get(split..)) {
            if ext.eq_ignore_ascii_case(".exe") {
                return stem.to_ascii_lowercase();
            }
        }
    }
    name.to_ascii_lowercase()
}

pub fn show(app: &mut BrowserRouterApp, ui: &mut egui::Ui) {
    let log_path = app.active_log_path();
    let mut logging_enabled = app.config.log_file.is_some();

    ui.horizontal(|ui| {
        if ui
            .checkbox(&mut logging_enabled, "Enable click logging (browser-router.log)")
            .changed()
        {
            app.config.log_file = if logging_enabled {
                Some("browser-router.log".to_string())
            } else {
                None
            };
            app.dirty = true;
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Clear Log").clicked() {
                if log_path.exists() {
                    match fs::write(&log_path, "") {
                        Ok(()) => {
                            app.refresh_logs();
                            app.set_status("Cleared log file.", false);
                        }
                        Err(err) => app.set_status(format!("Failed to clear log: {err}"), true),
                    }
                }
            }
            if ui.button("Refresh").clicked() {
                app.refresh_logs();
            }
        });
    });

    ui.label(
        egui::RichText::new(format!("Log file: {}", log_path.display()))
            .weak()
            .small(),
    );
    ui.separator();

    if let Some(ref err) = app.log_error {
        ui.label(
            egui::RichText::new(err).color(egui::Color32::from_rgb(220, 38, 38)),
        );
        return;
    }

    if app.logs.is_empty() {
        ui.label(
            egui::RichText::new("No clicks logged yet. Click a link from an app (e.g. Slack) and hit Refresh.")
                .weak(),
        );
        return;
    }

    let mut new_rule: Option<Rule> = None;

    egui::ScrollArea::vertical()
        .id_salt("logs_scroll")
        .show(ui, |ui| {
            for entry in &app.logs {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if entry.is_error {
                        ui.label(
                            egui::RichText::new(format!("[{}] {}", entry.timestamp, entry.raw))
                                .color(egui::Color32::from_rgb(220, 38, 38))
                                .small(),
                        );
                    } else {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&entry.timestamp).weak().small());
                            ui.label(egui::RichText::new(format!("Rule: {}", entry.rule)).strong());
                            if !entry.fg.is_empty() {
                                ui.label(egui::RichText::new(format!("fg={}", entry.fg)).small());
                            }
                            if !entry.parent.is_empty() && entry.parent != entry.fg {
                                ui.label(
                                    egui::RichText::new(format!("parent={}", entry.parent)).small(),
                                );
                            }
                        });
                        if !entry.title.is_empty() {
                            ui.label(egui::RichText::new(format!("Title: {}", entry.title)).weak().small());
                        }
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&entry.url).small());
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if let Ok(parsed) = Url::parse(&entry.url) {
                                        if let Some(host) = parsed.host_str() {
                                            if ui.small_button("+ Rule from Domain").clicked() {
                                                let host_clean = host.trim_end_matches('.').to_string();
                                                new_rule = Some(Rule {
                                                    name: Some(format!("Route {host_clean}")),
                                                    sources: vec![],
                                                    window_titles: vec![],
                                                    domains: vec![host_clean],
                                                    urls: vec![],
                                                    modifiers: vec![],
                                                    browser: app.first_browser_target(),
                                                    extra_args: vec![],
                                                });
                                            }
                                        }
                                    }
                                    let src = if !entry.fg.is_empty() {
                                        &entry.fg
                                    } else {
                                        &entry.parent
                                    };
                                    if !src.is_empty() && ui.small_button("+ Rule from Source").clicked() {
                                        let stem = process_stem(src);
                                        new_rule = Some(Rule {
                                            name: Some(format!("Links from {stem}")),
                                            sources: vec![stem],
                                            window_titles: vec![],
                                            domains: vec![],
                                            urls: vec![],
                                            modifiers: vec![],
                                            browser: app.first_browser_target(),
                                            extra_args: vec![],
                                        });
                                    }
                                },
                            );
                        });
                    }
                });
                ui.add_space(4.0);
            }
        });

    if let Some(rule) = new_rule {
        app.add_rule_and_select(rule);
        app.set_status("Created rule at top of Rules tab — pick a browser and click Save.", false);
    }
}
