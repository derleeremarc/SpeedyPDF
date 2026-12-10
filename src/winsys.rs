//! Windows- und Linux-Integration: Standardprogramm, Shell (auf macOS leere Platzhalter).

pub const PROG_ID: &str = "SpeedyPDF.Document";
pub const APP_REG_NAME: &str = "SpeedyPDF";

#[cfg(windows)]
mod imp {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::*;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn reg_string(root: HKEY, key: &str, value: &str) -> Option<String> {
        let (k, v) = (HSTRING::from(key), HSTRING::from(value));
        let mut buf = vec![0u16; 512];
        let mut len = (buf.len() * 2) as u32;
        let r = unsafe {
            RegGetValueW(
                root,
                &k,
                &v,
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr() as *mut _),
                Some(&mut len),
            )
        };
        if r != ERROR_SUCCESS {
            return None;
        }
        let n = (len as usize / 2).saturating_sub(1);
        Some(String::from_utf16_lossy(&buf[..n]))
    }

    pub fn shell_open(target: &str) {
        let t = HSTRING::from(target);
        unsafe {
            ShellExecuteW(None, &HSTRING::from("open"), &t, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
        }
    }

    pub fn open_default_settings() {
        let name = super::APP_REG_NAME;
        let uri = if reg_string(HKEY_LOCAL_MACHINE, "Software\\RegisteredApplications", name).is_some() {
            format!("ms-settings:defaultapps?registeredAppMachine={name}")
        } else if reg_string(HKEY_CURRENT_USER, "Software\\RegisteredApplications", name).is_some() {
            format!("ms-settings:defaultapps?registeredAppUser={name}")
        } else {
            "ms-settings:defaultapps".to_string()
        };
        shell_open(&uri);
    }

    pub fn is_default() -> bool {
        // Windows 11 speichert die Wahl neu unter "UserChoiceLatest" (ältere Builds: "UserChoice").
        const BASE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.pdf\\";
        let prog = reg_string(HKEY_CURRENT_USER, &format!("{BASE}UserChoiceLatest\\ProgId"), "ProgId")
            .or_else(|| reg_string(HKEY_CURRENT_USER, &format!("{BASE}UserChoice"), "ProgId"));
        prog.map(|p| p.eq_ignore_ascii_case(super::PROG_ID)).unwrap_or(false)
    }

    /// Hauptfenster dieses Prozesses nach vorne holen. Ein minimiertes Fenster wird
    /// wiederhergestellt – war es vorher maximiert, kommt es maximiert zurück.
    /// Direkt über Win32, weil ein minimiertes egui-Fenster keine Bilder zeichnet und
    /// eigene Befehle daher erst nach dem Wiederherstellen ausführen würde.
    pub fn bring_to_front() {
        use windows::core::BOOL;
        use windows::Win32::Foundation::{HWND, LPARAM};
        use windows::Win32::UI::WindowsAndMessaging::*;

        unsafe extern "system" fn find(hwnd: HWND, lp: LPARAM) -> BOOL {
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
            let visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
            let owner = unsafe { GetWindow(hwnd, GW_OWNER) }.unwrap_or_default();
            if pid == std::process::id() && visible && owner.is_invalid() {
                unsafe { *(lp.0 as *mut HWND) = hwnd };
                return BOOL(0); // gefunden – Suche beenden
            }
            BOOL(1)
        }

        let mut found = HWND::default();
        unsafe {
            let _ = EnumWindows(Some(find), LPARAM(&mut found as *mut HWND as isize));
            if found.is_invalid() {
                return;
            }
            if IsIconic(found).as_bool() {
                let _ = ShowWindow(found, SW_RESTORE);
            }
            let _ = SetForegroundWindow(found);
        }
    }
}

#[cfg(windows)]
pub use imp::{bring_to_front, is_default, open_default_settings};

/// macOS: kein Hinweis „Als Standard festlegen“ (im Finder unter „Informationen“ → „Öffnen mit“).
#[cfg(not(any(windows, target_os = "linux")))]
pub fn open_default_settings() {}
#[cfg(not(any(windows, target_os = "linux")))]
pub fn is_default() -> bool {
    true
}

/// Linux: Name der .desktop-Datei (muss zur App-ID des Fensters passen).
#[cfg(target_os = "linux")]
pub const DESKTOP_ID: &str = "ch.sabineundmarc.speedypdf.desktop";

/// Linux: Ist SpeedyPDF Standardprogramm für PDFs (`xdg-mime`)?
#[cfg(target_os = "linux")]
pub fn is_default() -> bool {
    std::process::Command::new("xdg-mime")
        .args(["query", "default", "application/pdf"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == DESKTOP_ID)
        .unwrap_or(false)
}

/// Linux: SpeedyPDF als Standard für PDFs eintragen. Läuft es als AppImage, wird zuerst ein
/// Menüeintrag (.desktop-Datei und Symbol) im Benutzerprofil angelegt, der auf das AppImage zeigt.
#[cfg(target_os = "linux")]
pub fn open_default_settings() {
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        if let Err(e) = install_appimage_entry(std::path::Path::new(&appimage)) {
            log::warn!("Menüeintrag: {e}");
        }
    }
    let _ = std::process::Command::new("xdg-mime").args(["default", DESKTOP_ID, "application/pdf"]).status();
}

#[cfg(target_os = "linux")]
fn install_appimage_entry(appimage: &std::path::Path) -> std::io::Result<()> {
    use std::path::PathBuf;
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .ok_or_else(|| std::io::Error::other("HOME fehlt"))?;
    let apps = data.join("applications");
    let icons = data.join("icons/hicolor/256x256/apps");
    std::fs::create_dir_all(&apps)?;
    std::fs::create_dir_all(&icons)?;
    std::fs::write(icons.join("ch.sabineundmarc.speedypdf.png"), include_bytes!("../assets/speedypdf-256.png"))?;
    let exec = appimage.display().to_string().replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%");
    let entry = include_str!("../linux/ch.sabineundmarc.speedypdf.desktop").replace("Exec=speedypdf %F", &format!("Exec=\"{exec}\" %F"));
    std::fs::write(apps.join(DESKTOP_ID), entry)?;
    let _ = std::process::Command::new("update-desktop-database").arg(&apps).status();
    Ok(())
}

#[cfg(not(windows))]
pub fn shell_open(_: &str) {}
#[cfg(not(windows))]
pub fn bring_to_front() {}
