use std::path::Path;

const APP_NAME: &str = "BrowserRouter";
const DISPLAY_NAME: &str = "Browser Router";
const APP_DESCRIPTION: &str = "Routes HTTP/HTTPS links by source application and URL rules.";
const PROG_ID: &str = "BrowserRouterURL";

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

#[cfg(not(windows))]
pub fn register_exe(exe: &Path) -> Result<String, String> {
    let _ = clean_path(exe);
    Err("Windows-only operation".to_string())
}

#[cfg(not(windows))]
pub fn register() -> Result<String, String> {
    Err("Windows-only operation".to_string())
}

#[cfg(not(windows))]
pub fn registered_command() -> Option<String> {
    None
}

#[cfg(not(windows))]
pub fn open_default_apps_settings() -> Result<(), String> {
    Err("Windows-only operation".to_string())
}

#[cfg(not(windows))]
pub fn unregister() -> Result<(), String> {
    Err("Windows-only operation".to_string())
}
