#![cfg_attr(not(test), windows_subsystem = "windows")]

mod tabs;
mod theme;

use browser_router_core::browsers::{self, DetectedBrowser};
use browser_router_core::config::{self, BrowserDef, BrowserTarget, Config, Rule};
use browser_router_core::log_parser::{self, LogEntry};
use browser_router_core::matcher;
use browser_router_core::registry;
use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke};
use std::collections::BTreeMap;
use std::path::PathBuf;
use theme::{primary_button, status_dot_label, ThemeTokens, SPACE_LG, SPACE_SM, SPACE_XS};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Rules,
    Browsers,
    Tester,
    Logs,
    Setup,
}

impl Tab {
    pub fn title(self) -> &'static str {
        match self {
            Tab::Rules => "Routing Rules",
            Tab::Browsers => "Browsers & Profiles",
            Tab::Tester => "Test Rules",
            Tab::Logs => "Recent Clicks",
            Tab::Setup => "Setup & Registration",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Tab::Rules => "Rules are evaluated top-to-bottom — the first matching rule wins.",
            Tab::Browsers => "Manage browser executables and auto-detected profile directories.",
            Tab::Tester => "Dry-run URLs, source apps, and held modifier keys against unsaved edits.",
            Tab::Logs => "Inspect recent link clicks and turn any entry into a routing rule.",
            Tab::Setup => "Configure your active rules.json path and OS default browser registration.",
        }
    }
}

#[derive(Debug, Clone)]
pub struct StatusMessage {
    pub text: String,
    pub is_error: bool,
}

pub struct BrowserRouterApp {
    pub active_tab: Tab,
    pub dark_mode: bool,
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
    pub log_filter: String,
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
    pub fn new(explicit_config: Option<PathBuf>, dark_mode: bool) -> Self {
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
            dark_mode,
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
            log_filter: String::new(),
            log_error: None,
            router_exe_input: detect_default_router_exe(),
            registered_cmd: registry::registered_command(),
        };
        app.refresh_logs();
        app
    }

    pub fn tokens(&self) -> ThemeTokens {
        ThemeTokens::for_mode(self.dark_mode)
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

    pub fn add_blank_rule(&mut self) {
        let rule = Rule {
            name: Some("New rule".to_string()),
            sources: vec![],
            window_titles: vec![],
            domains: vec![],
            urls: vec![],
            modifiers: vec![],
            browser: self.first_browser_target(),
            extra_args: vec![],
        };
        self.config.rules.push(rule);
        self.selected_rule = Some(self.config.rules.len() - 1);
        self.dirty = true;
    }

    pub fn add_rule_and_select(&mut self, rule: Rule) {
        self.config.rules.insert(0, rule);
        self.selected_rule = Some(0);
        self.dirty = true;
        self.active_tab = Tab::Rules;
    }

    pub fn populate_tester_from_rule(&mut self, rule: &Rule) {
        self.test_source = rule.sources.first().cloned().unwrap_or_else(|| "slack".to_string());
        self.test_title = rule
            .window_titles
            .first()
            .map(|t| t.replace('*', "Sample"))
            .unwrap_or_default();
        self.test_url = if let Some(u) = rule.urls.first() {
            u.replace('*', "test")
        } else if let Some(d) = rule.domains.first() {
            format!("https://{}/", d.trim_start_matches("*."))
        } else {
            "https://example.com/".to_string()
        };

        self.test_mod_alt = false;
        self.test_mod_shift = false;
        self.test_mod_ctrl = false;
        if let Some(expr) = rule.modifiers.first() {
            for part in expr.split('+') {
                match matcher::normalize_modifier(part) {
                    Some("alt") => self.test_mod_alt = true,
                    Some("shift") => self.test_mod_shift = true,
                    Some("ctrl") => self.test_mod_ctrl = true,
                    _ => {}
                }
            }
        }

        self.active_tab = Tab::Tester;
        self.set_status("Loaded rule into dry-run tester.", false);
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

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let cmd = egui::Modifiers::COMMAND;
        if ctx.input_mut(|i| i.consume_key(cmd, egui::Key::S)) {
            self.save();
        }
        if ctx.input_mut(|i| i.consume_key(cmd, egui::Key::R)) {
            if self.active_tab == Tab::Logs {
                self.refresh_logs();
            } else {
                self.reload();
            }
        }
        if self.active_tab == Tab::Rules && ctx.input_mut(|i| i.consume_key(cmd, egui::Key::N)) {
            self.add_blank_rule();
        }
        if ctx.input_mut(|i| i.consume_key(cmd, egui::Key::Num1)) {
            self.active_tab = Tab::Rules;
        }
        if ctx.input_mut(|i| i.consume_key(cmd, egui::Key::Num2)) {
            self.active_tab = Tab::Browsers;
        }
        if ctx.input_mut(|i| i.consume_key(cmd, egui::Key::Num3)) {
            self.active_tab = Tab::Tester;
        }
        if ctx.input_mut(|i| i.consume_key(cmd, egui::Key::Num4)) {
            self.active_tab = Tab::Logs;
            self.refresh_logs();
        }
        if ctx.input_mut(|i| i.consume_key(cmd, egui::Key::Num5)) {
            self.active_tab = Tab::Setup;
            self.refresh_registration();
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.rename_buffer = None;
        }

        if self.active_tab == Tab::Rules && !ctx.wants_keyboard_input() && !self.config.rules.is_empty() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)) {
                self.selected_rule = Some(match self.selected_rule {
                    Some(i) => (i + 1).min(self.config.rules.len() - 1),
                    None => 0,
                });
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)) {
                self.selected_rule = Some(match self.selected_rule {
                    Some(i) => i.saturating_sub(1),
                    None => 0,
                });
            }
        }
    }
}

fn nav_button(
    ui: &mut egui::Ui,
    t: ThemeTokens,
    selected: bool,
    label: &str,
    badge: Option<String>,
    dot_color: Option<egui::Color32>,
    shortcut: &str,
) -> egui::Response {
    let fill = if selected {
        t.accent_soft
    } else {
        egui::Color32::TRANSPARENT
    };
    let text_color = t.text_primary;

    let resp = egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if let Some(color) = dot_color {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 3.0, color);
                }
                let text = if selected {
                    RichText::new(label).color(text_color).strong().size(13.0)
                } else {
                    RichText::new(label).color(text_color).size(13.0)
                };
                ui.label(text);
                if let Some(b) = badge {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(b).color(t.text_muted).size(11.5));
                    });
                }
            });
        })
        .response
        .interact(egui::Sense::click());

    if resp.hovered() && !selected {
        ui.painter().rect_filled(
            resp.rect,
            CornerRadius::same(6),
            t.surface_hover.linear_multiply(0.55),
        );
    }

    resp.on_hover_text(format!("{label} ({shortcut})"))
}

impl eframe::App for BrowserRouterApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_shortcuts(ctx);
        let t = self.tokens();

        // Left navigation sidebar
        let sidebar_frame = egui::Frame::new()
            .fill(t.surface)
            .inner_margin(Margin::same(14))
            .stroke(Stroke::new(1.0_f32, t.border));

        egui::SidePanel::left("nav_sidebar")
            .exact_width(214.0)
            .resizable(false)
            .frame(sidebar_frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Browser Router")
                            .color(t.text_primary)
                            .size(15.5)
                            .strong(),
                    );
                    ui.label(
                        RichText::new(format!("v{VERSION}"))
                            .color(t.text_muted)
                            .size(11.0),
                    );
                });
                ui.add_space(SPACE_LG);

                let cmd_key = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };

                if nav_button(
                    ui,
                    t,
                    self.active_tab == Tab::Rules,
                    "Rules",
                    Some(self.config.rules.len().to_string()),
                    None,
                    &format!("{cmd_key}+1"),
                )
                .clicked()
                {
                    self.active_tab = Tab::Rules;
                }
                ui.add_space(2.0);
                if nav_button(
                    ui,
                    t,
                    self.active_tab == Tab::Browsers,
                    "Browsers & Profiles",
                    Some(self.config.browsers.len().to_string()),
                    None,
                    &format!("{cmd_key}+2"),
                )
                .clicked()
                {
                    self.active_tab = Tab::Browsers;
                }
                ui.add_space(2.0);
                if nav_button(
                    ui,
                    t,
                    self.active_tab == Tab::Tester,
                    "Test Rules",
                    None,
                    None,
                    &format!("{cmd_key}+3"),
                )
                .clicked()
                {
                    self.active_tab = Tab::Tester;
                }
                ui.add_space(2.0);
                if nav_button(
                    ui,
                    t,
                    self.active_tab == Tab::Logs,
                    "Recent Clicks",
                    Some(self.logs.len().to_string()),
                    None,
                    &format!("{cmd_key}+4"),
                )
                .clicked()
                {
                    self.active_tab = Tab::Logs;
                    self.refresh_logs();
                }
                ui.add_space(2.0);
                let reg_dot = if self.registered_cmd.is_some() {
                    Some(t.success)
                } else {
                    Some(t.warning)
                };
                if nav_button(
                    ui,
                    t,
                    self.active_tab == Tab::Setup,
                    "Setup",
                    None,
                    reg_dot,
                    &format!("{cmd_key}+5"),
                )
                .clicked()
                {
                    self.active_tab = Tab::Setup;
                    self.refresh_registration();
                }

                // Footer pinned to bottom of sidebar
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    let toggle_label = if self.dark_mode {
                        "☀  Light Mode"
                    } else {
                        "🌙  Dark Mode"
                    };
                    if ui
                        .add_sized(
                            [ui.available_width(), 30.0],
                            egui::Button::new(toggle_label).corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_text("Switch between Light and Dark theme")
                        .clicked()
                    {
                        self.dark_mode = !self.dark_mode;
                        self.tokens().apply(ctx);
                    }
                    ui.add_space(SPACE_SM);
                    let (label, color) = if self.registered_cmd.is_some() {
                        ("Registered", t.success)
                    } else {
                        ("Not registered", t.warning)
                    };
                    status_dot_label(ui, t, label, color);
                    ui.add_space(SPACE_XS);
                    ui.separator();
                });
            });

        // Bottom status bar
        let status_frame = egui::Frame::new()
            .fill(t.surface)
            .inner_margin(Margin::symmetric(16, 7))
            .stroke(Stroke::new(1.0_f32, t.border));
        egui::TopBottomPanel::bottom("status_bar")
            .frame(status_frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(ref status) = self.status {
                        let color = if status.is_error {
                            t.danger
                        } else {
                            t.success
                        };
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 3.5, color);
                        ui.label(RichText::new(&status.text).color(color).size(12.0));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(self.config_path.display().to_string())
                                .color(t.text_muted)
                                .size(11.0),
                        );
                    });
                });
            });

        // Main content area
        let content_frame = egui::Frame::new()
            .fill(t.bg_canvas)
            .inner_margin(Margin::same(18));
        egui::CentralPanel::default()
            .frame(content_frame)
            .show(ctx, |ui| {
                let cmd_key = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };

                // Unified view header
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(self.active_tab.title())
                                .color(t.text_primary)
                                .size(20.0)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(self.active_tab.subtitle())
                                .color(t.text_muted)
                                .size(12.5),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let save_label = if self.dirty { "Save *" } else { "Save" };
                        if primary_button(ui, t, save_label)
                            .on_hover_text(format!("Save rules.json ({cmd_key}+S)"))
                            .clicked()
                        {
                            self.save();
                        }
                        if ui
                            .button("Reload")
                            .on_hover_text(format!("Reload rules.json from disk ({cmd_key}+R)"))
                            .clicked()
                        {
                            self.reload();
                        }
                        if self.dirty {
                            status_dot_label(ui, t, "Unsaved", t.warning);
                        }
                    });
                });

                ui.add_space(SPACE_LG);

                match self.active_tab {
                    Tab::Rules => tabs::rules_tab::show(self, ui, t),
                    Tab::Browsers => tabs::browsers_tab::show(self, ui, t),
                    Tab::Tester => tabs::tester_tab::show(self, ui, t),
                    Tab::Logs => tabs::logs_tab::show(self, ui, t),
                    Tab::Setup => tabs::setup_tab::show(self, ui, t),
                }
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
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Browser Router")
        .with_inner_size([1080.0, 720.0])
        .with_min_inner_size([840.0, 560.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon.png")) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Browser Router",
        options,
        Box::new(move |cc| {
            let dark_mode = cc.egui_ctx.style().visuals.dark_mode;
            ThemeTokens::for_mode(dark_mode).apply(&cc.egui_ctx);
            Ok(Box::new(BrowserRouterApp::new(explicit_config, dark_mode)))
        }),
    )
}
