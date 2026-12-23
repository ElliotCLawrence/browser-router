use std::path::Path;

#[cfg(windows)]
const APP_NAME: &str = "BrowserRouter";
#[cfg(windows)]
const DISPLAY_NAME: &str = "Browser Router";
#[cfg(windows)]
const APP_DESCRIPTION: &str = "Routes HTTP/HTTPS links by source application and URL rules.";
#[cfg(windows)]
const PROG_ID: &str = "BrowserRouterURL";

pub fn render_linux_desktop_entry(exe_path: &str) -> String {
    let escaped = exe_path.replace('"', "\\\"");
    format!(
        "[Desktop Entry]\n\
         Version=1.0\n\
         Type=Application\n\
         Name=Browser Router\n\
         Comment=Routes HTTP/HTTPS links by source application and URL rules.\n\
         Exec=\"{escaped}\" %u\n\
         Icon=browser-router\n\
         Terminal=false\n\
         NoDisplay=true\n\
         Categories=Network;WebBrowser;\n\
         MimeType=x-scheme-handler/http;x-scheme-handler/https;\n"
    )
}

pub fn render_macos_info_plist(version: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>Browser Router</string>
  <key>CFBundleDisplayName</key>
  <string>Browser Router</string>
  <key>CFBundleIdentifier</key>
  <string>com.elliotclawrence.browser-router</string>
  <key>CFBundleExecutable</key>
  <string>browser-router</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>{version}</string>
  <key>CFBundleVersion</key>
  <string>{version}</string>
  <key>LSUIElement</key>
  <true/>
  <key>CFBundleURLTypes</key>
  <array>
    <dict>
      <key>CFBundleURLName</key>
      <string>HTTP URL</string>
      <key>CFBundleURLSchemes</key>
      <array>
        <string>http</string>
        <string>https</string>
      </array>
    </dict>
  </array>
</dict>
</plist>
"#
    )
}

fn clean_path(path: &Path) -> Result<String, String> {
    let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let s = resolved
        .to_str()
        .ok_or_else(|| "Executable path contains non-UTF-8 characters".to_string())?;
    Ok(s.strip_prefix(r"\\?\").unwrap_or(s).to_string())
}

#[cfg(windows)]
pub fn register_exe(exe: &Path) -> Result<String, String> {
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    if !exe.exists() {
        return Err(format!("Executable not found: {}", exe.display()));
    }

    let exe_path = clean_path(exe)?;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let icon_value = format!("\"{exe_path}\",0");
    let open_command = format!("\"{exe_path}\" \"%1\"");
    let app_command = format!("\"{exe_path}\"");

    // 1. Register ProgID under HKCU\Software\Classes\BrowserRouterURL
    let prog_id_path = format!(r"Software\Classes\{PROG_ID}");
    let (prog_key, _) = hkcu
        .create_subkey(&prog_id_path)
        .map_err(|e| format!("Failed to create '{prog_id_path}': {e}"))?;
    prog_key
        .set_value("", &format!("{DISPLAY_NAME} URL"))
        .map_err(|e| format!("Failed to set ProgID default value: {e}"))?;
    prog_key
        .set_value("URL Protocol", &"")
        .map_err(|e| format!("Failed to set URL Protocol value: {e}"))?;

    let (prog_icon_key, _) = hkcu
        .create_subkey(format!(r"{prog_id_path}\DefaultIcon"))
        .map_err(|e| format!("Failed to create ProgID DefaultIcon key: {e}"))?;
    prog_icon_key
        .set_value("", &icon_value)
        .map_err(|e| format!("Failed to set ProgID DefaultIcon value: {e}"))?;

    let (prog_cmd_key, _) = hkcu
        .create_subkey(format!(r"{prog_id_path}\shell\open\command"))
        .map_err(|e| format!("Failed to create ProgID open command key: {e}"))?;
    prog_cmd_key
        .set_value("", &open_command)
        .map_err(|e| format!("Failed to set ProgID open command value: {e}"))?;

    // 2. Register browser capabilities under HKCU\Software\Clients\StartMenuInternet\BrowserRouter
    let client_path = format!(r"Software\Clients\StartMenuInternet\{APP_NAME}");
    let (client_key, _) = hkcu
        .create_subkey(&client_path)
        .map_err(|e| format!("Failed to create '{client_path}': {e}"))?;
    client_key
        .set_value("", &DISPLAY_NAME)
        .map_err(|e| format!("Failed to set client display name: {e}"))?;

    let (client_icon_key, _) = hkcu
        .create_subkey(format!(r"{client_path}\DefaultIcon"))
        .map_err(|e| format!("Failed to create client DefaultIcon key: {e}"))?;
    client_icon_key
        .set_value("", &icon_value)
        .map_err(|e| format!("Failed to set client DefaultIcon value: {e}"))?;

    let (client_cmd_key, _) = hkcu
        .create_subkey(format!(r"{client_path}\shell\open\command"))
        .map_err(|e| format!("Failed to create client open command key: {e}"))?;
    client_cmd_key
        .set_value("", &app_command)
        .map_err(|e| format!("Failed to set client open command value: {e}"))?;

    let capabilities_path = format!(r"{client_path}\Capabilities");
    let (cap_key, _) = hkcu
        .create_subkey(&capabilities_path)
        .map_err(|e| format!("Failed to create Capabilities key: {e}"))?;
    cap_key
        .set_value("ApplicationName", &DISPLAY_NAME)
        .map_err(|e| format!("Failed to set ApplicationName: {e}"))?;
    cap_key
        .set_value("ApplicationDescription", &APP_DESCRIPTION)
        .map_err(|e| format!("Failed to set ApplicationDescription: {e}"))?;

    let (url_assoc_key, _) = hkcu
        .create_subkey(format!(r"{capabilities_path}\URLAssociations"))
        .map_err(|e| format!("Failed to create URLAssociations key: {e}"))?;
    url_assoc_key
        .set_value("http", &PROG_ID)
        .map_err(|e| format!("Failed to set http association: {e}"))?;
    url_assoc_key
        .set_value("https", &PROG_ID)
        .map_err(|e| format!("Failed to set https association: {e}"))?;

    // 3. Register under HKCU\Software\RegisteredApplications
    let (reg_apps_key, _) = hkcu
        .create_subkey(r"Software\RegisteredApplications")
        .map_err(|e| format!("Failed to open RegisteredApplications: {e}"))?;
    reg_apps_key
        .set_value(APP_NAME, &capabilities_path)
        .map_err(|e| format!("Failed to register application capabilities: {e}"))?;

    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED as _,
            SHCNF_IDLIST as _,
            std::ptr::null(),
            std::ptr::null(),
        );
    }

    Ok(exe_path)
}

#[cfg(windows)]
pub fn register() -> Result<String, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Failed to determine current executable path: {e}"))?;
    register_exe(&exe)
}

#[cfg(windows)]
pub fn registered_command() -> Option<String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu
        .open_subkey(format!(r"Software\Classes\{PROG_ID}\shell\open\command"))
        .ok()?;
    key.get_value::<String, _>("").ok()
}

#[cfg(windows)]
pub fn open_default_apps_settings() -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg("ms-settings:defaultapps")
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to open Windows Default Apps settings: {e}"))
}

#[cfg(windows)]
pub fn unregister() -> Result<(), String> {
    use std::io::ErrorKind;
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    match hkcu.open_subkey_with_flags(r"Software\RegisteredApplications", KEY_SET_VALUE) {
        Ok(reg_apps_key) => {
            if let Err(e) = reg_apps_key.delete_value(APP_NAME) {
                if e.kind() != ErrorKind::NotFound {
                    return Err(format!("Failed to remove RegisteredApplications entry: {e}"));
                }
            }
        }
        Err(e) if e.kind() != ErrorKind::NotFound => {
            return Err(format!("Failed to open RegisteredApplications: {e}"));
        }
        Err(_) => {}
    }

    for subkey in [
        format!(r"Software\Clients\StartMenuInternet\{APP_NAME}"),
        format!(r"Software\Classes\{PROG_ID}"),
    ] {
        if let Err(e) = hkcu.delete_subkey_all(&subkey) {
            if e.kind() != ErrorKind::NotFound {
                return Err(format!("Failed to delete '{subkey}': {e}"));
            }
        }
    }

    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED as _,
            SHCNF_IDLIST as _,
            std::ptr::null(),
            std::ptr::null(),
        );
    }

    Ok(())
}

#[cfg(target_os = "linux")]
fn linux_data_home() -> Result<std::path::PathBuf, String> {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return Ok(std::path::PathBuf::from(xdg));
        }
    }
    std::env::var_os("HOME")
        .map(|h| std::path::PathBuf::from(h).join(".local").join("share"))
        .ok_or_else(|| "Could not determine HOME directory".to_string())
}

#[cfg(target_os = "linux")]
fn linux_apps_dir() -> Result<std::path::PathBuf, String> {
    Ok(linux_data_home()?.join("applications"))
}

#[cfg(target_os = "linux")]
fn linux_icon_path() -> Result<std::path::PathBuf, String> {
    Ok(linux_data_home()?
        .join("icons")
        .join("hicolor")
        .join("256x256")
        .join("apps")
        .join("browser-router.png"))
}

#[cfg(target_os = "linux")]
pub fn register_exe(exe: &Path) -> Result<String, String> {
    use std::fs;
    use std::process::Command;

    if !exe.exists() {
        return Err(format!("Executable not found: {}", exe.display()));
    }

    let exe_path = clean_path(exe)?;
    let apps_dir = linux_apps_dir()?;
    fs::create_dir_all(&apps_dir)
        .map_err(|e| format!("Failed to create '{}': {e}", apps_dir.display()))?;

    let icon_path = linux_icon_path()?;
    if let Some(icon_dir) = icon_path.parent() {
        let _ = fs::create_dir_all(icon_dir);
    }
    let _ = fs::write(&icon_path, include_bytes!("../../../assets/icon.png"));

    let desktop_file = apps_dir.join("browser-router.desktop");
    fs::write(&desktop_file, render_linux_desktop_entry(&exe_path))
        .map_err(|e| format!("Failed to write '{}': {e}", desktop_file.display()))?;

    let _ = Command::new("update-desktop-database").arg(&apps_dir).status();
    let _ = Command::new("xdg-settings")
        .args(["set", "default-web-browser", "browser-router.desktop"])
        .status();
    let _ = Command::new("xdg-mime")
        .args([
            "default",
            "browser-router.desktop",
            "x-scheme-handler/http",
            "x-scheme-handler/https",
        ])
        .status();

    Ok(exe_path)
}

#[cfg(target_os = "linux")]
pub fn register() -> Result<String, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Failed to determine current executable path: {e}"))?;
    register_exe(&exe)
}

#[cfg(target_os = "linux")]
pub fn registered_command() -> Option<String> {
    use std::fs;
    use std::process::Command;

    let desktop_file = linux_apps_dir().ok()?.join("browser-router.desktop");
    let contents = fs::read_to_string(&desktop_file).ok()?;
    let exec_line = contents
        .lines()
        .find_map(|l| l.strip_prefix("Exec="))?
        .to_string();

    let active = Command::new("xdg-settings")
        .args(["get", "default-web-browser"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string());

    if let Some(current) = active {
        if current == "browser-router.desktop" {
            Some(format!("{exec_line} (active default)"))
        } else {
            Some(format!("{exec_line} (current system default: {current})"))
        }
    } else {
        Some(exec_line)
    }
}

#[cfg(target_os = "linux")]
pub fn open_default_apps_settings() -> Result<(), String> {
    use std::process::Command;

    for (cmd, args) in [
        ("gnome-control-center", &["default-apps"][..]),
        ("systemsettings", &["kcm_componentchooser"][..]),
    ] {
        if Command::new(cmd).args(args).spawn().is_ok() {
            return Ok(());
        }
    }
    Err("Could not launch desktop settings automatically. Run: xdg-settings set default-web-browser browser-router.desktop".to_string())
}

#[cfg(target_os = "linux")]
pub fn unregister() -> Result<(), String> {
    use std::fs;
    use std::io::ErrorKind;
    use std::process::Command;

    let apps_dir = linux_apps_dir()?;
    let desktop_file = apps_dir.join("browser-router.desktop");
    if let Err(e) = fs::remove_file(&desktop_file) {
        if e.kind() != ErrorKind::NotFound {
            return Err(format!("Failed to remove '{}': {e}", desktop_file.display()));
        }
    }
    if let Ok(icon_path) = linux_icon_path() {
        let _ = fs::remove_file(icon_path);
    }
    let _ = Command::new("update-desktop-database").arg(&apps_dir).status();
    Ok(())
}

#[cfg(target_os = "macos")]
const LSREGISTER: &str =
    "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";

#[cfg(target_os = "macos")]
fn macos_app_bundle() -> Result<std::path::PathBuf, String> {
    std::env::var_os("HOME")
        .map(|h| {
            std::path::PathBuf::from(h)
                .join("Applications")
                .join("BrowserRouter.app")
        })
        .ok_or_else(|| "Could not determine HOME directory".to_string())
}

#[cfg(target_os = "macos")]
pub fn register_exe(exe: &Path) -> Result<String, String> {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    if !exe.exists() {
        return Err(format!("Executable not found: {}", exe.display()));
    }

    let bundle = macos_app_bundle()?;
    let contents_dir = bundle.join("Contents");
    let macos_dir = contents_dir.join("MacOS");
    fs::create_dir_all(&macos_dir)
        .map_err(|e| format!("Failed to create '{}': {e}", macos_dir.display()))?;

    let plist_path = contents_dir.join("Info.plist");
    fs::write(&plist_path, render_macos_info_plist(env!("CARGO_PKG_VERSION")))
        .map_err(|e| format!("Failed to write '{}': {e}", plist_path.display()))?;

    let resources_dir = contents_dir.join("Resources");
    fs::create_dir_all(&resources_dir)
        .map_err(|e| format!("Failed to create '{}': {e}", resources_dir.display()))?;
    fs::write(
        resources_dir.join("AppIcon.icns"),
        include_bytes!("../../../assets/icon.icns"),
    )
    .map_err(|e| format!("Failed to write AppIcon.icns: {e}"))?;

    let dest_exe = macos_dir.join("browser-router");
    let src_canon = exe.canonicalize().unwrap_or_else(|_| exe.to_path_buf());
    let dest_canon = dest_exe.canonicalize().ok();
    if dest_canon.as_ref() != Some(&src_canon) {
        fs::copy(exe, &dest_exe)
            .map_err(|e| format!("Failed to copy binary to '{}': {e}", dest_exe.display()))?;
    }

    let mut perms = fs::metadata(&dest_exe)
        .map_err(|e| format!("Failed to stat '{}': {e}", dest_exe.display()))?
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&dest_exe, perms)
        .map_err(|e| format!("Failed to chmod '{}': {e}", dest_exe.display()))?;

    let _ = Command::new(LSREGISTER).args(["-f"]).arg(&bundle).status();

    Ok(clean_path(&dest_exe)?)
}

#[cfg(target_os = "macos")]
pub fn register() -> Result<String, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Failed to determine current executable path: {e}"))?;
    register_exe(&exe)
}

#[cfg(target_os = "macos")]
pub fn registered_command() -> Option<String> {
    let bundle_exe = macos_app_bundle().ok()?.join("Contents/MacOS/browser-router");
    if bundle_exe.exists() {
        Some(bundle_exe.to_string_lossy().to_string())
    } else {
        None
    }
}

#[cfg(target_os = "macos")]
pub fn open_default_apps_settings() -> Result<(), String> {
    std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.Desktop-Settings.extension")
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to open macOS System Settings: {e}"))
}

#[cfg(target_os = "macos")]
pub fn unregister() -> Result<(), String> {
    use std::fs;
    use std::io::ErrorKind;
    use std::process::Command;

    let bundle = macos_app_bundle()?;
    let _ = Command::new(LSREGISTER).args(["-u"]).arg(&bundle).status();
    if let Err(e) = fs::remove_dir_all(&bundle) {
        if e.kind() != ErrorKind::NotFound {
            return Err(format!("Failed to remove '{}': {e}", bundle.display()));
        }
    }
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn register_exe(exe: &Path) -> Result<String, String> {
    let _ = clean_path(exe);
    Err("Unsupported operating system".to_string())
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn register() -> Result<String, String> {
    Err("Unsupported operating system".to_string())
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn registered_command() -> Option<String> {
    None
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn open_default_apps_settings() -> Result<(), String> {
    Err("Unsupported operating system".to_string())
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn unregister() -> Result<(), String> {
    Err("Unsupported operating system".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_valid_linux_desktop_entry() {
        let entry = render_linux_desktop_entry("/home/alex/.local/bin/browser-router");
        assert!(entry.contains("[Desktop Entry]"));
        assert!(entry.contains("Exec=\"/home/alex/.local/bin/browser-router\" %u"));
        assert!(entry.contains("Icon=browser-router"));
        assert!(entry.contains("MimeType=x-scheme-handler/http;x-scheme-handler/https;"));
        assert!(entry.contains("NoDisplay=true"));
    }

    #[test]
    fn renders_valid_macos_info_plist() {
        let plist = render_macos_info_plist("0.2.0");
        assert!(plist.contains("<string>com.elliotclawrence.browser-router</string>"));
        assert!(plist.contains("<string>browser-router</string>"));
        assert!(plist.contains("<key>CFBundleIconFile</key>"));
        assert!(plist.contains("<string>AppIcon</string>"));
        assert!(plist.contains("<key>LSUIElement</key>"));
        assert!(plist.contains("<string>http</string>"));
        assert!(plist.contains("<string>https</string>"));
        assert!(plist.contains("<string>0.2.0</string>"));
    }
}
