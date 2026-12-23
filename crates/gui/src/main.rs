#![cfg_attr(not(test), windows_subsystem = "windows")]

mod tabs;

use browser_router_core::browsers::{self, DetectedBrowser};
use browser_router_core::config::{self, BrowserDef, BrowserTarget, Config, Rule};
use browser_router_core::log_parser::{self, LogEntry};
use browser_router_core::registry;
use eframe::egui;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Rules,
    Browsers,
    Tester,
    Logs,
    Setup,
}

#[derive(Debug, Clone)]
pub struct StatusMessage {
    pub text: String,
    pub is_error: bool,
}

pub struct BrowserRouterApp {
    pub active_tab: Tab,
    pub config_path: PathBuf,
    pub config_path_input: String,
    pub config: Config,
    pub dirty: bool,
    pub status: Option<StatusMessage>,

    // Rules tab state
    pub selected_rule: Option<usize>,

    // Browsers tab state
    pub detected_browsers: Vec<DetectedBrowser>,
    pub new_browser_id: String,
    pub new_browser_exe: String,
    pub new_browser_args: String,
    pub rename_buffer: Option<(String, String)>,

    // Tester tab state
    pub test_url: String,
    pub test_source: String,
    pub test_title: String,
    pub test_mod_alt: bool,
    pub test_mod_shift: bool,
    pub test_mod_ctrl: bool,

    // Logs tab state
    pub logs: Vec<LogEntry>,
    pub log_error: Option<String>,

    // Setup tab state
    pub router_exe_input: String,
    pub registered_cmd: Option<String>,
}

fn default_starter_config(detected: &[DetectedBrowser]) -> Config {
    let mut browsers = BTreeMap::new();
    for b in detected {
        let mut id = b.suggested_id.clone();
        let mut suffix = 2usize;
        while browsers.contains_key(&id) {
            id = format!("{}_{suffix}", b.suggested_id);
            suffix += 1;
        }
        browsers.insert(
            id,
            BrowserDef {
                executable: b.executable.clone(),
                args: b.args.clone(),
            },
        );
    }

    if browsers.is_empty() {
        browsers.insert(
            "chrome".to_string(),
            BrowserDef {
                executable: r"C:\Program Files\Google\Chrome\Application\chrome.exe".to_string(),
                args: vec!["--profile-directory=Default".to_string()],
            },
        );
    }

    let first_id = browsers.keys().next().cloned().unwrap_or_default();
    Config {
        log_file: Some("browser-router.log".to_string()),
        default: BrowserTarget::Named(first_id),
        browsers,
        rules: Vec::new(),
    }
}

fn detect_default_router_exe() -> String {
    let bin_name = if cfg!(windows) {
        "browser-router.exe"
    } else {
        "browser-router"
    };

    if let Ok(dir) = config::exe_dir() {
        let sibling = dir.join(bin_name);
        if sibling.exists() {
            return sibling.to_string_lossy().to_string();
        }
    }
    if let Some(bin_dir) = config::default_binary_dir() {
        let installed = bin_dir.join(bin_name);
        return installed.to_string_lossy().to_string();
    }
    bin_name.to_string()
}

pub fn format_list_csv(items: &[String]) -> String {
    items.join(", ")
}

pub fn parse_list_csv(input: &str) -> Vec<String> {
    input
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

pub fn split_args_simple(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut started = false;

    for ch in input.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                started = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if started {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            c => {
                current.push(c);
                started = true;
            }
        }
    }
    if started {
        args.push(current);
    }
    args
}

pub fn join_args_simple(args: &[String]) -> String {
    args.iter()
        .map(|arg| {
            if arg.contains(char::is_whitespace) && !arg.starts_with('"') {
                format!("\"{arg}\"")
            } else {
                arg.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl BrowserRouterApp {
    pub fn new(explicit_config: Option<PathBuf>) -> Self {
        let detected_browsers = browsers::detect_installed_browsers();
        let config_path = config::resolve_gui_config_path(explicit_config.as_deref());
        let (config, status) = if config_path.exists() {
            match config::load_config(&config_path) {
                Ok(cfg) => (
                    cfg,
                    Some(StatusMessage {
                        text: format!("Loaded {}", config_path.display()),
                        is_error: false,
                    }),
                ),
                Err(err) => (
                    default_starter_config(&detected_browsers),
                    Some(StatusMessage {
                        text: format!("Error loading config: {err}"),
                        is_error: true,
                    }),
                ),
            }
        } else {
            (
                default_starter_config(&detected_browsers),
                Some(StatusMessage {
                    text: format!(
                        "No rules.json found yet — initialized from detected browsers. Click Save to create {}.",
                        config_path.display()
                    ),
                    is_error: false,
                }),
            )
        };

        let selected_rule = if config.rules.is_empty() {
            None
        } else {
            Some(0)
        };
        let config_path_input = config_path.to_string_lossy().to_string();

        let mut app = Self {
            active_tab: Tab::Rules,
            config_path,
            config_path_input,
            config,
            dirty: false,
            status,
            selected_rule,
            detected_browsers,
            new_browser_id: String::new(),
            new_browser_exe: String::new(),
            new_browser_args: String::new(),
            rename_buffer: None,
            test_url: "https://myteam.atlassian.net/wiki".to_string(),
            test_source: "slack".to_string(),
            test_title: String::new(),
            test_mod_alt: false,
            test_mod_shift: false,
            test_mod_ctrl: false,
            logs: Vec::new(),
            log_error: None,
            router_exe_input: detect_default_router_exe(),
            registered_cmd: registry::registered_command(),
        };
        app.refresh_logs();
        app
    }

    pub fn set_status(&mut self, text: impl Into<String>, is_error: bool) {
        self.status = Some(StatusMessage {
            text: text.into(),
            is_error,
        });
    }

    pub fn save(&mut self) {
        match config::save_config(&self.config_path, &self.config) {
            Ok(()) => {
                self.dirty = false;
                self.set_status(format!("Saved {}", self.config_path.display()), false);
            }
            Err(err) => {
                self.set_status(format!("Cannot save: {err}"), true);
            }
        }
    }

    pub fn load_from_path(&mut self, path: PathBuf) {
        match config::load_config(&path) {
            Ok(cfg) => {
                self.config_path = path.clone();
                self.config_path_input = path.to_string_lossy().to_string();
                self.config = cfg;
                self.dirty = false;
                self.selected_rule = if self.config.rules.is_empty() {
                    None
                } else {
                    Some(0)
                };
                self.rename_buffer = None;
                self.refresh_logs();
                self.set_status(format!("Loaded {}", path.display()), false);
            }
            Err(err) => {
                self.set_status(format!("Failed to load: {err}"), true);
            }
        }
    }

    pub fn reload(&mut self) {
        let path = self.config_path.clone();
        self.load_from_path(path);
    }

    pub fn active_log_path(&self) -> PathBuf {
        let name = self
            .config
            .log_file
            .as_deref()
            .unwrap_or("browser-router.log");
        config::resolve_log_path_for_config(name, Some(&self.config_path))
    }

    pub fn refresh_logs(&mut self) {
        let path = self.active_log_path();
        match log_parser::read_recent_logs(&path, 200) {
            Ok(entries) => {
                self.logs = entries;
                self.log_error = None;
            }
            Err(err) => {
                self.logs.clear();
                self.log_error = Some(err);
            }
        }
    }

    pub fn refresh_registration(&mut self) {
        self.registered_cmd = registry::registered_command();
    }

    pub fn first_browser_target(&self) -> BrowserTarget {
        if let BrowserTarget::Named(ref name) = self.config.default {
            if self.config.browsers.contains_key(name) {
                return BrowserTarget::Named(name.clone());
            }
        }
        self.config
            .browsers
            .keys()
            .next()
            .cloned()
            .map(BrowserTarget::Named)
            .unwrap_or_else(|| self.config.default.clone())
    }

    pub fn add_rule_and_select(&mut self, rule: Rule) {
        self.config.rules.insert(0, rule);
        self.selected_rule = Some(0);
        self.dirty = true;
        self.active_tab = Tab::Rules;
    }

    pub fn browser_in_use(&self, name: &str) -> bool {
        if matches!(&self.config.default, BrowserTarget::Named(n) if n == name) {
            return true;
        }
        self.config
            .rules
            .iter()
            .any(|r| matches!(&r.browser, BrowserTarget::Named(n) if n == name))
    }
}

impl eframe::App for BrowserRouterApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Ctrl+S shortcut to save
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            self.save();
        }

        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.heading("Browser Router");
                ui.separator();

                ui.selectable_value(&mut self.active_tab, Tab::Rules, "Rules");
                ui.selectable_value(&mut self.active_tab, Tab::Browsers, "Browsers & Profiles");
                ui.selectable_value(&mut self.active_tab, Tab::Tester, "Test Rules");
                if ui
                    .selectable_value(&mut self.active_tab, Tab::Logs, "Recent Clicks")
                    .clicked()
                {
                    self.refresh_logs();
                }
                if ui
                    .selectable_value(&mut self.active_tab, Tab::Setup, "Setup & Registration")
                    .clicked()
                {
                    self.refresh_registration();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let save_label = if self.dirty { "Save *" } else { "Save" };
                    let save_btn = if self.dirty {
                        egui::Button::new(
                            egui::RichText::new(save_label)
                                .strong()
                                .color(egui::Color32::WHITE),
                        )
                        .fill(egui::Color32::from_rgb(37, 99, 235))
                    } else {
                        egui::Button::new(save_label)
                    };
                    if ui.add(save_btn).on_hover_text("Save rules.json (Ctrl+S)").clicked() {
                        self.save();
                    }
                    if ui.button("Reload").on_hover_text("Reload rules.json from disk").clicked() {
                        self.reload();
                    }
                    if self.dirty {
                        ui.label(
                            egui::RichText::new("Unsaved changes")
                                .color(egui::Color32::from_rgb(217, 119, 6))
                                .small(),
                        );
                    }
                });
            });
            ui.add_space(4.0);
        });

        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some(ref status) = self.status {
                    let color = if status.is_error {
                        egui::Color32::from_rgb(220, 38, 38)
                    } else {
                        egui::Color32::from_rgb(22, 163, 74)
                    };
                    ui.label(egui::RichText::new(&status.text).color(color).small());
                } else {
                    ui.label(
                        egui::RichText::new(format!("Config: {}", self.config_path.display()))
                            .weak()
                            .small(),
                    );
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| match self.active_tab {
            Tab::Rules => tabs::rules_tab::show(self, ui),
            Tab::Browsers => tabs::browsers_tab::show(self, ui),
            Tab::Tester => tabs::tester_tab::show(self, ui),
            Tab::Logs => tabs::logs_tab::show(self, ui),
            Tab::Setup => tabs::setup_tab::show(self, ui),
        });
    }
}

fn parse_config_arg() -> Option<PathBuf> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--config" {
            return args.get(i + 1).map(PathBuf::from);
        }
        i += 1;
    }
    None
}

fn main() -> eframe::Result<()> {
    let explicit_config = parse_config_arg();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Browser Router")
            .with_inner_size([1020.0, 700.0])
            .with_min_inner_size([780.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Browser Router",
        options,
        Box::new(move |cc| {
            let mut visuals = egui::Visuals::light();
            if cc.egui_ctx.style().visuals.dark_mode {
                visuals = egui::Visuals::dark();
            }
            cc.egui_ctx.set_visuals(visuals);
            Ok(Box::new(BrowserRouterApp::new(explicit_config)))
        }),
    )
}
