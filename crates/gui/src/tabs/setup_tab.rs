use crate::BrowserRouterApp;
use browser_router_core::registry;
use eframe::egui;
use std::path::PathBuf;

pub fn show(app: &mut BrowserRouterApp, ui: &mut egui::Ui) {
    ui.group(|ui| {
        ui.label(egui::RichText::new("Active Config File").strong());
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.config_path_input)
                    .desired_width((ui.available_width() - 120.0).max(200.0)),
            );
            if ui.button("Load / Switch").clicked() {
                let target = PathBuf::from(app.config_path_input.trim());
                app.load_from_path(target);
            }
        });
        ui.label(
            egui::RichText::new(
                "Tip: Keep rules.json in the same folder as browser-router.exe (typically %LOCALAPPDATA%\\BrowserRouter).",
            )
            .weak()
            .small(),
        );
    });

    ui.add_space(10.0);

    ui.group(|ui| {
        ui.label(egui::RichText::new("Windows Default Browser Registration (HKCU)").strong());
        ui.add_space(4.0);

        match &app.registered_cmd {
            Some(cmd) => {
                ui.label(
                    egui::RichText::new("● Registered in HKEY_CURRENT_USER")
                        .color(egui::Color32::from_rgb(22, 163, 74))
                        .strong(),
                );
                ui.monospace(cmd);
            }
            None => {
                ui.label(
                    egui::RichText::new("○ Not registered yet")
                        .color(egui::Color32::from_rgb(217, 119, 6))
                        .strong(),
                );
            }
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label("Router executable:");
            ui.add(
                egui::TextEdit::singleline(&mut app.router_exe_input)
                    .hint_text(r"%LOCALAPPDATA%\BrowserRouter\browser-router.exe")
                    .desired_width(f32::INFINITY),
            );
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Register Browser Router (HKCU)").clicked() {
                let path = PathBuf::from(app.router_exe_input.trim());
                match registry::register_exe(&path) {
                    Ok(registered_path) => {
                        app.refresh_registration();
                        app.set_status(
                            format!(
                                "Registered {registered_path}. Now open Windows Default Apps and choose Browser Router for HTTP and HTTPS."
                            ),
                            false,
                        );
                    }
                    Err(err) => app.set_status(err, true),
                }
            }

            if ui.button("Open Windows Default Apps").clicked() {
                if let Err(err) = registry::open_default_apps_settings() {
                    app.set_status(err, true);
                }
            }

            if ui
                .button(
                    egui::RichText::new("Unregister").color(egui::Color32::from_rgb(220, 38, 38)),
                )
                .clicked()
            {
                match registry::unregister() {
                    Ok(()) => {
                        app.refresh_registration();
                        app.set_status("Removed Browser Router HKCU registry entries.", false);
                    }
                    Err(err) => app.set_status(err, true),
                }
            }
        });

        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(
                "No admin rights needed. Windows blocks silent changes to the UserChoice hash, so after registering, select Browser Router once for HTTP and HTTPS in Settings → Apps → Default apps.",
            )
            .weak()
            .small(),
        );
    });
}
