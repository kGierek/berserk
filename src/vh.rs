//! ViceHook's exports that the mod needs, looked up by name (from Enhanced
//! Triggers and Fire Rate Fix, GPL-3.0). VISE brings a ViceHook of its own with the same ones.

use std::ffi::{CString, c_char, c_void};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::w;

use crate::bubble::Picture;

/// Natives. An entity (the player's ped) is two cells.
const PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;
const IS_CONTROL_PRESSED: u64 = 0x6A8D_A5B5_0C5D_E432;
const GET_CONTROL_NORMAL: u64 = 0xACD8_4A9C_13C3_6472;
const IS_PED_RELOADING: u64 = 0x739B_A6AE_DB4E_FF39;
/// Not GET_VEHICLE_PED_IS_USING: it can still return the car after the player has got out (Kerosene).
const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
/// What has no HUD: a film, a black screen, a loading screen (as `kills` asks for it: with a cell).
const NO_HUD: [(u64, &[u64]); 3] = [(0x5729_0336_25ED_A6F2, &[]), (0x20D0_07B8_0AB8_D37F, &[]), (0x6F9A_64F3_8E2B_40A7, &[0])];
/// The control: the trigger on foot.
const ATTACK: u64 = 0x07CE_1E61;

type MakePicture = unsafe extern "C" fn(*const u32, i32, i32) -> i32;
type ChangePicture = unsafe extern "C" fn(i32, *const u32, i32, i32) -> i32;
type DrawPicture = unsafe extern "C" fn(i32, f32, f32, f32, f32, f32);
pub type Script = unsafe extern "C" fn();
/// The key, repeats, scan code, extended, with Alt; whether it was down before; whether it goes up.
pub type KeyHandler = unsafe extern "C" fn(u32, u16, u8, i32, i32, i32, i32);

pub struct Api {
    pub module: HMODULE,
    pub script_register: unsafe extern "C" fn(HMODULE, Script),
    pub script_unregister: unsafe extern "C" fn(HMODULE),
    script_wait: unsafe extern "C" fn(u32),
    pub key_register: unsafe extern "C" fn(KeyHandler),
    pub key_unregister: unsafe extern "C" fn(KeyHandler),
    draw_rect: unsafe extern "C" fn(f32, f32, f32, f32, u32),
    draw_text: unsafe extern "C" fn(*const c_char, f32, f32, f32, u32, i32),
    notify: unsafe extern "C" fn(*const c_char),
    log_line: unsafe extern "C" fn(*const c_char),
    game_version: unsafe extern "C" fn() -> u32,
    hook_version: unsafe extern "C" fn() -> u32,
    game_base: unsafe extern "C" fn() -> *mut c_void,
    native: (unsafe extern "C" fn(u64), unsafe extern "C" fn(u64), unsafe extern "C" fn() -> *const u64),
    in_view: Option<unsafe extern "C" fn() -> i32>,
    /// Since ViceHook 0.15.0: a picture from memory (premultiplied 0xAARRGGBB), new pixels for it; and drawing it.
    picture: Option<(MakePicture, ChangePicture, DrawPicture)>,
    /// Whether the game has a native; not every ViceHook can say.
    exists: Option<unsafe extern "C" fn(u64) -> i32>,
    /// Since ViceHook 0.10.0: a function to run before a reload unloads the plugin.
    pub unload_register: Option<unsafe extern "C" fn(HMODULE, unsafe extern "C" fn())>,
}

// SAFETY: plain function addresses and a module handle.
unsafe impl Send for Api {}
unsafe impl Sync for Api {}

/// Kept once found. Not found is not kept: VISE hands its ViceHook to a mod only once the
/// mod is loaded (`ViceHookOnLoad` in start.rs), so a later look may find it.
static API: OnceLock<Api> = OnceLock::new();

/// The exports; `None` without ViceHook or with one too old.
pub fn api() -> Option<&'static Api> {
    if let Some(api) = API.get() {
        return Some(api);
    }
    let found = (|| {
        // SAFETY: plain lookups; every type below is the one in ViceHook's main.h.
        unsafe {
            let module = GetModuleHandleW(w!("ViceHook.dll"));
            if module.is_null() {
                return None;
            }
            macro_rules! get {
                ($name:literal) => {
                    std::mem::transmute(GetProcAddress(module, concat!($name, "\0").as_ptr())?)
                };
            }
            Some(Api {
                module,
                script_register: get!("scriptRegister"),
                script_unregister: get!("scriptUnregister"),
                script_wait: get!("scriptWait"),
                key_register: get!("keyboardHandlerRegister"),
                key_unregister: get!("keyboardHandlerUnregister"),
                draw_rect: get!("drawRect"),
                draw_text: get!("drawText"),
                notify: get!("showNotification"),
                log_line: get!("logLine"),
                game_version: get!("getGameVersion"),
                hook_version: get!("getHookVersion"),
                game_base: get!("getGameBase"),
                native: (get!("nativeInit"), get!("nativePush64"), get!("nativeCall")),
                in_view: GetProcAddress(module, c"gameInView".as_ptr().cast()).map(|f| std::mem::transmute::<_, unsafe extern "C" fn() -> i32>(f)),
                picture: (|| {
                    Some((
                        std::mem::transmute::<_, MakePicture>(GetProcAddress(module, c"createTextureFromPixels".as_ptr().cast())?),
                        std::mem::transmute::<_, ChangePicture>(GetProcAddress(module, c"setTexturePixels".as_ptr().cast())?),
                        std::mem::transmute::<_, DrawPicture>(GetProcAddress(module, c"drawImage".as_ptr().cast())?),
                    ))
                })(),
                exists: GetProcAddress(module, c"nativeExists".as_ptr().cast()).map(|f| std::mem::transmute::<_, unsafe extern "C" fn(u64) -> i32>(f)),
                unload_register: GetProcAddress(module, c"unloadHandlerRegister".as_ptr().cast())
                    .map(|f| std::mem::transmute::<_, unsafe extern "C" fn(HMODULE, unsafe extern "C" fn())>(f)),
            })
        }
    })()?;
    Some(API.get_or_init(|| found))
}

fn c(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}

/// Player state as reported by the game in this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Player {
    /// There is one.
    pub is: bool,
    /// The trigger: pulled, and how far (0 to 1).
    pub attack: bool,
    pub far: f32,
    pub loads: bool,
    pub drives: bool,
}

/// Everything below: from the script only.
impl Api {
    pub fn wait(&self) {
        unsafe { (self.script_wait)(0) }
    }
    /// Draws a message at the bottom left, matching those of related mods. `row`: 0 is the lowest; `colour`:
    /// stripe colour; `alpha`: 1 or more is fully opaque. Drawn for one frame.
    pub fn toast(&self, text: &str, row: u8, colour: u32, alpha: f32) {
        let (y, alpha) = (0.86 - 0.046 * f32::from(row), alpha.clamp(0.0, 1.0));
        let dim = |rgba: u32| rgba & !0xFF | ((rgba & 0xFF) as f32 * alpha) as u32;
        let text = c(text);
        unsafe {
            (self.draw_rect)(0.015, y, 0.30, 0.040, dim(0x0E11_18E8));
            (self.draw_rect)(0.015, y, 0.004, 0.040, dim(colour));
            (self.draw_text)(text.as_ptr(), 0.026, y + 0.009, 0.019, dim(0xF2F2_F7FF), 0);
        }
    }
    /// Under such a message: how full something is (0 to 1).
    pub fn bar(&self, row: u8, colour: u32, full: f32) {
        let y = 0.86 - 0.046 * f32::from(row) + 0.036;
        unsafe {
            (self.draw_rect)(0.015, y, 0.30, 0.004, 0xFFFF_FF30);
            (self.draw_rect)(0.015, y, 0.30 * full.clamp(0.0, 1.0), 0.004, colour);
        }
    }
    /// A box, in parts of the screen; and a text, `x` its middle, `y` its top. For one frame.
    pub fn part(&self, [x, y, w, h]: [f32; 4], rgba: u32) {
        unsafe { (self.draw_rect)(x, y, w, h, rgba) }
    }
    pub fn middle(&self, text: &str, x: f32, y: f32, size: f32, rgba: u32) {
        unsafe { (self.draw_text)(c(text).as_ptr(), x, y, size, rgba, 1) }
    }
    /// Whether it can show pictures; one with these pixels, in the place of `old` if there is one; and drawing it, at
    /// a place and a size in parts of the screen.
    pub fn shows_pictures(&self) -> bool {
        self.picture.is_some()
    }
    pub fn picture(&self, old: Option<i32>, p: &Picture) -> Option<i32> {
        let (make, change, _) = self.picture?;
        let (at, w, h) = (p.pixels.as_ptr(), p.wide as i32, p.high as i32);
        // SAFETY: that many pixels, which are copied.
        unsafe { old.filter(|&id| change(id, at, w, h) != 0).or_else(|| Some(make(at, w, h))) }.filter(|&id| id >= 0)
    }
    pub fn draw(&self, id: i32, x: f32, y: f32, w: f32, h: f32, much: f32) {
        if let Some((.., draw)) = self.picture {
            unsafe { draw(id, x, y, w, h, much) }
        }
    }
    pub fn no_hud(&self) -> bool {
        NO_HUD.iter().any(|&(id, cells)| self.has(id) && self.ask(id, cells)[0] & 0xFF != 0)
    }
    /// The game is to be seen, and not another window.
    pub fn in_view(&self) -> bool {
        self.in_view.is_none_or(|f| unsafe { f() } != 0)
    }
    pub fn notify(&self, text: &str) {
        unsafe { (self.notify)(c(text).as_ptr()) }
    }
    pub fn log(&self, text: &str) {
        unsafe { (self.log_line)(c(text).as_ptr()) }
    }
    pub fn has(&self, id: u64) -> bool {
        self.exists.is_none_or(|f| unsafe { f(id) } != 0)
    }
    /// Calls a native that only reads.
    pub fn ask(&self, id: u64, cells: &[u64]) -> [u64; 2] {
        unsafe {
            (self.native.0)(id);
            cells.iter().for_each(|&c| (self.native.1)(c));
            let ret = (self.native.2)();
            if ret.is_null() { [0; 2] } else { [*ret, *ret.add(1)] }
        }
    }
    pub fn player(&self) -> Player {
        let ped = self.ask(PLAYER_PED_ID, &[]);
        if ped == [0; 2] {
            return Player::default();
        }
        Player {
            is: true,
            attack: self.ask(IS_CONTROL_PRESSED, &[0, ATTACK])[0] & 0xFF != 0,
            far: f32::from_bits(self.ask(GET_CONTROL_NORMAL, &[0, ATTACK])[0] as u32),
            loads: self.ask(IS_PED_RELOADING, &ped)[0] & 0xFF != 0,
            drives: self.ask(IS_PED_IN_ANY_VEHICLE, &[ped[0], ped[1], 0, 0, 0])[0] & 0xFF != 0,
        }
    }
    pub fn game_version(&self) -> u32 {
        unsafe { (self.game_version)() }
    }
    pub fn hook_version(&self) -> u32 {
        unsafe { (self.hook_version)() }
    }
    pub fn game_base(&self) -> u64 {
        unsafe { (self.game_base)() as u64 }
    }
}
