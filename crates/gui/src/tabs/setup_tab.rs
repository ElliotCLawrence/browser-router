use crate::BrowserRouterApp;
use browser_router_core::registry;
use eframe::egui;
use std::path::PathBuf;

pub fn show(app: &mut BrowserRouterApp, ui: &mut egui::Ui) {
    let config_tip = if cfg!(windows) {
        r"Tip: Keep rules.json in the same folder as browser-router.exe (typically %LOCALAPPDATA%\BrowserRouter)."
    } else if cfg!(target_os = "macos") {
        "Tip: Store rules.json in ~/Library/Application Support/BrowserRouter/rules.json."
    } else {
        "Tip: Store rules.json in ~/.config/browser-router/rules.json."
    };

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
        ui.label(egui::RichText::new(config_tip).weak().small());
    });

    ui.add_space(10.0);

    let (heading, reg_label, settings_label, note, status_ok, register_btn) = if cfg!(windows) {
        (
            "Windows Default Browser Registration (HKCU)",
            "● Registered in HKEY_CURRENT_USER",
            "Open Windows Default Apps",
            "No admin rights needed. Windows blocks silent changes to the UserChoice hash, so after registering, select Browser Router once for HTTP and HTTPS in Settings → Apps → Default apps.",
            "Now open Windows Default Apps and choose Browser Router for HTTP and HTTPS.",
            "Register Browser Router (HKCU)",
        )
    } else if cfg!(target_os = "macos") {
        (
            "macOS Default Browser Registration (BrowserRouter.app)",
            "● Registered BrowserRouter.app",
            "Open System Settings",
            "Creates ~/Applications/BrowserRouter.app (LSUIElement background bundle) and registers it with Launch Services. Then select Browser Router in System Settings → Desktop & Dock → Default web browser.",
            "Now open System Settings → Desktop & Dock → Default web browser and pick Browser Router.",
            "Register BrowserRouter.app",
        )
    } else {
        (
            "Linux Default Browser Registration (XDG .desktop)",
            "● Installed browser-router.desktop",
            "Open Default Apps Settings",
            "Writes ~/.local/share/applications/browser-router.desktop and registers http/https handlers via xdg-settings and xdg-mime (no root required).",
            "Registered browser-router.desktop and updated XDG default browser handlers.",
            "Register (XDG .desktop)",
        )
    };

    let exe_hint = if cfg!(windows) {
        r"%LOCALAPPDATA%\BrowserRouter\browser-router.exe"
    } else if cfg!(target_os = "macos") {
        "~/Applications/BrowserRouter.app/Contents/MacOS/browser-router"
    } else {
        "~/.local/bin/browser-router"
    };

    ui.group(|ui| {
        ui.label(egui::RichText::new(heading).strong());
        ui.add_space(4.0);

        match &app.registered_cmd {
            Some(cmd) => {
                ui.label(
                    egui::RichText::new(reg_label)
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
                    .hint_text(exe_hint)
                    .desired_width(f32::INFINITY),
            );
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(register_btn).clicked() {
                let path = PathBuf::from(app.router_exe_input.trim());
                match registry::register_exe(&path) {
                    Ok(registered_path) => {
                        app.refresh_registration();
                        app.set_status(format!("Registered {registered_path}. {status_ok}"), false);
                    }
                    Err(err) => app.set_status(err, true),
                }
            }

            if ui.button(settings_label).clicked() {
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
                        app.set_status("Removed Browser Router registration.", false);
                    }
                    Err(err) => app.set_status(err, true),
                }
            }
        });

        ui.add_space(6.0);
        ui.label(egui::RichText::new(note).weak().small());
    });
}
