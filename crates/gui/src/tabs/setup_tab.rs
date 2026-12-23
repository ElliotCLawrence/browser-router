use crate::theme::{
    card_frame, danger_button, muted_label, primary_button, section_header, status_dot_label,
    ThemeTokens, SPACE_MD, SPACE_SM,
};
use crate::BrowserRouterApp;
use browser_router_core::registry;
use eframe::egui;
use std::path::PathBuf;

pub fn show(app: &mut BrowserRouterApp, ui: &mut egui::Ui, t: ThemeTokens) {
    let config_tip = if cfg!(windows) {
        r"Keep rules.json in the same folder as browser-router.exe (typically %LOCALAPPDATA%\BrowserRouter)."
    } else if cfg!(target_os = "macos") {
        "Store rules.json in ~/Library/Application Support/BrowserRouter/rules.json."
    } else {
        "Store rules.json in ~/.config/browser-router/rules.json."
    };

    card_frame(t).show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_header(ui, t, "Active Config File", config_tip);
        ui.add_space(SPACE_SM);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.config_path_input)
                    .desired_width((ui.available_width() - 130.0).max(200.0)),
            );
            if ui.button("Load / Switch").clicked() {
                let target = PathBuf::from(app.config_path_input.trim());
                app.load_from_path(target);
            }
        });
    });

    ui.add_space(SPACE_MD);

    let (heading, reg_label, settings_label, note, status_ok, register_btn) = if cfg!(windows) {
        (
            "Windows Default Browser Registration (HKCU)",
            "Registered in HKEY_CURRENT_USER",
            "Open Windows Default Apps",
            "No admin rights needed. Windows protects the UserChoice hash, so after registering, select Browser Router once for HTTP and HTTPS in Settings → Apps → Default apps.",
            "Now open Windows Default Apps and choose Browser Router for HTTP and HTTPS.",
            "Register Browser Router",
        )
    } else if cfg!(target_os = "macos") {
        (
            "macOS Default Browser Registration (BrowserRouter.app)",
            "Registered BrowserRouter.app",
            "Open System Settings",
            "Creates ~/Applications/BrowserRouter.app (LSUIElement background bundle) and registers it with Launch Services. Then select Browser Router in System Settings → Desktop & Dock → Default web browser.",
            "Now open System Settings → Desktop & Dock → Default web browser and pick Browser Router.",
            "Register BrowserRouter.app",
        )
    } else {
        (
            "Linux Default Browser Registration (XDG .desktop)",
            "Installed browser-router.desktop",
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

    card_frame(t).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            section_header(ui, t, heading, "");
            if app.registered_cmd.is_some() {
                status_dot_label(ui, t, reg_label, t.success);
            } else {
                status_dot_label(ui, t, "Not registered yet", t.warning);
            }
        });

        if let Some(ref cmd) = app.registered_cmd {
            ui.add_space(SPACE_SM);
            muted_label(ui, t, "Registered command:");
            ui.monospace(cmd);
        }

        ui.add_space(SPACE_MD);
        ui.horizontal(|ui| {
            muted_label(ui, t, "Router executable:");
            ui.add(
                egui::TextEdit::singleline(&mut app.router_exe_input)
                    .hint_text(exe_hint)
                    .desired_width(f32::INFINITY),
            );
        });

        ui.add_space(SPACE_MD);
        ui.horizontal_wrapped(|ui| {
            if primary_button(ui, t, register_btn).clicked() {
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

            if danger_button(ui, t, "Unregister").clicked() {
                match registry::unregister() {
                    Ok(()) => {
                        app.refresh_registration();
                        app.set_status("Removed Browser Router registration.", false);
                    }
                    Err(err) => app.set_status(err, true),
                }
            }
        });

        ui.add_space(SPACE_SM);
        muted_label(ui, t, note);
    });
}
