//! Fire Rate Fix writes to the same time in the gun's timer: whether it does in this game.
//! And so did a test build of this mod under its old name. SELECTOR (fire modes) is another matter: the two
//! get along, but this mod has to know that it is there.

use std::io::ErrorKind;

use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::core::w;

use crate::{start, vh};

/// `Enabled` in its ini, read as it reads it: on, unless it says off.
fn enabled(ini: &str) -> bool {
    let of = |line: &str| {
        let (key, value) = line.split(';').next()?.split_once('=')?;
        (key.trim().to_lowercase() == "enabled").then(|| !["0", "false", "off", "no"].contains(&value.trim().to_lowercase().as_str()))
    };
    ini.trim_start_matches('\u{FEFF}').lines().filter_map(of).next_back().unwrap_or(true)
}

/// Notepad may have saved it as UTF-16.
fn text(bytes: &[u8]) -> String {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => String::from_utf16_lossy(&rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// How many shots one of SELECTOR's bursts has, by its ini; None: it is not there.
pub fn bursts(api: &vh::Api) -> Option<u32> {
    // SAFETY: a plain lookup of a loaded module.
    let there = unsafe { GetModuleHandleW(w!("Selector.asi")) };
    if there.is_null() {
        return None;
    }
    let ini = start::home(api, there).and_then(|d| std::fs::read(d.join("Selector").join("selector.ini")).ok());
    Some(burst(&ini.map_or_else(String::new, |ini| text(&ini))))
}
fn burst(ini: &str) -> u32 {
    let of = |line: &str| {
        let (key, value) = line.split(';').next()?.split_once('=')?;
        (key.trim().eq_ignore_ascii_case("burst")).then(|| value.trim().parse().ok().filter(|n| (2..=5).contains(n)))?
    };
    ini.lines().filter_map(of).next_back().unwrap_or(3)
}

/// The action required for this mod to work, if any.
pub type Asks = Option<&'static str>;

/// Looks again, as it may be switched off while the game runs. `was`: what it was the last time.
pub fn look(api: &vh::Api, was: Asks) -> Asks {
    const FIX: Asks = Some("Berserk waits: set Enabled = 0 in FireRateFix.ini");
    // SAFETY: plain lookups of loaded modules.
    let (mod_, old) = unsafe { (GetModuleHandleW(w!("FireRateFix.asi")), GetModuleHandleW(w!("FireModeTest.asi"))) };
    if cfg!(feature = "frames") && !old.is_null() {
        return Some("Berserk waits: delete FireModeTest.asi");
    }
    if mod_.is_null() {
        return None;
    }
    let on = match start::home(api, mod_).map(|d| std::fs::read(d.join("FireRateFix.ini"))) {
        Some(Ok(ini)) => enabled(&text(&ini)),
        // An editor has it at this moment.
        Some(Err(e)) if e.kind() != ErrorKind::NotFound => was.is_some(),
        _ => true,
    };
    if on { FIX } else { None }
}
