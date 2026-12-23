use crate::theme::{
    card_frame, danger_button, empty_state, muted_label, neutral_tag, status_dot_label,
    ThemeTokens, SPACE_SM, SPACE_XS,
};
use crate::BrowserRouterApp;
use browser_router_core::config::Rule;
use eframe::egui::{self, RichText};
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

pub fn show(app: &mut BrowserRouterApp, ui: &mut egui::Ui, t: ThemeTokens) {
    let log_path = app.active_log_path();
    let mut logging_enabled = app.config.log_file.is_some();

    card_frame(t).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            if ui
                .checkbox(&mut logging_enabled, "Enable click logging")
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
                if danger_button(ui, t, "Clear Log").clicked() && log_path.exists() {
                    match fs::write(&log_path, "") {
                        Ok(()) => {
                            app.refresh_logs();
                            app.set_status("Cleared log file.", false);
                        }
                        Err(err) => app.set_status(format!("Failed to clear log: {err}"), true),
                    }
                }
                if ui.button("Refresh").on_hover_text("Reload recent clicks (Ctrl/Cmd+R)").clicked() {
                    app.refresh_logs();
                }
            });
        });

        ui.add_space(SPACE_XS);
        ui.horizontal(|ui| {
            muted_label(ui, t, "Filter");
            ui.add(
                egui::TextEdit::singleline(&mut app.log_filter)
                    .hint_text("Search by URL, source app, rule, or window title...")
                    .desired_width((ui.available_width() - 80.0).max(160.0)),
            );
            if !app.log_filter.is_empty() && ui.small_button("Clear").clicked() {
                app.log_filter.clear();
            }
        });
        ui.add_space(2.0);
        muted_label(ui, t, &format!("Log file: {}", log_path.display()));
    });

    ui.add_space(SPACE_SM);

    if let Some(ref err) = app.log_error {
        card_frame(t).show(ui, |ui| {
            ui.set_width(ui.available_width());
            status_dot_label(ui, t, "Log error", t.danger);
            ui.add_space(SPACE_XS);
            ui.label(RichText::new(err).color(t.danger));
        });
        return;
    }

    if app.logs.is_empty() {
        empty_state(
            ui,
            t,
            "No clicks logged yet",
            "Click a link from an external app (e.g., Slack) and hit Refresh to inspect what source app and window title were detected.",
        );
        return;
    }

    let filter = app.log_filter.trim().to_ascii_lowercase();
    let filtered: Vec<_> = app
        .logs
        .iter()
        .filter(|entry| {
            if filter.is_empty() {
                return true;
            }
            entry.url.to_ascii_lowercase().contains(&filter)
                || entry.fg.to_ascii_lowercase().contains(&filter)
                || entry.parent.to_ascii_lowercase().contains(&filter)
                || entry.rule.to_ascii_lowercase().contains(&filter)
                || entry.title.to_ascii_lowercase().contains(&filter)
                || entry.mods.to_ascii_lowercase().contains(&filter)
        })
        .collect();

    if filtered.is_empty() {
        empty_state(
            ui,
            t,
            "No matching entries",
            "Try clearing or broadening the filter above.",
        );
        return;
    }

    let mut new_rule: Option<Rule> = None;

    egui::ScrollArea::vertical()
        .id_salt("logs_scroll")
        .show(ui, |ui| {
            for entry in filtered {
                card_frame(t).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if entry.is_error {
                        ui.horizontal_wrapped(|ui| {
                            status_dot_label(ui, t, "Error", t.danger);
                            muted_label(ui, t, &entry.timestamp);
                        });
                        ui.add_space(SPACE_XS);
                        ui.label(RichText::new(&entry.raw).color(t.danger).size(12.0));
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            muted_label(ui, t, &entry.timestamp);
                            neutral_tag(ui, t, &entry.rule);
                            if !entry.fg.is_empty() {
                                neutral_tag(ui, t, &format!("fg: {}", entry.fg));
                            }
                            if !entry.parent.is_empty() && entry.parent != entry.fg {
                                neutral_tag(ui, t, &format!("parent: {}", entry.parent));
                            }
                            if !entry.mods.is_empty() {
                                neutral_tag(ui, t, &format!("mod: {}", entry.mods));
                            }
                        });
                        if !entry.title.is_empty() {
                            ui.add_space(2.0);
                            muted_label(ui, t, &format!("Title: {}", entry.title));
                        }
                        ui.add_space(SPACE_XS);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&entry.url).color(t.text_primary).size(12.5));
                        });
                        ui.add_space(SPACE_XS);
                        ui.horizontal_wrapped(|ui| {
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
                        });
                    }
                });
                ui.add_space(6.0);
            }
        });

    if let Some(rule) = new_rule {
        app.add_rule_and_select(rule);
        app.set_status(
            "Created rule at top of Rules tab — pick a browser and click Save.",
            false,
        );
    }
}
