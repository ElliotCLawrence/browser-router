use crate::{join_args_simple, BrowserRouterApp};
use browser_router_core::matcher;
use browser_router_core::source::SourceContext;
use eframe::egui;

pub fn show(app: &mut BrowserRouterApp, ui: &mut egui::Ui) {
    ui.label(egui::RichText::new("Dry-Run Rule Tester").strong());
    ui.label(
        egui::RichText::new("Evaluates live against your current in-memory rules (including unsaved edits).")
            .weak()
            .small(),
    );
    ui.add_space(8.0);

    egui::Grid::new("tester_grid")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label("URL:");
            ui.add(
                egui::TextEdit::singleline(&mut app.test_url)
                    .hint_text("https://myteam.atlassian.net/wiki")
                    .desired_width(f32::INFINITY),
            );
            ui.end_row();

            ui.label("Source process:");
            ui.add(
                egui::TextEdit::singleline(&mut app.test_source)
                    .hint_text("slack (or Slack.exe)")
                    .desired_width(f32::INFINITY),
            );
            ui.end_row();

            ui.label("Window title:");
            ui.add(
                egui::TextEdit::singleline(&mut app.test_title)
                    .hint_text("optional, e.g. general - Slack")
                    .desired_width(f32::INFINITY),
            );
            ui.end_row();

            ui.label("Modifiers:");
            ui.horizontal(|ui| {
                ui.checkbox(&mut app.test_mod_alt, "Alt");
                ui.checkbox(&mut app.test_mod_shift, "Shift");
                ui.checkbox(&mut app.test_mod_ctrl, "Ctrl");
            });
            ui.end_row();
        });

    ui.add_space(14.0);
    ui.separator();
    ui.add_space(8.0);

    let mut modifiers = Vec::new();
    if app.test_mod_alt {
        modifiers.push("alt".to_string());
    }
    if app.test_mod_shift {
        modifiers.push("shift".to_string());
    }
    if app.test_mod_ctrl {
        modifiers.push("ctrl".to_string());
    }

    let ctx = SourceContext {
        foreground_process: if app.test_source.trim().is_empty() {
            None
        } else {
            Some(app.test_source.trim().to_string())
        },
        foreground_window_title: if app.test_title.trim().is_empty() {
            None
        } else {
            Some(app.test_title.trim().to_string())
        },
        bundle_id: None,
        modifiers,
        parent_process: None,
        ancestor_chain: vec![],
    };

    match matcher::route(&app.config, app.test_url.trim(), &ctx) {
        Ok(resolved) => {
            let is_default = resolved.matched_rule == "default";
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::Grid::new("tester_result_grid")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Matched rule:");
                        let color = if is_default {
                            egui::Color32::from_rgb(217, 119, 6)
                        } else {
                            egui::Color32::from_rgb(22, 163, 74)
                        };
                        ui.label(egui::RichText::new(&resolved.matched_rule).strong().color(color));
                        ui.end_row();

                        ui.label("Executable:");
                        ui.monospace(&resolved.executable);
                        ui.end_row();

                        ui.label("Arguments:");
                        ui.monospace(join_args_simple(&resolved.args));
                        ui.end_row();
                    });
            });
        }
        Err(err) => {
            ui.label(
                egui::RichText::new(format!("Error: {err}"))
                    .color(egui::Color32::from_rgb(220, 38, 38)),
            );
        }
    }
}
