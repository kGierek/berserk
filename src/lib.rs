//! Berserk, a mod for GTA VI (Xbox Series build 1.0.2.1): every kill makes the player's guns fire faster for
//! a while; the fire rate otherwise is configurable. A ViceHook plugin. It writes one value: how long the gun
//! in the player's hand has waited for its next shot (see `drive`). The game sets it anew at every shot.
//! In addition, `gore` changes a table at maximum boost, and `compass` two others if the meter is shown there.
#![allow(non_snake_case)]
#![cfg_attr(not(windows), allow(dead_code))]

pub mod boost;
pub mod bubble;
#[cfg(windows)]
mod compass;
pub mod count;
pub mod drive;
pub mod gore;
pub mod guns;
pub mod kills;
#[cfg(windows)]
mod log;
pub mod mem;
pub mod meter;
pub mod options;
#[cfg(windows)]
mod rival;
#[cfg(windows)]
mod script;
pub mod settings;
#[cfg(windows)]
mod share;
#[cfg(windows)]
mod start;
pub mod tally;
pub mod title;
#[cfg(windows)]
mod vh;
