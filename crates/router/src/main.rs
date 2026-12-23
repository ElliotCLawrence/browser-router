#![cfg_attr(not(test), windows_subsystem = "windows")]

use browser_router_core::source::SourceContext;
use browser_router_core::{config, matcher, registry, source};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(windows)]
fn attach_parent_console() {
    use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_parent_console() {}

/// Formats the current UTC time as ISO-8601 (`YYYY-MM-DDTHH:MM:SSZ`) using
/// Howard Hinnant's civil-from-days algorithm (no external time crate needed).
fn utc_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let days = (secs / 86_400) as i64;
    let time_of_day = secs % 86_400;
    let hour = time_of_day / 3_600;
    let minute = (time_of_day % 3_600) / 60;
    let second = time_of_day % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn append_log(log_file: &str, config_path: &Path, message: &str) {
    let path = config::resolve_log_path_for_config(log_file, Some(config_path));
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "[{}] {}", utc_timestamp(), message);
    }
}

fn print_usage() {
    println!("browser-router {VERSION}");
    println!("Lightweight cross-platform browser router by source app and URL rules.");
    println!();
    println!("USAGE:");
    println!("  browser-router <url> [--config <path>]");
    println!("  browser-router --register [--open-settings]");
    println!("  browser-router --unregister");
    println!("  browser-router --init-config [path] [--force]");
    println!("  browser-router --show-context");
    println!("  browser-router --test-url <url> [--source <proc>] [--title <title>] [--modifier <mods>] [--config <path>]");
    println!("  browser-router --version");
    println!("  browser-router --help");
}

fn next_flag_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("Missing value for {flag}"))
}

fn is_interactive_invocation(args: &[String]) -> bool {
    if args.is_empty() {
        return true;
    }
    matches!(
        args[0].as_str(),
        "--register"
            | "--unregister"
            | "--init-config"
            | "--show-context"
            | "--test-url"
            | "--help"
            | "-h"
            | "--version"
    )
}

fn run_register(args: &[String]) -> Result<(), String> {
    let open_settings = args.iter().any(|a| a == "--open-settings");
    let exe_path = registry::register()?;

    #[cfg(windows)]
    {
        println!("Registered Browser Router in HKEY_CURRENT_USER:");
        println!("  Executable: {exe_path}");
        println!();
        println!("Next step:");
        println!("  Open Settings > Apps > Default apps > Browser Router");
        println!("  and set it as the default for HTTP and HTTPS.");
    }

    #[cfg(target_os = "macos")]
    {
        println!("Registered BrowserRouter.app with Launch Services:");
        println!("  Executable: {exe_path}");
        println!();
        println!("Next step:");
        println!("  Open System Settings > Desktop & Dock > Default web browser");
        println!("  and select Browser Router.");
    }

    #[cfg(target_os = "linux")]
    {
        println!("Registered browser-router.desktop in XDG applications:");
        println!("  Executable: {exe_path}");
        println!("  Default browser and http/https MIME handlers updated via xdg-settings/xdg-mime.");
    }

    if open_settings {
        let _ = registry::open_default_apps_settings();
    }
    Ok(())
}

fn run_unregister() -> Result<(), String> {
    registry::unregister()?;
    println!("Removed Browser Router registration.");
    Ok(())
}

fn run_init_config(args: &[String]) -> Result<(), String> {
    let mut target: Option<PathBuf> = None;
    let mut force = false;

    for arg in &args[1..] {
        if arg == "--force" {
            force = true;
        } else if arg.starts_with('-') {
            return Err(format!("Unknown flag for --init-config: {arg}"));
        } else if target.is_none() {
            target = Some(PathBuf::from(arg));
        } else {
            return Err(format!("Unexpected argument for --init-config: {arg}"));
        }
    }

    let path = match target {
        Some(p) => p,
        None => config::default_install_dir()
            .map(|d| d.join("rules.json"))
            .unwrap_or_else(|| config::exe_dir().unwrap_or_else(|_| PathBuf::from(".")).join("rules.json")),
    };

    if path.exists() && !force {
        return Err(format!(
            "Refusing to overwrite existing file '{}'. Re-run with --force to overwrite.",
            path.display()
        ));
    }

    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory '{}': {e}", parent.display()))?;
    }

    fs::write(&path, config::default_rules_json())
        .map_err(|e| format!("Failed to write '{}': {e}", path.display()))?;
    println!("Wrote starter rules.json to: {}", path.display());
    Ok(())
}

fn run_show_context() {
    let ctx = source::detect_source();
    println!(
        "Foreground process:      {}",
        ctx.foreground_process.as_deref().unwrap_or("<none>")
    );
    if let Some(ref bid) = ctx.bundle_id {
        println!("Bundle ID:               {bid}");
    }
    println!(
        "Foreground window title: {}",
        ctx.foreground_window_title.as_deref().unwrap_or("<none>")
    );
    println!(
        "Parent process:          {}",
        ctx.parent_process.as_deref().unwrap_or("<none>")
    );
    println!(
        "Modifiers:               {}",
        if ctx.modifiers.is_empty() {
            "<none>".to_string()
        } else {
            ctx.modifiers.join("+")
        }
    );
    println!(
        "Candidate processes:     {}",
        if ctx.candidate_processes().is_empty() {
            "<none>".to_string()
        } else {
            ctx.candidate_processes().join(", ")
        }
    );
    println!(
        "Ancestor chain:          {}",
        if ctx.ancestor_chain.is_empty() {
            "<none>".to_string()
        } else {
            ctx.ancestor_chain.join(" <- ")
        }
    );
}

fn run_test_url(args: &[String]) -> Result<(), String> {
    let mut url: Option<String> = None;
    let mut source_override: Option<String> = None;
    let mut title_override: Option<String> = None;
    let mut modifiers_override: Option<Vec<String>> = None;
    let mut config_override: Option<PathBuf> = None;

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--source" => source_override = Some(next_flag_value(args, &mut i, "--source")?),
            "--title" => title_override = Some(next_flag_value(args, &mut i, "--title")?),
            "--modifier" | "--modifiers" => {
                let raw = next_flag_value(args, &mut i, "--modifier")?;
                let parsed: Vec<String> = raw
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                modifiers_override
                    .get_or_insert_with(Vec::new)
                    .extend(parsed);
            }
            "--config" => {
                config_override = Some(PathBuf::from(next_flag_value(args, &mut i, "--config")?));
            }
            flag if flag.starts_with('-') => {
                return Err(format!("Unknown flag for --test-url: {flag}"));
            }
            value => {
                if url.is_none() {
                    url = Some(value.to_string());
                } else {
                    return Err(format!("Unexpected argument for --test-url: {value}"));
                }
            }
        }
        i += 1;
    }

    let url = url.ok_or_else(|| "Missing <url> for --test-url".to_string())?;
    let cfg_path = config::resolve_config_path(config_override.as_deref())?;
    let cfg = config::load_config(&cfg_path)?;

    let mut ctx = source::detect_source();
    if let Some(src) = source_override {
        ctx.foreground_process = Some(src);
        ctx.bundle_id = None;
    }
    if let Some(title) = title_override {
        ctx.foreground_window_title = Some(title);
    }
    if let Some(mods) = modifiers_override {
        ctx.modifiers = mods;
    }

    let resolved = matcher::route(&cfg, &url, &ctx)?;
    println!("Config:       {}", cfg_path.display());
    println!("URL:          {url}");
    println!(
        "Source:       fg={}, bundle={}, parent={}, mods={}, title={}",
        ctx.foreground_process.as_deref().unwrap_or("<none>"),
        ctx.bundle_id.as_deref().unwrap_or("<none>"),
        ctx.parent_process.as_deref().unwrap_or("<none>"),
        if ctx.modifiers.is_empty() {
            "<none>".to_string()
        } else {
            ctx.modifiers.join("+")
        },
        ctx.foreground_window_title.as_deref().unwrap_or("<none>"),
    );
    println!("Matched rule: {}", resolved.matched_rule);
    println!("Executable:   {}", resolved.executable);
    println!("Args:         {:?}", resolved.args);
    Ok(())
}

pub(crate) fn route_and_spawn(
    url: &str,
    config_override: Option<&Path>,
    ctx: &SourceContext,
) -> Result<(), String> {
    let cfg_path = config::resolve_config_path(config_override)?;
    let cfg = config::load_config(&cfg_path)?;
    let resolved = matcher::route(&cfg, url, ctx)?;

    if let Some(ref log_file) = cfg.log_file {
        append_log(
            log_file,
            &cfg_path,
            &format!(
                "rule=\"{}\" fg=\"{}\" parent=\"{}\" mods=\"{}\" title=\"{}\" url=\"{}\" exec=\"{}\" args={:?}",
                resolved.matched_rule,
                ctx.foreground_process
                    .as_deref()
                    .or(ctx.bundle_id.as_deref())
                    .unwrap_or(""),
                ctx.parent_process.as_deref().unwrap_or(""),
                ctx.modifiers.join("+"),
                ctx.foreground_window_title.as_deref().unwrap_or(""),
                url,
                resolved.executable,
                resolved.args
            ),
        );
    }

    Command::new(&resolved.executable)
        .args(&resolved.args)
        .spawn()
        .map_err(|e| {
            let msg = format!(
                "Failed to launch '{}' for '{}': {e}",
                resolved.executable, url
            );
            if let Some(ref log_file) = cfg.log_file {
                append_log(log_file, &cfg_path, &format!("ERROR {msg}"));
            }
            msg
        })?;

    Ok(())
}

fn run_route_url(args: &[String]) -> Result<(), String> {
    // Detect source app FIRST before parsing config or touching disk so the
    // foreground window cannot change between click and inspection.
    let ctx = source::detect_source();

    let mut url: Option<String> = None;
    let mut config_override: Option<PathBuf> = None;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--config" => {
                config_override = Some(PathBuf::from(next_flag_value(args, &mut i, "--config")?));
            }
            value if url.is_none() => {
                url = Some(value.to_string());
            }
            other => {
                return Err(format!("Unexpected argument: {other}"));
            }
        }
        i += 1;
    }

    let url = url.ok_or_else(|| "Missing URL argument".to_string())?;
    route_and_spawn(&url, config_override.as_deref(), &ctx)
}

fn try_log_error(err: &str) {
    let fallback_log = Path::new("browser-router.log");
    let path = config::default_install_dir()
        .or_else(|| config::exe_dir().ok())
        .map(|d| d.join(fallback_log))
        .unwrap_or_else(|| fallback_log.to_path_buf());
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "[{}] ERROR {err}", utc_timestamp());
    }
}

#[cfg(target_os = "macos")]
mod macos_url_handler {
    use crate::{route_and_spawn, try_log_error};
    use browser_router_core::source::SourceContext;
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2::{define_class, DefinedClass, MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{NSApplication, NSApplicationDelegate};
    use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSURL};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    pub struct HandlerIvars {
        ctx: SourceContext,
        handled: Arc<AtomicBool>,
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "BrowserRouterAppDelegate"]
        #[ivars = HandlerIvars]
        struct RouterAppDelegate;

        unsafe impl NSObjectProtocol for RouterAppDelegate {}

        unsafe impl NSApplicationDelegate for RouterAppDelegate {
            #[unsafe(method(application:openURLs:))]
            fn application_open_urls(
                &self,
                application: &NSApplication,
                urls: &NSArray<NSURL>,
            ) {
                let ivars = self.ivars();
                for url in urls.iter() {
                    if let Some(abs) = url.absoluteString() {
                        let url_str = abs.to_string();
                        if let Err(err) = route_and_spawn(&url_str, None, &ivars.ctx) {
                            try_log_error(&err);
                        }
                    }
                }
                ivars.handled.store(true, Ordering::SeqCst);
                application.terminate(None);
            }
        }
    );

    impl RouterAppDelegate {
        fn new(
            mtm: MainThreadMarker,
            ctx: SourceContext,
            handled: Arc<AtomicBool>,
        ) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(HandlerIvars { ctx, handled });
            unsafe { objc2::msg_send![super(this), init] }
        }
    }

    pub fn is_inside_app_bundle() -> bool {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.to_str().map(|s| s.contains(".app/Contents/MacOS/")))
            .unwrap_or(false)
    }

    pub fn run_event_loop(ctx: SourceContext) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let handled = Arc::new(AtomicBool::new(false));
        let watchdog_handled = Arc::clone(&handled);

        // Exit cleanly if launched directly with no URL event (e.g. accidental double-click).
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            if !watchdog_handled.load(Ordering::SeqCst) {
                std::process::exit(0);
            }
        });

        let app = NSApplication::sharedApplication(mtm);
        let delegate = RouterAppDelegate::new(mtm, ctx, handled);
        let proto = ProtocolObject::from_ref(&*delegate);
        app.setDelegate(Some(proto));
        app.run();
    }
}

fn main() {
    // Capture source app immediately before reading args/files on macOS bundle launch.
    #[cfg(target_os = "macos")]
    let args: Vec<String> = std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with("-psn_"))
        .collect();

    #[cfg(not(target_os = "macos"))]
    let args: Vec<String> = std::env::args().skip(1).collect();

    #[cfg(target_os = "macos")]
    if args.is_empty() && macos_url_handler::is_inside_app_bundle() {
        let ctx = source::detect_source();
        macos_url_handler::run_event_loop(ctx);
        return;
    }

    let interactive = is_interactive_invocation(&args);

    if interactive {
        attach_parent_console();
    }

    let result = match args.first().map(String::as_str) {
        None | Some("--help") | Some("-h") => {
            print_usage();
            Ok(())
        }
        Some("--version") => {
            println!("browser-router {VERSION}");
            Ok(())
        }
        Some("--register") => run_register(&args),
        Some("--unregister") => run_unregister(),
        Some("--init-config") => run_init_config(&args),
        Some("--show-context") => {
            run_show_context();
            Ok(())
        }
        Some("--test-url") => run_test_url(&args),
        Some(_) => run_route_url(&args),
    };

    if let Err(err) = result {
        if interactive {
            eprintln!("Error: {err}");
        } else {
            try_log_error(&err);
        }
        std::process::exit(1);
    }
}
