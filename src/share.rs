//! `Local\FireMode.<process id>`: memory that Enhanced Triggers knows of too, so that a swipe on the
//! DualSense's touchpad takes the next fire rate, or the one before. This mod makes it; Enhanced
//! Triggers counts one of two numbers up for each swipe, may see how fast the gun is now, and finds the two functions
//! for its page of this mod's settings (`options`). The name is
//! from when this mod was to be called Fire Mode, and stays: the other mod looks for it.

use std::sync::atomic::{AtomicPtr, AtomicU32, AtomicU64, Ordering::*};

use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_READ, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READWRITE, UnmapViewOfFile};
use windows_sys::Win32::System::SystemInformation::GetTickCount64;

/// "FMD1".
const MAGIC: u32 = 0x3144_4D46;
const VERSION: u32 = 1;
const SIZE: usize = 4096;

/// Each a u32, little-endian, read and written in one go.
#[repr(C)]
struct Shared {
    /// Written last: from then on the others are what they are said to be.
    magic: AtomicU32,
    version: AtomicU32,
    /// Enhanced Triggers adds 1: the next fire rate, or the one before.
    next: AtomicU32,
    previous: AtomicU32,
    /// The low half of GetTickCount64, in every frame of the script; 0: the mod is gone.
    alive: AtomicU32,
    /// The hash of the gun in hand (0: none).
    gun: AtomicU32,
    /// Always 0: the gun fires as it is made. Other numbers were for bursts.
    mode: AtomicU32,
    /// An f32: how many times as fast it is now.
    times: AtomicU32,
    /// Always 0.
    burst: AtomicU32,
    _none: AtomicU32,
    /// Where `options::options` and `options::choose_option` are; 0: the mod is gone.
    options: AtomicU64,
    choose: AtomicU64,
}
const _: () = assert!(size_of::<Shared>() == 0x38 && std::mem::offset_of!(Shared, alive) == 0x10 && std::mem::offset_of!(Shared, burst) == 0x20 && std::mem::offset_of!(Shared, options) == 0x28);

static VIEW: AtomicPtr<Shared> = AtomicPtr::new(std::ptr::null_mut());
/// The two numbers as they were last seen.
static SEEN: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];

fn shared() -> Option<&'static Shared> {
    // SAFETY: what `open` mapped; `close` runs on the thread of the script, never in the midst of it.
    unsafe { VIEW.load(Acquire).as_ref() }
}

/// Makes the memory, or finds that of a copy of the mod before this one, if Enhanced Triggers still has it.
pub fn open() -> bool {
    close();
    let name: Vec<u16> = format!("Local\\FireMode.{}", std::process::id()).encode_utf16().chain([0]).collect();
    // SAFETY: plain calls, with a name that ends in 0; memory that begins with zeros and is large enough.
    let view = unsafe {
        let handle = CreateFileMappingW(INVALID_HANDLE_VALUE, std::ptr::null(), PAGE_READWRITE, 0, SIZE as u32, name.as_ptr());
        if handle.is_null() {
            return false;
        }
        let view = MapViewOfFile(handle, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, SIZE).Value.cast::<Shared>();
        if view.is_null() {
            CloseHandle(handle);
            return false;
        }
        // The handle stays open until the game ends. The name goes with the last handle, whoever still
        // looks at the memory, and the next copy of the mod would make another that nobody knows.
        VIEW.store(view, Release);
        &*view
    };
    // Swipes of before are not for this copy.
    SEEN[0].store(view.next.load(Acquire), Relaxed);
    SEEN[1].store(view.previous.load(Acquire), Relaxed);
    view.version.store(VERSION, Relaxed);
    view.times.store(1f32.to_bits(), Relaxed);
    view.mode.store(0, Relaxed);
    view.burst.store(0, Relaxed);
    view.choose.store(crate::options::choose_option as *const () as u64, Release);
    view.options.store(crate::options::options as *const () as u64, Release);
    view.magic.store(MAGIC, Release);
    true
}

pub fn close() {
    let view = VIEW.swap(std::ptr::null_mut(), AcqRel);
    // SAFETY: what `open` mapped, once.
    unsafe {
        if let Some(s) = view.as_ref() {
            s.options.store(0, Release);
            s.choose.store(0, Release);
            s.alive.store(0, Release);
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: view.cast() });
        }
    }
}

/// So many fire rates on since the last look (below 0: back).
pub fn swipes() -> i32 {
    let Some(s) = shared() else { return 0 };
    let since = |now: &AtomicU32, seen: &AtomicU32| {
        let now = now.load(Acquire);
        now.wrapping_sub(seen.swap(now, Relaxed)) as i32
    };
    since(&s.next, &SEEN[0]).wrapping_sub(since(&s.previous, &SEEN[1]))
}

/// In every frame: the gun, and how many times as fast it is.
pub fn tell(gun: u32, times: f32) {
    let Some(s) = shared() else { return };
    s.gun.store(gun, Relaxed);
    s.times.store(times.to_bits(), Relaxed);
    // SAFETY: a plain call.
    s.alive.store((unsafe { GetTickCount64() } as u32).max(1), Release);
}
