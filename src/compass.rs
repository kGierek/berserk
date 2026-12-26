//! The game's own compass, out of the way of the meter. One place in the game's tables of functions leads here
//! instead: what the HUD asks, many times a second, for the setting "Compass". It hears "off" as long as the meter is
//! there. Nothing of the player's settings is changed, and the place is put back.
//! Where it is was found out with the decompilation of the game by q8j-dev.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};

use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};

use crate::mem::{Live, Memory};
use crate::say;

/// From the start of the game: the place in the table, and the function that it leads to.
const PLACE: u64 = 0x061A_6E20 + 7 * 8;
const OWN: u64 = 0x01F6_A710;
/// The setting that says there is no compass.
const OFF: u32 = 2;
/// It is looked for so often, and then no more.
const TRIES: u32 = 5;

static HIDE: AtomicBool = AtomicBool::new(false);
static BASE: AtomicU64 = AtomicU64::new(0);

/// SAFETY: the game calls it with its own object, which goes on to its own function.
unsafe extern "C" fn asks(this: *const u32) -> u8 {
    if HIDE.load(Relaxed) {
        // SAFETY: the object has the setting it asks for behind its table.
        return u8::from(unsafe { this.add(2).read() } == OFF);
    }
    let own: unsafe extern "C" fn(*const u32) -> u8 = unsafe { std::mem::transmute(BASE.load(Relaxed) + OWN) };
    unsafe { own(this) }
}
fn here() -> u64 {
    asks as *const () as u64
}

/// The place in the table that leads to `from` leads to `to`; false if it does not lead there.
fn lead(place: u64, from: u64, to: u64) -> bool {
    if place & 7 != 0 || Live.u64(place) != Some(from) {
        return false;
    }
    let mut was = 0;
    // SAFETY: eight bytes that can be read, in the game's own table; written at once, so a call meanwhile goes to the
    // one or to the other.
    unsafe {
        if VirtualProtect(place as *const _, 8, PAGE_READWRITE, &mut was) == 0 {
            return false;
        }
        let done = AtomicU64::from_ptr(place as *mut u64).compare_exchange(from, to, AcqRel, Acquire).is_ok();
        VirtualProtect(place as *const _, 8, was, &mut was);
        done
    }
}

#[derive(Default)]
pub struct Compass {
    there: bool,
    /// How often it was looked for, and when next (ms).
    tried: u32,
    next: f64,
}

impl Compass {
    /// In every frame: whether it is to be hidden.
    pub fn frame(&mut self, base: u64, hide: bool, at: f64) {
        if hide && !self.there && self.tried < TRIES && at >= self.next {
            (self.tried, self.next) = (self.tried + 1, at + 2000.0);
            BASE.store(base, Relaxed);
            self.there = lead(base + PLACE, base + OWN, here());
            if self.there || self.tried == TRIES {
                say!("the compass: {}", if self.there { "it can be hidden" } else { "not as expected in this game; it stays" });
            }
        }
        HIDE.store(hide && self.there, Relaxed);
    }
}

/// The mod goes: the game's table is as it was.
pub fn close(base: u64) {
    HIDE.store(false, Relaxed);
    lead(base + PLACE, here(), base + OWN);
}
