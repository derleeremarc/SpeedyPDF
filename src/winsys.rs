//! Windows-Integration: Standardprogramm, Shell.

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
}

#[cfg(windows)]
pub use imp::{is_default, open_default_settings};

#[cfg(not(windows))]
pub fn open_default_settings() {}
#[cfg(not(windows))]
pub fn is_default() -> bool {
    false
}
#[cfg(not(windows))]
pub fn shell_open(_: &str) {}
