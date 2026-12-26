//! Berserk.ini, located next to the mod. Created if missing; reloaded when it changes. The mod itself only
//! modifies lines whose value was changed in the game, by a key or in a menu (see `options`).

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use crate::{guns, options};

/// Fire rate multipliers by name; the last one is the custom value.
pub const RATES: [(&str, f32); 5] = [("Slow", 0.75), ("Normal", 1.0), ("Fast", 1.5), ("Chaos", 3.0), ("Custom", 2.0)];
pub const CUSTOM: usize = RATES.len() - 1;
pub const NORMAL: usize = 1;
/// No gun fires slower or faster than that times its own rate.
pub const LEAST: f32 = 0.1;
pub const MOST: f32 = 10.0;

/// Values that `on` stands for: a kill, and the additional amount for a headshot; the time (s) for which the
/// boost is held at its maximum, and after the player downs a ped.
pub const HEAD: f32 = 0.05;
pub const NUTS: f32 = 0.05;
pub const AGAIN: f32 = 0.2;
/// What the lines that say `on` mean.
pub struct Level {
    pub kill: f32,
    pub chain: f32,
    pub chain_most: f32,
    pub fall_after: f32,
    pub fall: (f32, f32),
    pub step_hold: f32,
}
pub const USUAL: Level = Level { kill: 0.1, chain: 0.03, chain_most: 0.12, fall_after: 5.0, fall: (0.05, 0.15), step_hold: 2.0 };
pub const HARD: Level = Level { kill: 0.08, chain: 0.04, chain_most: 0.16, fall_after: 4.0, fall: (0.05, 0.18), step_hold: 1.5 };
pub const HOLD: f32 = 5.0;
pub const DOWN: f32 = 3.0;

/// Where the mod says what there is to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Messages {
    Off,
    /// In a bubble like those of the phone's text messages.
    Phone,
    /// In a line at the bottom left, for as long as there is a boost.
    Line,
}

pub const TEXT: &str = "\
; Berserk. Changes in this file take effect at once, also while the game runs.

[Berserk]
; off: every gun fires as the game has it.
Enabled = on
; There are two modes, and each switches the other one off.
; Berserk: kills make your guns faster. on or off; the key switches it in the game.
Berserk = on
BerserkKey = B
; Fire rate: your guns are always slower or faster: Slow (x0.75), Normal (x1, as the game has it), Fast (x1.5),
; Chaos (x3) or Custom (see below). The key takes the next one in the game, and so does a swipe on the
; touchpad with Enhanced Triggers. With Berserk = on it does nothing.
FireRate = Normal
FireRateKey = N
; Both keys can be another one: a letter, a digit, F1 to F24, Num 0 to Num 9, or a key code such as 0x42.
; off: no key.

; Custom, for all guns: 2 is twice as fast, 0.5 half as fast (0.1 to 10). For one gun: at the end of this file.
Custom = 2

; on: the boost is harder to get and sooner lost, but a chain of kills gives more. It is what `on` means in the
; lines below that name two numbers; a number of your own there counts in both.
HardMode = off
; Every kill makes your guns faster: on (10%, hard 8%), off, or how much, 25% for example.
KillBoost = on
; A kill by a headshot gives so much more: on (5%), off, or how much.
HeadshotBoost = on
; A shot in the balls gives so much, whether he dies or not, but not again soon for the same man: on (5%), off, or how much.
NutshotBoost = on
; With an automatic gun, headshots and nutshots soon after one another (ChainTime) give only so much of that, but for
; the first: on (20%), or how much. 100%: always all of it.
AutomaticRepeats = on
; A chain: every kill so many seconds after the one before (ChainTime) gives so much more than that one did: on (3%,
; hard 4%), off, or how much; but never more than ChainMax: on (12%, hard 16%), or how much.
ChainBoost = on
ChainMax = on
ChainTime = 5
; At most, all of it together. x2: twice as fast as the game has it.
MaxBoost = x2
; While the boost is at its most, your hits are more likely to tear off what they hit: on or off.
; Dismemberment has to be on in the game's own settings.
DismemberAtMax = on
; By how much, for every hit (with a shotgun for every pellet). It comes on top of what the gun has itself.
DismemberPistols = 25%
DismemberRevolvers = 40%
DismemberSMGs = 8%
DismemberAssaultRifles = 12%
DismemberRifles = 30%
DismemberShotguns = 10%
DismemberSniperRifles = 50%
DismemberMachineGuns = 5%
; At its most the boost stays there for so many seconds more before it can fall: on (5), off, or how many.
HoldAtMax = on
; An enemy who is down but not dead (the yellow mark) gives no boost, but it does not fall for so many
; seconds: on (3), off, or how many.
HoldOnDowned = on
; It does not fall while you load your gun: on or off.
HoldOnReload = on
; So many seconds after the last kill the boost begins to fall: on (5, hard 4), or how many.
FallAfter = on
; Every second it loses so much, slowly when there is little of it, and faster the more there is: on (5% to 15%, hard
; 5% to 18%), or how much. One number, 10% for example: always as fast.
FallPerSecond = on
; On its way down it stays at each of these (parts of the most there can be), or off; for so many seconds: on (2, hard
; 1.5), or how many.
Steps = 75%, 50%, 25%
StepHold = on
; So many seconds after the last kill it is gone, whatever is left of it (the time in which it does not fall is not
; counted). off: it only falls.
ResetAfter = off

; What you switch with the keys: Phone (like a text message on the phone), Line (at the bottom left, where the
; boost is to be seen too) or off.
Messages = Phone
; on: while berserk is on, the compass at the top of the screen makes way for a meter of the boost. off: the
; compass stays as it is.
CompassMeter = on
; HEADSHOT! and NUT SHOT! RESPECT under the meter: on or off.
HitText = on
; Berserk.log says how fast each gun fired and whom you killed (from the next start of the game): on or off.
Log = on

[Guns]
; Custom for one gun, 1.5 for example. Empty: as Custom above.
";

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The lines that say `on` mean the harder numbers; here for the log.
    pub hard: bool,
    pub enabled: bool,
    /// Which of [`RATES`].
    pub rate: usize,
    /// The key by its Windows code; 0: none.
    pub key: u32,
    /// Whether kills do anything: then `rate` is the game's own. And the key for that.
    pub berserk: bool,
    pub berserk_key: u32,
    pub custom: f32,
    /// By the hash of the gun.
    pub guns: Vec<(u32, f32)>,
    /// So much faster with each kill (0.1: 10%; 0: off), and so much more if it was a headshot.
    pub kill: f32,
    pub head: f32,
    /// So much for a hit between the legs, dead or not.
    pub nuts: f32,
    /// With an automatic gun, both give only so much of that (0 to 1) when they come soon after one another.
    pub again: f32,
    /// No faster than that times `rate`.
    pub most: f32,
    /// At the most of the boost a hit tears something off more often: whether it does, and for each of
    /// [`guns::TYPES`] by how much (0.5: +50%).
    pub limbs: bool,
    pub tears: [f32; guns::TYPES.len()],
    /// So long after the last kill (s) it begins to fall, by so much a second (when there is
    /// next to nothing, and at the most); and then it is gone (0: never).
    pub fall_after: f32,
    pub fall: (f32, f32),
    pub reset: f32,
    /// Time (s) without decay at the maximum boost, and after the player downs a ped that is still alive (0: off).
    pub hold: f32,
    pub down: f32,
    /// The boost does not decay while the player is reloading either.
    pub reloads: bool,
    /// Each kill within so long (s) of the last gives so much more than that did, up to so much.
    pub chain: f32,
    pub chain_most: f32,
    pub chain_time: f32,
    /// Where it stays on its way down (0 to 1 of the most), and for how long (s).
    pub steps: Vec<f32>,
    pub step_hold: f32,
    pub messages: Messages,
    /// The boost's meter in the place of the game's compass.
    pub meter: bool,
    /// What it says after a headshot and a hit between the legs.
    pub hit_text: bool,
    pub log: bool,
}

impl Settings {
    /// How many times as fast this gun is to fire, without the kills.
    pub fn times(&self, gun: u32) -> f32 {
        if self.rate == CUSTOM { self.guns.iter().find(|g| g.0 == gun).map_or(self.custom, |g| g.1) } else { RATES[self.rate].1 }
    }
    /// How much more often this gun tears something off at the most of the boost.
    pub fn tears_off(&self, gun: u32) -> f32 {
        if self.limbs { self.tears[guns::type_of(gun)] } else { 0.0 }
    }
}

/// `1.5`, `1,5`, `x1.5` or `150%`.
fn number(text: &str) -> Option<f32> {
    let text = text.trim().trim_start_matches(['x', 'X']).trim().replace(',', ".");
    let (text, of) = text.strip_suffix('%').map_or((text.as_str(), 1.0), |t| (t.trim(), 100.0));
    text.parse::<f32>().ok().filter(|x| x.is_finite()).map(|x| x / of)
}
fn times(text: &str) -> Option<f32> {
    number(text).filter(|&x| x > 0.0).map(|x| x.clamp(LEAST, MOST))
}

/// How much faster: `on` is `made`, `25%`, `25`, `0.25` or `x1.25`.
fn more(text: &str, made: f32) -> Option<f32> {
    match text.trim().to_lowercase().as_str() {
        "on" | "yes" | "true" => Some(made),
        "off" | "no" | "false" => Some(0.0),
        t if t.starts_with('x') => number(t).map(|x| x - 1.0),
        t => number(t).map(|x| if t.ends_with('%') || x < 1.0 { x } else { x / 100.0 }),
    }
    .filter(|x| (0.0..=MOST).contains(x))
}
/// Seconds; `off` is 0.
fn seconds(text: &str) -> Option<f32> {
    if ["off", "no", "false"].contains(&text.trim().to_lowercase().as_str()) { Some(0.0) } else { number(text.trim().trim_end_matches(['s', 'S'])).filter(|x| (0.0..=3600.0).contains(x)) }
}

/// `10%`, or `5% to 15%`: from the least to the most.
fn fall(text: &str, made: (f32, f32)) -> Option<(f32, f32)> {
    if is_on(text) {
        return Some(made);
    }
    let text = text.to_lowercase().replace("..", "to").replace('-', "to");
    let mut both = text.splitn(2, "to").map(|t| more(t, 0.1));
    let least = both.next()??;
    Some((least, both.next().unwrap_or(Some(least))?))
}
/// `75%, 50%, 25%`, or `off`.
fn steps(text: &str) -> Option<Vec<f32>> {
    match text.trim().to_lowercase().as_str() {
        "off" | "no" | "false" | "0" => Some(vec![]),
        "on" | "yes" | "true" => Some(STEPS.to_vec()),
        t => t.replace(" %", "%").split([',', '/', ' ']).filter(|t| !t.is_empty()).map(|t| more(t, 0.0).filter(|x| (0.01..=1.0).contains(x))).collect(),
    }
}
const STEPS: [f32; 3] = [0.75, 0.5, 0.25];

/// The same, and `on` is `made`.
fn hold(text: &str, made: f32) -> Option<f32> {
    if is_on(text) { Some(made) } else { seconds(text) }
}
fn is_on(text: &str) -> bool {
    ["on", "yes", "true"].contains(&text.trim().to_lowercase().as_str())
}

/// The Windows code of a key; 0 for none. `None`: there is no such key.
fn key(text: &str) -> Option<u32> {
    let name: String = text.to_uppercase().chars().filter(|c| c.is_alphanumeric()).collect();
    let digits = |s: &str, from: u32, to: u32| s.parse::<u32>().ok().filter(|n| (from..=to).contains(n));
    Some(match name.as_str() {
        "" | "0" | "OFF" | "NONE" => 0,
        "INSERT" => 0x2D,
        "DELETE" => 0x2E,
        "HOME" => 0x24,
        "END" => 0x23,
        "PAGEUP" => 0x21,
        "PAGEDOWN" => 0x22,
        "TAB" => 0x09,
        "CAPSLOCK" => 0x14,
        "PAUSE" => 0x13,
        n if n.len() == 1 && n.is_ascii() => u32::from(n.as_bytes()[0]),
        n if n.starts_with("0X") => u32::from_str_radix(&n[2..], 16).ok().filter(|k| (1..=0xFE).contains(k))?,
        n if n.starts_with("NUM") => 0x60 + digits(n.trim_start_matches("NUMPAD").trim_start_matches("NUM"), 0, 9)?,
        n if n.starts_with('F') => 0x6F + digits(&n[1..], 1, 24)?,
        _ => return None,
    })
}

/// What is not there, or not to be understood, is as in the file that the mod writes. `wrong`: what was not.
const OFF: [&str; 4] = ["0", "false", "off", "no"];
fn lines(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.trim_start_matches('\u{FEFF}').lines().filter_map(|l| l.split(';').next()?.split_once('=')).map(|(n, v)| (n.trim(), v.trim()))
}
pub fn parse(text: &str, wrong: &mut Vec<String>) -> Settings {
    // First, as the other lines go by it, wherever they are.
    let hard = lines(text).filter(|(name, value)| name.eq_ignore_ascii_case("hardmode") && !value.is_empty()).last().is_some_and(|(_, value)| !OFF.contains(&value.to_lowercase().as_str()));
    let l = if hard { HARD } else { USUAL };
    let mut s = Settings { hard, enabled: true, rate: NORMAL, key: 0x4E, berserk: true, berserk_key: 0x42, custom: RATES[CUSTOM].1, guns: vec![], kill: l.kill, head: HEAD, nuts: NUTS, again: AGAIN, most: 2.0, limbs: true, tears: guns::TYPES.map(|t| t.2), fall_after: l.fall_after, fall: l.fall, reset: 0.0, hold: HOLD, down: DOWN, reloads: true, chain: l.chain, chain_most: l.chain_most, chain_time: 5.0, steps: STEPS.to_vec(), step_hold: l.step_hold, messages: Messages::Phone, meter: true, hit_text: true, log: true };
    let (mut one_by_one, mut berserk) = (false, None);
    for line in text.trim_start_matches('\u{FEFF}').lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        if line.starts_with('[') {
            one_by_one = line.to_lowercase().starts_with("[guns");
            continue;
        }
        let Some((name, value)) = line.split_once('=').map(|(n, v)| (n.trim(), v.trim())) else { continue };
        if value.is_empty() {
            continue;
        }
        let on = !OFF.contains(&value.to_lowercase().as_str());
        let put = |to: &mut f32, value: Option<f32>| value.map(|v| *to = v).is_some();
        let known = if one_by_one {
            guns::by_name(name).zip(times(value)).map(|(gun, x)| s.guns.push((gun, x))).is_some()
        } else {
            match name.to_lowercase().as_str() {
                "hardmode" => true,
                "enabled" => (s.enabled = on, true).1,
                "firerate" => RATES.iter().position(|r| r.0.eq_ignore_ascii_case(value)).map(|n| s.rate = n).is_some(),
                "fireratekey" => key(value).map(|k| s.key = k).is_some(),
                "berserk" => (berserk = Some(on), true).1,
                "berserkkey" => key(value).map(|k| s.berserk_key = k).is_some(),
                "custom" => put(&mut s.custom, times(value)),
                "killboost" => put(&mut s.kill, more(value, l.kill)),
                "nutshotboost" => put(&mut s.nuts, more(value, NUTS)),
                "automaticrepeats" => put(&mut s.again, if value == "100%" { Some(1.0) } else { more(value, AGAIN).map(|x| x.min(1.0)) }),
                "headshotboost" => put(&mut s.head, more(value, HEAD)),
                "maxboost" => put(&mut s.most, number(value).map(|x| x.clamp(1.0, MOST))),
                "dismemberatmax" => (s.limbs = on, true).1,
                n if n.starts_with("dismember") => match guns::TYPES.iter().position(|t| t.0.eq_ignore_ascii_case(&n[9..])) {
                    Some(t) => put(&mut s.tears[t], more(value, guns::TYPES[t].2).map(|x| x.min(1.0))),
                    None => false,
                },
                "fallafter" => put(&mut s.fall_after, hold(value, l.fall_after)),
                "fallpersecond" => fall(value, l.fall).map(|f| s.fall = f).is_some(),
                "chainboost" => put(&mut s.chain, more(value, l.chain)),
                "chainmax" => put(&mut s.chain_most, more(value, l.chain_most)),
                "chaintime" => put(&mut s.chain_time, seconds(value)),
                "steps" => steps(value).map(|all| s.steps = all).is_some(),
                "stephold" => put(&mut s.step_hold, hold(value, l.step_hold)),
                "holdonreload" => (s.reloads = on, true).1,
                "resetafter" => put(&mut s.reset, seconds(value)),
                "holdatmax" => put(&mut s.hold, hold(value, HOLD)),
                "holdondowned" => put(&mut s.down, hold(value, DOWN)),
                "messages" => match value.to_lowercase().as_str() {
                    "line" => (s.messages = Messages::Line, true).1,
                    "phone" | "on" | "yes" | "true" | "1" => (s.messages = Messages::Phone, true).1,
                    _ if !on => (s.messages = Messages::Off, true).1,
                    _ => false,
                },
                "compassmeter" => (s.meter = on, true).1,
                "hittext" => (s.hit_text = on, true).1,
                "log" => (s.log = on, true).1,
                _ => false,
            }
        };
        if !known {
            wrong.push(line.to_owned());
        }
    }
    // Only one of the two is active; if berserk is not specified, a fire rate other than normal takes precedence.
    s.berserk = berserk.unwrap_or(s.rate == NORMAL);
    if s.berserk {
        s.rate = NORMAL;
    }
    s
}

/// The text with another value for `name`; the rest stays as it is.
pub fn with(text: &str, name: &str, value: &str) -> String {
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let is = |line: &str| line.split(';').next().and_then(|l| l.split_once('=')).is_some_and(|(n, _)| n.trim().eq_ignore_ascii_case(name));
    // Under [Guns] it would say nothing.
    let mut among_guns = false;
    let mut counts = |line: &str| {
        if line.trim_start().starts_with('[') {
            among_guns = line.trim_start().to_lowercase().starts_with("[guns");
        }
        !among_guns && is(line)
    };
    let new = format!("{name} = {value}");
    let mut lines: Vec<String> = text.split('\n').map(|l| l.trim_end_matches('\r').to_owned()).collect();
    // The last one counts, as when it is read.
    match (0..lines.len()).filter(|&n| counts(&lines[n])).last() {
        Some(n) => {
            let note = lines[n].split_once(';').map_or(String::new(), |(_, note)| format!(" ;{note}"));
            lines[n] = new + &note;
        }
        None => {
            let after = lines.iter().position(|l| l.trim().to_lowercase().starts_with("[berserk")).map_or(0, |n| n + 1);
            lines.insert(after, new);
        }
    }
    lines.join(end)
}

/// Notepad may save it as UTF-16.
fn text(bytes: &[u8]) -> String {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => String::from_utf16_lossy(&rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}
fn bytes(text: &str, like: &[u8]) -> Vec<u8> {
    if like.starts_with(&[0xFF, 0xFE]) {
        [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect()
    } else {
        text.as_bytes().to_vec()
    }
}

pub struct Ini {
    path: Option<PathBuf>,
    changed: Option<SystemTime>,
    looked: Instant,
    /// When the fire rate was changed or berserk was toggled in the game, while not yet written to the file.
    chose: Option<Instant>,
    pub now: Settings,
    /// Lines in it that say nothing to the mod, to be told once.
    pub wrong: Vec<String>,
}

impl Ini {
    const EVERY: Duration = Duration::from_secs(2);
    /// The change is written only after this delay, as the selection may still advance to the next value.
    const AFTER: Duration = Duration::from_millis(1500);

    pub fn open(path: Option<PathBuf>) -> Self {
        if let Some(p) = path.as_ref().filter(|p| !p.exists()) {
            let guns: String = guns::names().map(|n| format!("{n} =\n")).collect();
            let _ = std::fs::write(p, (TEXT.to_owned() + &guns).replace('\n', "\r\n"));
        }
        let mut ini = Self { path, changed: None, looked: Instant::now(), chose: None, now: parse("", &mut vec![]), wrong: vec![] };
        ini.read();
        ini
    }

    /// The next fire rate (`by` 1), or another; and berserk is off.
    pub fn choose(&mut self, by: i32) {
        self.now.berserk = false;
        self.now.rate = (self.now.rate as i32).wrapping_add(by).rem_euclid(RATES.len() as i32) as usize;
        self.is_chosen();
    }

    /// Berserk on or off; and either way no other fire rate.
    pub fn switch(&mut self) {
        (self.now.berserk, self.now.rate) = (!self.now.berserk, NORMAL);
        self.is_chosen();
    }
    fn is_chosen(&mut self) {
        self.chose = Some(Instant::now());
        options::is(|text| self.mode_in(text));
    }

    /// In every frame; whether the file says something else now.
    pub fn look(&mut self) -> bool {
        let asked = options::asked();
        if !asked.is_empty() {
            if self.chose.take().is_some() {
                self.write();
            }
            let before = self.now.clone();
            self.change(|text| asked.iter().fold(text.to_owned(), |text, (name, value)| with(&text, name, value)));
            // Whatever became of it: what the file says is what counts.
            self.changed = None;
            self.read();
            return self.now != before;
        }
        if self.chose.is_some_and(|t| t.elapsed() >= Self::AFTER) {
            self.chose = None;
            self.write();
        }
        if self.chose.is_some() || self.looked.elapsed() < Self::EVERY {
            return false;
        }
        self.looked = Instant::now();
        let before = self.now.clone();
        self.read();
        self.now != before
    }

    fn read(&mut self) {
        let Some(path) = &self.path else { return };
        let changed = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        // Not while an editor has it: then the next time.
        if changed != self.changed
            && let Ok(bytes) = std::fs::read(path)
        {
            self.wrong.clear();
            let text = text(&bytes);
            (self.changed, self.now) = (changed, parse(&text, &mut self.wrong));
            options::is(|_| text);
        }
    }

    /// Only those two lines, in the file as it is now.
    fn write(&self) {
        self.change(|text| self.mode_in(text));
    }
    fn mode_in(&self, text: &str) -> String {
        let now = with(text, "FireRate", RATES[self.now.rate].0);
        // Not where it says so already: it may be `yes`, or not be there at all.
        let says = parse(&now, &mut vec![]);
        if (says.berserk, says.rate) == (self.now.berserk, self.now.rate) { now } else { with(&now, "Berserk", if self.now.berserk { "on" } else { "off" }) }
    }
    fn change(&self, to: impl FnOnce(&str) -> String) {
        let Some(path) = &self.path else { return };
        if let Ok(old) = std::fs::read(path) {
            // Saved in another way than those two, it would lose letters: then it is left alone.
            let was = text(&old);
            let new = bytes(&to(&was), &old);
            if new != old && bytes(&was, &old) == old {
                let _ = std::fs::write(path, new);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> (Settings, Vec<String>) {
        let mut wrong = vec![];
        (parse(text, &mut wrong), wrong)
    }

    #[test]
    fn what_it_says() {
        let made = Settings { hard: false, enabled: true, rate: 1, key: 0x4E, berserk: true, berserk_key: 0x42, custom: 2.0, guns: vec![], kill: 0.1, head: 0.05, nuts: 0.05, again: 0.2, most: 2.0, limbs: true, tears: [0.25, 0.4, 0.08, 0.12, 0.3, 0.1, 0.5, 0.05], fall_after: 5.0, fall: (0.05, 0.15), reset: 0.0, hold: 5.0, down: 3.0, reloads: true, chain: 0.03, chain_most: 0.12, chain_time: 5.0, steps: vec![0.75, 0.5, 0.25], step_hold: 2.0, messages: Messages::Phone, meter: true, hit_text: true, log: true };
        assert_eq!((read(TEXT), read("")), ((made.clone(), vec![]), (made.clone(), vec![])));
        let his = "\u{FEFF}[Berserk]\r\nenabled=0 ; off\nFIRERATE = chaos\nFireRateKey = F8\nBerserk = off\nBerserkKey = F11\nCustom = x1,25\nKillBoost = 25\nHeadshotBoost = off\nNutshotBoost = 30%\nMaxBoost = 300%\nDismemberAtMax = off\ndismembersmgs = 20\nDismemberShotguns = off\nFallAfter = 2,5 s\nFallPerSecond = 0.05\nResetAfter = off\nHoldAtMax = 8 s\nHoldOnDowned = off\nHoldOnReload = off\nChainBoost = off\nChainMax = 20\nChainTime = 3 s\nSteps = 90%, 40\nStepHold = 1,5\nMessages = no\nCompassMeter = off\nAutomaticRepeats = 50%\nHitText = off\nLog=0\n[Guns]\nBZI Vatra = 0.5\n0x1B42DD9 = 40\nDuke 556 =\nFist = 2\n";
        let (s, wrong) = read(his);
        assert_eq!(s, Settings { hard: false, enabled: false, rate: 3, key: 0x77, berserk: false, berserk_key: 0x7A, custom: 1.25, guns: vec![(0x5EA6_E528, 0.5), (0x01B4_2DD9, 10.0)], kill: 0.25, head: 0.0, nuts: 0.3, again: 0.5, most: 3.0, limbs: false, tears: [0.25, 0.4, 0.2, 0.12, 0.3, 0.0, 0.5, 0.05], fall_after: 2.5, fall: (0.05, 0.05), reset: 0.0, hold: 8.0, down: 0.0, reloads: false, chain: 0.0, chain_most: 0.2, chain_time: 3.0, steps: vec![0.9, 0.4], step_hold: 1.5, messages: Messages::Off, meter: false, hit_text: false, log: false });
        assert_eq!(wrong, ["Fist = 2"]);
        // Hard mode applies to settings that are `on` or missing; a custom number is kept. The line may be anywhere.
        let hard = Settings { hard: true, kill: 0.08, chain: 0.04, chain_most: 0.16, fall_after: 4.0, fall: (0.05, 0.18), step_hold: 1.5, ..made.clone() };
        assert_eq!(read(&TEXT.replace("HardMode = off", "HardMode = on")), (hard.clone(), vec![]));
        assert_eq!(read("KillBoost = on\nFallAfter = 7\nHardMode = on"), (Settings { fall_after: 7.0, ..hard }, vec![]));
        assert_eq!(["5% to 15%", "5%-15%", "0.05 to 0.15", "10", "off", "15 to 5", "5% to", "much"].map(|t| fall(t, (0.0, 0.0))), [Some((0.05, 0.15)), Some((0.05, 0.15)), Some((0.05, 0.15)), Some((0.1, 0.1)), Some((0.0, 0.0)), Some((0.15, 0.05)), None, None]);
        assert_eq!(["off", "on", "80%", "80 / 20", "100 %, 40 %", "50, 120", "half"].map(steps), [Some(vec![]), Some(STEPS.to_vec()), Some(vec![0.8]), Some(vec![0.8, 0.2]), Some(vec![1.0, 0.4]), None, None]);
        assert_eq!(["Line", "on", "phone", "off", "sms"].map(|m| read(&format!("Messages = {m}"))).map(|(s, w)| (s.messages, w.len())), [(Messages::Line, 0), (Messages::Phone, 0), (Messages::Phone, 0), (Messages::Off, 0), (Messages::Phone, 1)]);
        let (s, wrong) = read("FireRate = Turbo\nCustom = -1\nFireRateKey = Ctrl+B\nKillBoost = x1.2\nHeadshotBoost = -5\nWhat = 1\nFallAfter = soon\n");
        assert!((s.kill - 0.2).abs() < 1e-6);
        assert_eq!((Settings { kill: 0.1, ..s }, wrong.len()), (made.clone(), 6));
        assert_eq!(["on", "OFF", "10%", "10", "0.1", "x3", "1", "x0.5", "lots"].map(|t| more(t, 0.3).map(|x| (x * 1000.0).round())), [Some(300.0), Some(0.0), Some(100.0), Some(100.0), Some(100.0), Some(2000.0), Some(10.0), None, None]);
    }

    #[test]
    fn keys() {
        let all = ["b", "7", "0", "off", "F1", "F24", "Num 0", "Numpad9", "Page Up", "0x42", "0xDC", "F25", "Ctrl+B", "0x0"];
        assert_eq!(all.map(key), [Some(0x42), Some(0x37), Some(0), Some(0), Some(0x70), Some(0x87), Some(0x60), Some(0x69), Some(0x21), Some(0x42), Some(0xDC), None, None, None]);
    }

    #[test]
    fn how_fast_a_gun_is() {
        let (mut s, _) = read("FireRate = Custom\nCustom = 3\n[Guns]\nBZI Vatra = 1.5");
        assert_eq!((s.times(0x5EA6_E528), s.times(1)), (1.5, 3.0));
        s.rate = 2;
        assert_eq!((s.times(0x5EA6_E528), s.times(1)), (1.5, 1.5));
        s.rate = 0;
        assert_eq!(s.times(0x5EA6_E528), 0.75);
    }

    #[test]
    fn berserk_on_and_off() {
        let off = with(TEXT, "Berserk", "off");
        assert!(!read(&off).0.berserk && off.lines().count() == TEXT.lines().count());
        assert_eq!(with(&off, "Berserk", "on"), TEXT, "and no other line");
        // A file from an earlier version has no such line.
        assert_eq!(with("[Berserk]\nLog = on\n", "Berserk", "off"), "[Berserk]\nBerserk = off\nLog = on\n");
        // Only one of the two; and another fire rate alone says that berserk is off.
        let both = |text: &str| (read(text).0.berserk, read(text).0.rate);
        assert_eq!([both("Berserk = on\nFireRate = Fast"), both("FireRate = Fast"), both("Berserk = off\nFireRate = Normal"), both("FireRate = Normal")], [(true, 1), (false, 2), (false, 1), (true, 1)]);
    }

    #[test]
    fn another_rate_changes_one_line() {
        let with_rate = |text: &str, rate: &str| with(text, "FireRate", rate);
        let is = |text: &str| read(&text.replace("Berserk = on", "Berserk = off")).0.rate;
        let new = with_rate(TEXT, "Chaos");
        assert_eq!((is(&new), new.lines().count()), (3, TEXT.lines().count()));
        assert_eq!(new.replace("FireRate = Chaos", "FireRate = Normal"), TEXT);
        assert_eq!(with_rate("a\r\n firerate=Slow ; mine\r\nb\r\n", "Fast"), "a\r\nFireRate = Fast ; mine\r\nb\r\n");
        assert_eq!(with_rate("[Berserk]\nKey = B\n", "Slow"), "[Berserk]\nFireRate = Slow\nKey = B\n");
        // Written at the end, among the guns, it says nothing, and is left there.
        assert_eq!(with_rate("FireRate = Fast\n[Guns]\nFireRate = Chaos\n", "Slow"), "FireRate = Slow\n[Guns]\nFireRate = Chaos\n");
        assert_eq!(is(&with_rate("", "Slow")), 0);
        let wide = bytes("\u{FEFF}FireRate = Fast", &[]);
        let wide = [vec![0xFF, 0xFE], text(&wide).trim_start_matches('\u{FEFF}').encode_utf16().flat_map(u16::to_le_bytes).collect()].concat();
        assert_eq!(is(&text(&bytes(&with_rate(&text(&wide), "Slow"), &wide))), 0);
    }

    #[test]
    fn the_file() {
        let path = std::env::temp_dir().join(format!("Berserk-{}.ini", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut ini = Ini::open(Some(path.clone()));
        assert!(ini.wrong.is_empty() && ini.now == read("").0 && std::fs::read_to_string(&path).unwrap().contains("Kozlov Hind =\r\n"));
        // On by three, and back by one: it is in the file a moment later.
        (ini.choose(3), ini.choose(-1));
        assert!(!ini.look() && std::fs::read_to_string(&path).unwrap().contains("FireRate = Normal"));
        std::thread::sleep(Ini::AFTER);
        ini.look();
        assert!(std::fs::read_to_string(&path).unwrap().contains("FireRate = Chaos\r\n") && ini.now.rate == 3 && !ini.now.berserk);
        assert!(std::fs::read_to_string(&path).unwrap().contains("\r\nBerserk = off\r\nBerserkKey = B\r\n"));
        // Berserk on: the fire rate is the game's own again. And off: it still is.
        ini.switch();
        std::thread::sleep(Ini::AFTER);
        ini.look();
        assert!(std::fs::read_to_string(&path).unwrap().contains("\r\nBerserk = on\r\n") && ini.now.berserk && ini.now.rate == NORMAL);
        assert!(std::fs::read_to_string(&path).unwrap().contains("\r\nFireRate = Normal\r\n"));
        ini.switch();
        std::thread::sleep(Ini::AFTER);
        ini.look();
        std::thread::sleep(Ini::EVERY);
        assert!(!ini.look() && !ini.now.berserk && ini.now.rate == NORMAL, "what is in the file is the same");
        // The file is edited manually.
        std::fs::write(&path, "FireRate = Slow\nCustom = 4").unwrap();
        std::thread::sleep(Ini::EVERY);
        assert!(ini.look() && ini.now.rate == 0 && ini.now.custom == 4.0 && !ini.look());
        // Saved with letters of another code page: not touched, as they would be lost.
        let old = b"; szybko\x9c\xe6\r\nFireRate = Slow\r\n";
        std::fs::write(&path, old).unwrap();
        ini.choose(1);
        std::thread::sleep(Ini::AFTER);
        ini.look();
        assert_eq!(std::fs::read(&path).unwrap(), old);
        let _ = std::fs::remove_file(&path);
    }
}
