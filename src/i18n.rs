//! Zweisprachigkeit (Deutsch / Englisch).
//! Texte stehen direkt im Code: `t("Öffnen", "Open")`.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Lang {
    De,
    En,
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set(lang: Lang) {
    LANG.store(if lang == Lang::En { 1 } else { 0 }, Ordering::Relaxed);
}

pub fn get() -> Lang {
    if LANG.load(Ordering::Relaxed) == 1 {
        Lang::En
    } else {
        Lang::De
    }
}

/// Wählt den Text in der aktuellen Sprache.
/// Auf dem Mac werden Tastenkürzel umgeschrieben („Strg+S“ → „⌘S“).
pub fn t(de: &'static str, en: &'static str) -> &'static str {
    let s = if get() == Lang::En { en } else { de };
    #[cfg(target_os = "macos")]
    if s.contains("Strg") || s.contains("Ctrl") || s.contains("Umschalt+") || s.contains("Shift+") {
        return mac_cached(s);
    }
    s
}

/// Umgeschriebene Texte werden einmal erzeugt und behalten (begrenzte Zahl fester Texte).
#[cfg(target_os = "macos")]
fn mac_cached(s: &'static str) -> &'static str {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static CACHE: Mutex<Option<HashMap<(usize, usize), &'static str>>> = Mutex::new(None);
    let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let map = g.get_or_insert_with(HashMap::new);
    map.entry((s.as_ptr() as usize, s.len())).or_insert_with(|| Box::leak(keys(s).into_boxed_str()))
}

/// Tastenkürzel für die Anzeige. Mac: ⌘ ⇧ ⌫; Windows auf Englisch: „Strg“ → „Ctrl“, „Entf“ → „Del“.
pub fn keys(s: &str) -> String {
    #[cfg(target_os = "macos")]
    {
        let mut s = s.to_string();
        for (from, to) in [
            ("Strg+Z / Y", "⌘Z / ⇧⌘Z"),
            ("Strg+Umschalt+", "⇧⌘"),
            ("Ctrl+Shift+", "⇧⌘"),
            ("Strg+Y", "⇧⌘Z"),
            ("Ctrl+Y", "⇧⌘Z"),
            ("Strg/Umschalt+", "⌘/⇧+"),
            ("Ctrl/Shift+", "⌘/⇧+"),
            ("Umschalt+", "⇧"),
            ("Shift+", "⇧"),
            ("Strg+Mausrad", "⌘+Scrollen, Zwei Finger spreizen"),
            ("Strg+", "⌘"),
            ("Ctrl+", "⌘"),
            ("Entf", "⌫"),
        ] {
            s = s.replace(from, to);
        }
        if get() == Lang::En {
            s = s.replace("Scrollen, Zwei Finger spreizen", "scroll, pinch");
        }
        s
    }
    #[cfg(not(target_os = "macos"))]
    {
        if get() == Lang::En {
            s.replace("Strg", "Ctrl").replace("Entf", "Del").replace("Mausrad", "wheel")
        } else {
            s.to_string()
        }
    }
}

/// Sprache des Systems: Deutsch, falls die Oberfläche deutsch ist, sonst Englisch.
pub fn system() -> Lang {
    #[cfg(target_os = "macos")]
    {
        return if crate::macos::prefers_german() { Lang::De } else { Lang::En };
    }
    #[cfg(target_os = "ios")]
    {
        return if crate::platform::ios::prefers_german() { Lang::De } else { Lang::En };
    }
    #[cfg(windows)]
    {
        let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
        if id & 0x3ff == 0x07 {
            return Lang::De;
        }
        Lang::En
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "ios")))]
    {
        // Linux: LANGUAGE (Liste, bevorzugt) vor LC_ALL, LC_MESSAGES, LANG
        let lang = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty() && s != "C" && s != "POSIX"));
        match lang {
            Some(l) if l.starts_with("de") => Lang::De,
            _ => Lang::En,
        }
    }
}
