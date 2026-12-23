use crate::theme::{
    card_frame, muted_label, section_header, status_dot_label, ThemeTokens, SPACE_MD, SPACE_SM,
};
use crate::{join_args_simple, BrowserRouterApp};
use browser_router_core::matcher;
use browser_router_core::source::SourceContext;
use eframe::egui::{self, RichText};

pub fn show(app: &mut BrowserRouterApp, ui: &mut egui::Ui, t: ThemeTokens) {
    card_frame(t).show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_header(
            ui,
            t,
            "Simulated Link Click",
            "Test any URL, source app, window title, or held modifier chord live.",
        );
        ui.add_space(SPACE_SM);

        egui::Grid::new("tester_grid")
            .num_columns(2)
            .spacing([12.0, 10.0])
            .show(ui, |ui| {
                ui.label("URL");
                ui.add(
                    egui::TextEdit::singleline(&mut app.test_url)
                        .hint_text("https://myteam.atlassian.net/wiki")
                        .desired_width(f32::INFINITY),
                );
                ui.end_row();

                ui.label("Source process");
                ui.add(
                    egui::TextEdit::singleline(&mut app.test_source)
                        .hint_text("slack (or Slack.exe)")
                        .desired_width(f32::INFINITY),
                );
                ui.end_row();

                ui.label("Window title");
                ui.add(
                    egui::TextEdit::singleline(&mut app.test_title)
                        .hint_text("optional, e.g. general - Slack")
                        .desired_width(f32::INFINITY),
                );
                ui.end_row();

                ui.label("Modifiers");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut app.test_mod_alt, "Alt");
                    ui.checkbox(&mut app.test_mod_shift, "Shift");
                    ui.checkbox(&mut app.test_mod_ctrl, "Ctrl");
                });
                ui.end_row();
            });
    });

    ui.add_space(SPACE_MD);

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
            card_frame(t).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Result")
                            .color(t.text_primary)
                            .size(14.5)
                            .strong(),
                    );
                    if is_default {
                        status_dot_label(ui, t, "Default fallback", t.warning);
                    } else {
                        status_dot_label(ui, t, "Matched rule", t.success);
                    }
                });
                ui.add_space(SPACE_SM);

                egui::Grid::new("tester_result_grid")
                    .num_columns(2)
                    .spacing([14.0, 10.0])
                    .show(ui, |ui| {
                        muted_label(ui, t, "Rule");
                        ui.label(
                            RichText::new(&resolved.matched_rule)
                                .color(t.text_primary)
                                .strong(),
                        );
                        ui.end_row();

                        muted_label(ui, t, "Executable");
                        ui.monospace(&resolved.executable);
                        ui.end_row();

                        muted_label(ui, t, "Arguments");
                        ui.monospace(join_args_simple(&resolved.args));
                        ui.end_row();
                    });
            });
        }
        Err(err) => {
            card_frame(t).show(ui, |ui| {
                ui.set_width(ui.available_width());
                status_dot_label(ui, t, "Invalid input", t.danger);
                ui.add_space(SPACE_SM);
                ui.label(RichText::new(err).color(t.danger));
            });
        }
    }
}
