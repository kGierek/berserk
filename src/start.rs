//! How the plugin comes into the game and leaves it, as Fire Rate Fix does (GPL-3.0), and
//! with a key.

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::*};

use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN, GetModuleFileNameW, GetModuleHandleExW, GetModuleHandleW,
};
use windows_sys::Win32::System::SystemServices::{DLL_PROCESS_ATTACH, DLL_PROCESS_DETACH};

use crate::script::{Script, on_key};
use crate::settings::Ini;
use crate::{compass, gore, log, say, share, title, vh};

pub const NAME: &str = "Berserk";
/// The process that a copy of the mod has written the log in: a later copy adds to it.
const LOGGED: &str = "BERSERK_LOG";

/// This module, and whether it found ViceHook and registered (once).
static MODULE: AtomicUsize = AtomicUsize::new(0);
static ATTACHED: AtomicBool = AtomicBool::new(false);
/// Counts the reloads: a script of an earlier turn does nothing any more.
static TURN: AtomicU32 = AtomicU32::new(0);

/// ViceHook's unload handler: VISE may load this same module again.
unsafe extern "C" fn on_unload() {
    TURN.fetch_add(1, AcqRel);
    ATTACHED.store(false, Release);
    if let Some(api) = vh::api() {
        // SAFETY: ViceHook's export, with a function of this module.
        unsafe { (api.key_unregister)(on_key) };
        put_back(api);
    }
    share::close();
    log::close();
}
/// What the mod changed in the game is put back.
fn put_back(api: &vh::Api) {
    if api.game_version() == title::BUILD {
        compass::close(api.game_base());
        gore::close(api.game_base());
    }
}

pub fn folder(module: HMODULE) -> Option<PathBuf> {
    let mut buf = [0u16; 2048];
    // SAFETY: a buffer and its length.
    let n = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return None;
    }
    use std::os::windows::ffi::OsStringExt;
    Some(PathBuf::from(std::ffi::OsString::from_wide(&buf[..n])).parent()?.to_path_buf())
}

/// Where the log of a mod goes: ViceHook's own folder (it loads plugins from copies elsewhere); under
/// VISE the mod's own (plugins\), or the one above where VISE keeps a copy for itself.
pub fn home(api: &vh::Api, module: HMODULE) -> Option<PathBuf> {
    // SAFETY: a plain lookup of a loaded module.
    let vise = !unsafe { GetModuleHandleW(windows_sys::core::w!("vise_core.dll")) }.is_null();
    let own = folder(module).filter(|_| vise);
    let Some(own) = own else { return folder(api.module) };
    if own.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) { own.parent().map(PathBuf::from) } else { Some(own) }
}

fn start(api: &vh::Api) -> Option<Script> {
    std::panic::set_hook(Box::new(|e| say!("error: {e}")));
    let dir = home(api, MODULE.load(Acquire) as HMODULE);
    let pid = std::process::id().to_string();
    let again = std::env::var(LOGGED).is_ok_and(|p| p == pid);
    let ini = Ini::open(dir.as_ref().map(|d| d.join(format!("{NAME}.ini"))));
    let logs = !ini.now.log || dir.is_some_and(|d| log::open(&d.join(format!("{NAME}.log")), again));
    // SAFETY: the process's own environment, as any program sets it.
    unsafe { std::env::set_var(LOGGED, &pid) };
    let v = api.hook_version();
    say!("{NAME} {} on ViceHook {}.{}.{}{}", env!("CARGO_PKG_VERSION"), v >> 16 & 255, v >> 8 & 255, v & 255, if again { ", loaded again" } else { "" });
    let build = api.game_version();
    let script = (build == title::BUILD).then(|| Script::new(api, ini));
    if script.is_some() && !share::open() {
        say!("no memory for Enhanced Triggers: its swipe does nothing here");
    }
    let state = if script.is_some() { "running" } else { "not running: this version of the game is not supported" };
    say!("{state} (game build {build})");
    api.log(&format!("{NAME} {}: {state}", env!("CARGO_PKG_VERSION")));
    if script.is_none() {
        api.notify("Berserk: this version of the game is not supported");
    } else if !logs {
        api.notify("Berserk: no log (is the file open?)");
    }
    script
}

unsafe extern "C" fn script() {
    let Some(api) = vh::api() else { return };
    let turn = TURN.load(Acquire);
    let mut script = std::panic::catch_unwind(|| start(api)).unwrap_or(None);
    loop {
        if TURN.load(Acquire) == turn
            && let Some(s) = &mut script
        {
            s.frame(api);
        }
        api.wait();
    }
}

fn attach(module: HMODULE) -> bool {
    let Some(api) = vh::api() else { return false };
    if ATTACHED.swap(true, AcqRel) {
        return true;
    }
    match api.unload_register {
        // SAFETY: ViceHook's export, with this module and a function of it.
        Some(register) => unsafe { register(module, on_unload) },
        None => {
            // Never told of a reload: this module stays, as its script and its key lead into it.
            let mut pinned = std::ptr::null_mut();
            // SAFETY: an address in this module.
            unsafe { GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_PIN | GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, attach as *const () as *const u16, &mut pinned) };
        }
    }
    // SAFETY: ViceHook's exports, with this module and functions of it.
    unsafe {
        (api.script_register)(module, script);
        (api.key_unregister)(on_key); // never twice
        (api.key_register)(on_key);
    }
    true
}

/// Under VISE: called once the mod is loaded, outside the loader lock. Exporting it is also
/// how VISE knows this is a ViceHook mod, and gives it its ViceHook.
#[unsafe(no_mangle)]
pub extern "C" fn ViceHookOnLoad() {
    let module = MODULE.load(Acquire) as HMODULE;
    if !module.is_null() && !ATTACHED.load(Acquire) {
        attach(module);
    }
}

#[unsafe(no_mangle)]
unsafe extern "system" fn DllMain(module: HMODULE, reason: u32, reserved: *mut c_void) -> i32 {
    match reason {
        DLL_PROCESS_ATTACH => {
            MODULE.store(module as usize, Release);
            attach(module);
        }
        // Not when the process ends, nor after ViceHook told of it: it has dropped the
        // script then.
        DLL_PROCESS_DETACH if reserved.is_null() && ATTACHED.load(Acquire) => {
            if let Some(api) = vh::api() {
                // SAFETY: ViceHook's exports, with this module and a function of it.
                unsafe {
                    (api.key_unregister)(on_key);
                    (api.script_unregister)(module);
                }
                put_back(api);
                share::close();
            }
        }
        _ => {}
    }
    1
}
