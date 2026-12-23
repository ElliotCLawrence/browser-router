use crate::theme::{
    card_frame, danger_button, empty_state, list_item_frame, muted_label, neutral_tag,
    section_header, status_dot_label, ThemeTokens, SPACE_MD, SPACE_SM, SPACE_XS,
};
use crate::{format_list_csv, join_args_simple, parse_list_csv, split_args_simple, BrowserRouterApp};
use browser_router_core::config::{BrowserTarget, Rule};
use eframe::egui::{self, RichText};

fn target_display_name(target: &BrowserTarget) -> String {
    match target {
        BrowserTarget::Named(name) => name.clone(),
        BrowserTarget::Inline(def) => format!("Inline ({})", def.executable),
    }
}

pub fn show(app: &mut BrowserRouterApp, ui: &mut egui::Ui, t: ThemeTokens) {
    // Fallback default browser card
    card_frame(t).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Fallback default browser:")
                    .color(t.text_primary)
                    .strong(),
            );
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
            muted_label(ui, t, "Used whenever no rule matches.");
        });
    });

    ui.add_space(SPACE_MD);

    let available_height = ui.available_height();
    ui.columns(2, |columns| {
        // Left column: ordered rule list
        let left = &mut columns[0];
        left.horizontal(|ui| {
            ui.label(
                RichText::new("Priority Order")
                    .color(t.text_primary)
                    .size(14.0)
                    .strong(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let cmd = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
                if ui
                    .button("+ Add Rule")
                    .on_hover_text(format!("Add a new routing rule ({cmd}+N)"))
                    .clicked()
                {
                    app.add_blank_rule();
                }
            });
        });
        left.add_space(SPACE_XS);

        if app.config.rules.is_empty() {
            empty_state(
                left,
                t,
                "No rules configured yet",
                "Click '+ Add Rule' above, or switch to Recent Clicks to create a rule from a real link click.",
            );
        }

        let mut move_up = None;
        let mut move_down = None;
        let mut duplicate_idx = None;
        let mut delete_idx = None;

        egui::ScrollArea::vertical()
            .id_salt("rules_list_scroll")
            .max_height((available_height - 96.0).max(160.0))
            .show(left, |ui| {
                for (i, rule) in app.config.rules.iter().enumerate() {
                    let is_selected = app.selected_rule == Some(i);
                    let title = rule
                        .name
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or("(Unnamed rule)");

                    let has_condition = !rule.sources.is_empty()
                        || !rule.domains.is_empty()
                        || !rule.window_titles.is_empty()
                        || !rule.urls.is_empty()
                        || !rule.modifiers.is_empty();

                    let resp = list_item_frame(t, is_selected)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                muted_label(ui, t, &format!("#{}", i + 1));
                                ui.label(RichText::new(title).color(t.text_primary).strong());
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        muted_label(
                                            ui,
                                            t,
                                            &format!("→ {}", target_display_name(&rule.browser)),
                                        );
                                    },
                                );
                            });

                            ui.add_space(SPACE_XS);
                            ui.horizontal_wrapped(|ui| {
                                if !has_condition {
                                    status_dot_label(ui, t, "Needs condition", t.danger);
                                }
                                if !rule.modifiers.is_empty() {
                                    neutral_tag(
                                        ui,
                                        t,
                                        &format!("mod: {}", rule.modifiers.join(" | ")),
                                    );
                                }
                                if !rule.sources.is_empty() {
                                    neutral_tag(
                                        ui,
                                        t,
                                        &format!("src: {}", rule.sources.join(" | ")),
                                    );
                                }
                                if !rule.domains.is_empty() {
                                    neutral_tag(
                                        ui,
                                        t,
                                        &format!("dom: {}", rule.domains.join(" | ")),
                                    );
                                }
                                if !rule.window_titles.is_empty() {
                                    neutral_tag(
                                        ui,
                                        t,
                                        &format!("title: {}", rule.window_titles.join(" | ")),
                                    );
                                }
                                if !rule.urls.is_empty() {
                                    neutral_tag(
                                        ui,
                                        t,
                                        &format!("url: {}", rule.urls.join(" | ")),
                                    );
                                }
                            });
                        })
                        .response
                        .interact(egui::Sense::click());

                    if resp.clicked() {
                        app.selected_rule = Some(i);
                    }
                    ui.add_space(6.0);
                }
            });

        if let Some(sel) = app.selected_rule {
            if sel < app.config.rules.len() {
                left.add_space(SPACE_XS);
                left.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(sel > 0, egui::Button::new("↑ Up"))
                        .on_hover_text("Raise priority (evaluate sooner)")
                        .clicked()
                    {
                        move_up = Some(sel);
                    }
                    if ui
                        .add_enabled(
                            sel + 1 < app.config.rules.len(),
                            egui::Button::new("↓ Down"),
                        )
                        .on_hover_text("Lower priority (evaluate later)")
                        .clicked()
                    {
                        move_down = Some(sel);
                    }
                    if ui
                        .button("Duplicate")
                        .on_hover_text("Clone this rule below")
                        .clicked()
                    {
                        duplicate_idx = Some(sel);
                    }
                    if danger_button(ui, t, "Delete")
                        .on_hover_text("Remove the selected rule")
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

        // Right column: rule editor card
        let right = &mut columns[1];
        let Some(sel) = app.selected_rule else {
            empty_state(
                right,
                t,
                "No rule selected",
                "Select a rule on the left (or use ↑ / ↓ arrow keys) to edit its conditions and target browser.",
            );
            return;
        };
        if sel >= app.config.rules.len() {
            app.selected_rule = None;
            return;
        }

        let browser_names: Vec<String> = app.config.browsers.keys().cloned().collect();
        let mut test_rule_clone: Option<Rule> = None;
        let mut changed = false;

        card_frame(t).show(right, |ui| {
            ui.set_width(ui.available_width());
            let rule = &mut app.config.rules[sel];

            ui.horizontal(|ui| {
                section_header(
                    ui,
                    t,
                    &format!("Edit Rule #{}", sel + 1),
                    "All non-empty fields combine with AND.",
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button("Test this rule →")
                        .on_hover_text("Load this rule's pattern into the Test Rules tab")
                        .clicked()
                    {
                        test_rule_clone = Some(rule.clone());
                    }
                });
            });
            ui.add_space(SPACE_SM);
            ui.separator();
            ui.add_space(SPACE_SM);

            egui::Grid::new("rule_editor_grid")
                .num_columns(2)
                .spacing([12.0, 10.0])
                .show(ui, |ui| {
                    ui.label("Name");
                    let mut name_buf = rule.name.clone().unwrap_or_default();
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut name_buf)
                                .hint_text("Descriptive label")
                                .desired_width(f32::INFINITY),
                        )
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

                    ui.label("Target browser");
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

                    ui.label("Sources");
                    let mut buf = format_list_csv(&rule.sources);
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut buf)
                                .hint_text("slack, ms-teams, claude")
                                .desired_width(f32::INFINITY),
                        )
                        .changed()
                    {
                        rule.sources = parse_list_csv(&buf);
                        changed = true;
                    }
                    ui.end_row();

                    ui.label("Domains");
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

                    ui.label("Modifiers");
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

                    ui.label("Window titles");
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

                    ui.label("Full URLs");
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

                    ui.label("Extra CLI args");
                    let mut buf = join_args_simple(&rule.extra_args);
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut buf)
                                .hint_text("--new-window  or  --app={url}")
                                .desired_width(f32::INFINITY),
                        )
                        .changed()
                    {
                        rule.extra_args = split_args_simple(&buf);
                        changed = true;
                    }
                    ui.end_row();
                });

            let has_condition = !rule.sources.is_empty()
                || !rule.domains.is_empty()
                || !rule.window_titles.is_empty()
                || !rule.urls.is_empty()
                || !rule.modifiers.is_empty();

            ui.add_space(SPACE_MD);
            if !has_condition {
                status_dot_label(ui, t, "Add at least one condition before saving", t.danger);
            } else {
                muted_label(
                    ui,
                    t,
                    "Comma-separated values within a field use OR. Wildcards support * and ? (case-insensitive).",
                );
            }
        });

        if changed {
            app.dirty = true;
        }
        if let Some(rule_to_test) = test_rule_clone {
            app.populate_tester_from_rule(&rule_to_test);
        }
    });
}
