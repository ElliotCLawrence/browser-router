use crate::{format_list_csv, parse_list_csv, BrowserRouterApp};
use browser_router_core::config::{BrowserTarget, Rule};
use eframe::egui;

fn target_display_name(target: &BrowserTarget) -> String {
    match target {
        BrowserTarget::Named(name) => name.clone(),
        BrowserTarget::Inline(def) => format!("Inline ({})", def.executable),
    }
}

pub fn show(app: &mut BrowserRouterApp, ui: &mut egui::Ui) {
    // Fallback default browser row
    ui.group(|ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Fallback default browser:").strong());
            let browser_names: Vec<String> = app.config.browsers.keys().cloned().collect();
            let current_label = target_display_name(&app.config.default);
            egui::ComboBox::from_id_salt("default_browser_combo")
                .selected_text(current_label)
                .show_ui(ui, |ui| {
                    for name in &browser_names {
                        let target = BrowserTarget::Named(name.clone());
                        if ui
                            .selectable_value(&mut app.config.default, target, name)
                            .changed()
                        {
                            app.dirty = true;
                        }
                    }
                });
            ui.label(
                egui::RichText::new("Used when no rule matches.")
                    .weak()
                    .small(),
            );
        });
    });

    ui.add_space(8.0);

    let available_height = ui.available_height();
    ui.columns(2, |columns| {
        // Left column: ordered rule list
        let left = &mut columns[0];
        left.set_min_height(available_height);
        left.horizontal(|ui| {
            ui.label(egui::RichText::new("Rules (top = highest priority)").strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("+ Add Rule").clicked() {
                    let rule = Rule {
                        name: Some("New rule".to_string()),
                        sources: vec![],
                        window_titles: vec![],
                        domains: vec![],
                        urls: vec![],
                        modifiers: vec![],
                        browser: app.first_browser_target(),
                        extra_args: vec![],
                    };
                    app.config.rules.push(rule);
                    app.selected_rule = Some(app.config.rules.len() - 1);
                    app.dirty = true;
                }
            });
        });

        left.separator();

        if app.config.rules.is_empty() {
            left.label(
                egui::RichText::new(
                    "No rules yet. Click '+ Add Rule' or create one from the Recent Clicks tab.",
                )
                .weak(),
            );
        }

        let mut move_up = None;
        let mut move_down = None;
        let mut duplicate_idx = None;
        let mut delete_idx = None;

        egui::ScrollArea::vertical()
            .id_salt("rules_list_scroll")
            .max_height((available_height - 90.0).max(160.0))
            .show(left, |ui| {
                for (i, rule) in app.config.rules.iter().enumerate() {
                    let is_selected = app.selected_rule == Some(i);
                    let title = rule
                        .name
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or("(Unnamed rule)");
                    let mut summary_parts = Vec::new();
                    if !rule.sources.is_empty() {
                        summary_parts.push(format!("src: {}", rule.sources.join("|")));
                    }
                    if !rule.domains.is_empty() {
                        summary_parts.push(format!("domain: {}", rule.domains.join("|")));
                    }
                    if !rule.window_titles.is_empty() {
                        summary_parts.push(format!("title: {}", rule.window_titles.join("|")));
                    }
                    if !rule.urls.is_empty() {
                        summary_parts.push(format!("url: {}", rule.urls.join("|")));
                    }
                    if !rule.modifiers.is_empty() {
                        summary_parts.push(format!("mod: {}", rule.modifiers.join("|")));
                    }
                    let summary = if summary_parts.is_empty() {
                        "⚠ Needs at least one condition".to_string()
                    } else {
                        summary_parts.join("  AND  ")
                    };

                    let frame = egui::Frame::group(ui.style()).fill(if is_selected {
                        ui.visuals().selection.bg_fill
                    } else {
                        ui.visuals().faint_bg_color
                    });

                    let response = frame.show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(format!("{}.", i + 1)).weak());
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(title).strong());
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{}  →  {}",
                                        summary,
                                        target_display_name(&rule.browser)
                                    ))
                                    .small(),
                                );
                            });
                        });
                    });
                    if response.response.interact(egui::Sense::click()).clicked() {
                        app.selected_rule = Some(i);
                    }
                    ui.add_space(4.0);
                }
            });

        if let Some(sel) = app.selected_rule {
            if sel < app.config.rules.len() {
                left.separator();
                left.horizontal(|ui| {
                    if ui.add_enabled(sel > 0, egui::Button::new("↑ Up")).clicked() {
                        move_up = Some(sel);
                    }
                    if ui
                        .add_enabled(
                            sel + 1 < app.config.rules.len(),
                            egui::Button::new("↓ Down"),
                        )
                        .clicked()
                    {
                        move_down = Some(sel);
                    }
                    if ui.button("Duplicate").clicked() {
                        duplicate_idx = Some(sel);
                    }
                    if ui
                        .button(
                            egui::RichText::new("Delete").color(egui::Color32::from_rgb(220, 38, 38)),
                        )
                        .clicked()
                    {
                        delete_idx = Some(sel);
                    }
                });
            }
        }

        if let Some(i) = move_up {
            app.config.rules.swap(i, i - 1);
            app.selected_rule = Some(i - 1);
            app.dirty = true;
        } else if let Some(i) = move_down {
            app.config.rules.swap(i, i + 1);
            app.selected_rule = Some(i + 1);
            app.dirty = true;
        } else if let Some(i) = duplicate_idx {
            let mut copy = app.config.rules[i].clone();
            if let Some(ref mut name) = copy.name {
                name.push_str(" (copy)");
            }
            app.config.rules.insert(i + 1, copy);
            app.selected_rule = Some(i + 1);
            app.dirty = true;
        } else if let Some(i) = delete_idx {
            app.config.rules.remove(i);
            app.selected_rule = if app.config.rules.is_empty() {
                None
            } else {
                Some(i.min(app.config.rules.len() - 1))
            };
            app.dirty = true;
        }

        // Right column: rule editor
        let right = &mut columns[1];
        right.label(egui::RichText::new("Rule Editor").strong());
        right.separator();

        let Some(sel) = app.selected_rule else {
            right.label(egui::RichText::new("Select a rule on the left to edit it.").weak());
            return;
        };
        if sel >= app.config.rules.len() {
            app.selected_rule = None;
            return;
        }

        let browser_names: Vec<String> = app.config.browsers.keys().cloned().collect();
        let rule = &mut app.config.rules[sel];
        let mut changed = false;

        egui::Grid::new("rule_editor_grid")
            .num_columns(2)
            .spacing([12.0, 10.0])
            .show(right, |ui| {
                ui.label("Name:");
                let mut name_buf = rule.name.clone().unwrap_or_default();
                if ui
                    .add(egui::TextEdit::singleline(&mut name_buf).desired_width(f32::INFINITY))
                    .changed()
                {
                    rule.name = if name_buf.trim().is_empty() {
                        None
                    } else {
                        Some(name_buf)
                    };
                    changed = true;
                }
                ui.end_row();

                ui.label("Target browser:");
                let current_label = target_display_name(&rule.browser);
                egui::ComboBox::from_id_salt("rule_browser_combo")
                    .selected_text(current_label)
                    .show_ui(ui, |ui| {
                        for name in &browser_names {
                            if ui
                                .selectable_value(
                                    &mut rule.browser,
                                    BrowserTarget::Named(name.clone()),
                                    name,
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        }
                    });
                ui.end_row();

                ui.label("Sources:");
                let mut buf = format_list_csv(&rule.sources);
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut buf)
                            .hint_text("slack, ms-teams")
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    rule.sources = parse_list_csv(&buf);
                    changed = true;
                }
                ui.end_row();

                ui.label("Domains:");
                let mut buf = format_list_csv(&rule.domains);
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut buf)
                            .hint_text("*.atlassian.net, atlassian.net")
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    rule.domains = parse_list_csv(&buf);
                    changed = true;
                }
                ui.end_row();

                ui.label("Window titles:");
                let mut buf = format_list_csv(&rule.window_titles);
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut buf)
                            .hint_text("* - Slack*")
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    rule.window_titles = parse_list_csv(&buf);
                    changed = true;
                }
                ui.end_row();

                ui.label("Full URLs:");
                let mut buf = format_list_csv(&rule.urls);
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut buf)
                            .hint_text("https://example.com/admin/*")
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    rule.urls = parse_list_csv(&buf);
                    changed = true;
                }
                ui.end_row();

                ui.label("Modifiers:");
                let mut buf = format_list_csv(&rule.modifiers);
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut buf)
                            .hint_text("alt, shift, ctrl+shift")
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    rule.modifiers = parse_list_csv(&buf);
                    changed = true;
                }
                ui.end_row();

                ui.label("Extra CLI args:");
                let mut buf = crate::join_args_simple(&rule.extra_args);
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut buf)
                            .hint_text("--new-window  or  --app={url}")
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    rule.extra_args = crate::split_args_simple(&buf);
                    changed = true;
                }
                ui.end_row();
            });

        if changed {
            app.dirty = true;
        }

        let has_condition = !rule.sources.is_empty()
            || !rule.domains.is_empty()
            || !rule.window_titles.is_empty()
            || !rule.urls.is_empty()
            || !rule.modifiers.is_empty();

        right.add_space(12.0);
        if !has_condition {
            right.label(
                egui::RichText::new(
                    "⚠ Add at least one condition (Sources, Domains, Window titles, Full URLs, or Modifiers) before saving.",
                )
                .color(egui::Color32::from_rgb(220, 38, 38)),
            );
        } else {
            right.label(
                egui::RichText::new(
                    "Tip: Comma-separated values within a field use OR. Different fields combine with AND. Wildcards support * and ? (case-insensitive).",
                )
                .weak()
                .small(),
            );
        }
    });
}
