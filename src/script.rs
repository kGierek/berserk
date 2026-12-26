//! Per-frame update of the mod: the kills, the selected fire rate, and the gun in the player's hand.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU32, Ordering::*};
use std::time::Instant;

use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, GetForegroundWindow, GetWindowThreadProcessId};

use crate::boost::Boost;
use crate::bubble::{self, Sign};
use crate::compass::Compass;
use crate::drive::{At, Drive, Frame, Kind};
use crate::gore::{self, Gore};
use crate::kills::Kills;
use crate::mem::{Live, put};
use crate::settings::{CUSTOM, Ini, LEAST, MOST, Messages, NORMAL, RATES};
use crate::tally::Tally;
use crate::vh::{Api, Player};
use crate::{compass, guns, meter, rival, say, share, title};

/// So long without a turn: the game was paused (ms).
const PAUSE: f64 = 400.0;
/// Without a shot or a pull for so long, it is over (ms).
const OVER: f64 = 1000.0;
/// Each of the related mods has its own row at the bottom left; this one has the fourth and the one above it.
const ROW: u8 = 3;
const BLUE: u32 = 0x3E9A_FFFF;
const RED: u32 = 0xFF4A_3EFF;
/// A headshot, and the boost at its most.
const HOT: u32 = 0xFF6A_5EFF;
/// A message is there for so long, and fades over the last of it (ms).
const SHOWN: f64 = 2500.0;
const FADES: f64 = 400.0;
/// A bubble is there for so long (ms).
const BUBBLE: f64 = 4000.0;
/// The meter is most of the way there after so long (ms).
const GOES_IN: f64 = 90.0;
/// "Headshot" for so long (ms).
const HEADSHOT: f64 = 1200.0;
/// What a hit was is said for so long (ms).
const HIT_TEXT: f64 = 2000.0;
/// With `frames`: the maximum number of frames logged, and for how long after a player action (ms).
const LINES: u32 = 150_000;
const AFTER: f64 = 700.0;

/// The keys for the next fire rate and for berserk (0: none), and the number of presses of each since
/// the last check by the script.
static KEYS: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
static PRESSED: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

/// VISE hands on keys that go to another program too, as long as the game can be seen.
fn in_front() -> bool {
    let mut process = 0;
    // SAFETY: plain calls, one of which fills the number it is given.
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut process);
        process == GetCurrentProcessId()
    }
}

/// How large the picture of the game is, in pixels. None while another window is in front.
fn window() -> Option<(u32, u32)> {
    if cfg!(feature = "local") {
        return Some((2576, 1078));
    }
    if !in_front() {
        return None;
    }
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY: a window's handle, or none, and a place for the answer.
    let there = unsafe { GetClientRect(GetForegroundWindow(), &mut r) } != 0;
    (there && r.right >= 320 && r.bottom >= 200).then_some((r.right as u32, r.bottom as u32))
}

pub unsafe extern "C" fn on_key(key: u32, _: u16, _: u8, _: i32, _: i32, was_down: i32, is_up: i32) {
    if key == 0 || was_down != 0 || is_up != 0 {
        return;
    }
    for (its, pressed) in KEYS.iter().zip(&PRESSED) {
        if key == its.load(Relaxed) && (cfg!(feature = "local") || in_front()) {
            pressed.fetch_add(1, Relaxed);
        }
    }
}

/// `x1.5`, `x0.75`, `x3`.
fn x(times: f32) -> String {
    let t = format!("{times:.2}");
    format!("x{}", t.trim_end_matches('0').trim_end_matches('.'))
}

/// The gun in the player's hand.
struct Gun {
    at_memory: u64,
    hash: u32,
    /// Its last shot, by its own word (ms of the game's clock).
    last: Option<u32>,
    drive: Drive,
    tally: Tally,
    /// With what it was fired since the last result: the slowest, and the fastest; and whether some of it was
    /// in slow motion, where a gun does not go by the game's clock.
    with: Option<(f32, f32)>,
    slow: bool,
    /// Number of consecutive frames in which it was not found in the player's hand.
    gone: u32,
}
/// It may be there again after a frame or two in which it cannot be read.
const GONE: u32 = 10;

/// A message like the phone's: since when and until when it is there (ms), for which window it is drawn, and where
/// it is in that (left, top, width, height; parts of it).
struct Bubble {
    text: bubble::Text,
    since: f64,
    until: f64,
    screen: (u32, u32),
    place: [f32; 4],
}

/// The meter in the place of the compass: its sign as it is drawn (for which window, on which ground, where), and
/// how full it looks: it goes to where the boost is, and does not jump.
#[derive(Default)]
struct Meter {
    sign: Option<((u32, u32), u32, [f32; 4])>,
    picture: Option<i32>,
    full: f32,
    at: f64,
    /// The last kill's part of it: from where, since when (ms), and whether it was a headshot or one between
    /// the legs.
    gain: Option<(f32, f64, bool, bool)>,
}

pub struct Script {
    base: u64,
    start: Instant,
    ini: Ini,
    gaps: HashMap<u32, f32>,
    kinds: HashMap<u32, Kind>,
    gun: Option<Gun>,
    /// What was found out about the game goes from gun to gun.
    drive: Drive,
    kills: Kills,
    boost: Boost,
    gore: Gore,
    /// The game's clock in the last frame, and how much of its time went by (ms): that is the boost's.
    clock: Option<u32>,
    game: f64,
    /// When the last headshot was, and the last hit between the legs; and the last kill, in the game's time.
    head: f64,
    nuts: f64,
    kill: f64,
    /// The last frame: the clock, its number; and when that was (ms since the start).
    last: Option<(u32, u32)>,
    at: f64,
    /// When the script had its last turn (ms).
    turned: f64,
    /// The trigger, as the game sees it; whether a gun fired in the frame before.
    held: bool,
    fired: bool,
    /// Another mod writes to the same timer: the required user action; the time of the last check, and the time
    /// since which the notice has been displayed.
    rival: rival::Asks,
    looked: f64,
    warned: Option<f64>,
    message: Option<(String, u32, f64)>,
    /// The bubble, and the picture that it is on; it cannot be shown.
    bubble: Option<Bubble>,
    picture: Option<i32>,
    no_bubble: bool,
    meter: Meter,
    compass: Compass,
    /// The time of the last player action; and the number of frames logged.
    busy: f64,
    lines: u32,
    /// Why there was no gun, each said once.
    why: Vec<(u32, &'static str)>,
    refused: bool,
    broken: bool,
}

impl Script {
    pub fn new(api: &Api, ini: Ini) -> Self {
        if cfg!(feature = "frames") {
            say!("frames: F ms since the frame before, g what the game's clock has for that | times as fast | trigger 0/1, how far | timer: state, ready, wait (ms) > what was written | what it does | the game's clock (ms), the gun's last shot, S = there was one | shots a second by the gun, its gap (ms) | R loads, V in a vehicle");
        }
        let mut s = Self {
            base: api.game_base(),
            start: Instant::now(),
            ini,
            gaps: HashMap::new(),
            kinds: HashMap::new(),
            gun: None,
            drive: Drive::default(),
            kills: Kills::default(),
            boost: Boost::default(),
            gore: Gore::default(),
            clock: None,
            game: 0.0,
            head: -1e9,
            nuts: -1e9,
            kill: -1e9,
            last: None,
            at: 0.0,
            turned: 0.0,
            held: false,
            fired: false,
            rival: None,
            looked: -1e9,
            warned: None,
            message: None,
            bubble: None,
            picture: None,
            no_bubble: !api.shows_pictures(),
            meter: Meter::default(),
            compass: Compass::default(),
            busy: -1e9,
            lines: 0,
            why: Vec::new(),
            refused: false,
            broken: false,
        };
        s.settled();
        s
    }

    pub fn frame(&mut self, api: &Api) {
        if !self.broken && catch_unwind(AssertUnwindSafe(|| self.tick(api))).is_err() {
            self.broken = true;
            compass::close(self.base);
            gore::close(self.base);
            say!("stopped by an error; the game goes on without the mod");
            api.notify("Berserk: stopped by an error, see its log");
        }
    }

    /// The ini says something new.
    fn settled(&mut self) {
        let s = &self.ini.now;
        KEYS[0].store(s.key, Relaxed);
        KEYS[1].store(s.berserk_key, Relaxed);
        for line in &self.ini.wrong {
            say!("ini: not understood: {line}");
        }
        let own: Vec<String> = s.guns.iter().map(|g| format!("{} {}", guns::name_of(g.0), x(g.1))).collect();
        say!(
            "ini: {}, {} {}{}{}; berserk {}{}: a kill +{:.0}%, a headshot +{:.0}% more, a nutshot +{:.0}%, {:.0}% of both again and again with an automatic gun, in a chain ({} s) +{:.0}% more each, up to {:.0}%, {} at most; falls after {} s by {:.0}% to {:.0}% a second, stays {} s at {:?}, gone after {} s; held for {} s at the most, for {} s when somebody is down{}; messages: {:?}",
            if s.enabled { "on" } else { "off" },
            RATES[s.rate].0,
            x(s.times(0)),
            if s.rate == CUSTOM && !own.is_empty() { ", but " } else { "" },
            if s.rate == CUSTOM { own.join(", ") } else { String::new() },
            if s.berserk { "on" } else { "off" },
            if s.hard { ", hard" } else { "" },
            s.kill * 100.0,
            s.head * 100.0,
            s.nuts * 100.0,
            s.again * 100.0,
            s.chain_time,
            s.chain * 100.0,
            s.chain_most * 100.0,
            x(s.most),
            s.fall_after,
            s.fall.0 * 100.0,
            s.fall.1 * 100.0,
            s.step_hold,
            s.steps,
            if s.reset > 0.0 { s.reset.to_string() } else { "no".into() },
            s.hold,
            s.down,
            if s.reloads { ", and while he loads" } else { "" },
            s.messages
        );
    }

    /// How many times as fast this gun is to fire now, with the kills.
    fn times(&self, gun: u32) -> f32 {
        let s = &self.ini.now;
        (s.times(gun) * (1.0 + self.boost.now)).clamp(LEAST, MOST)
    }

    /// Whether the boost is at its maximum, as visible to the player.
    fn full(&self) -> bool {
        self.boost.is_most(&self.ini.now)
    }

    /// Whether the messages are bubbles like the phone's.
    fn on_phone(&self) -> bool {
        self.ini.now.messages == Messages::Phone && !self.no_bubble
    }
    /// A message: `name` is all there is to say, `line` more about it.
    fn say(&mut self, name: String, line: String, (sign, ground): (Sign, u32), at: f64) {
        if self.on_phone() {
            self.write(bubble::Text { name, line, ground, sign }, at);
        } else if self.ini.now.messages != Messages::Off {
            self.message = Some((name, BLUE, at));
        }
    }
    /// Another text: in the bubble that is there, or in a new one.
    fn write(&mut self, text: bubble::Text, at: f64) {
        let since = self.bubble.as_ref().filter(|b| at < b.until).map_or(at, |b| b.since);
        self.bubble = Some(Bubble { text, since, until: at + BUBBLE, screen: (0, 0), place: [0.0; 4] });
    }

    /// The bubble, if there is one.
    fn phone(&mut self, api: &Api, at: f64) {
        let on = self.on_phone();
        let Some(b) = self.bubble.as_mut().filter(|b| on && at < b.until) else {
            self.bubble = None;
            return;
        };
        let Some(screen) = window() else { return };
        // Drawn anew only with another text, or when the window is another size.
        if b.screen != screen {
            let p = bubble::draw(&b.text, screen, &mut bubble::Windows);
            b.screen = screen;
            let (w, h) = (screen.0 as f32, screen.1 as f32);
            b.place = [p.x / w, p.y / h, p.wide as f32 / w, p.high as f32 / h];
            self.picture = api.picture(self.picture, &p);
            say!("message: {} | {} ({} x {} on {} x {}, {:.1} ms)", b.text.name, b.text.line, p.wide, p.high, screen.0, screen.1, self.start.elapsed().as_secs_f64() * 1000.0 - at);
            if self.picture.is_none() {
                self.no_bubble = true;
                say!("error: no picture can be shown: messages in a line instead");
            }
        }
        let Some(id) = self.picture else { return };
        let ([x, y, w, h], (much, below)) = (b.place, bubble::shown(at - b.since, b.until - at));
        api.draw(id, x, y + below / 1078.0, w, h, much);
    }

    /// Whether the boost is in the place of the compass: as long as berserk is on.
    fn has_gauge(&self) -> bool {
        let s = &self.ini.now;
        s.meter && s.berserk && s.enabled && self.rival.is_none() && !self.broken
    }
    fn gauge(&mut self, api: &Api, at: f64) {
        let s = &self.ini.now;
        if !self.has_gauge() || api.no_hud() {
            self.meter.full = 0.0;
            return;
        }
        let Some(screen) = window() else { return };
        let (full, held) = (self.boost.full(s), self.boost.is_held(self.game));
        let blink = meter::blink(self.boost.falls_in(self.game, s).filter(|_| !held));
        let (chain, chain_left) = (self.boost.chain(self.game, s), self.boost.chain_left(self.game, s));
        let times = self.times(self.gun.as_ref().map_or(0, |g| g.hash));
        let m = &mut self.meter;
        let since = (at - std::mem::replace(&mut m.at, at)).clamp(0.0, 1000.0);
        m.full += (full - m.full) * (1.0 - (-since / GOES_IN).exp()) as f32;
        if (m.full - full).abs() < 0.002 {
            m.full = full;
        }
        let gain = m.gain.filter(|_| full > 0.0).map_or(meter::Gain::default(), |(from, since, much, nuts)| meter::Gain { from, bright: meter::bright(at - since, much), nuts });
        let steps: &[f32] = if s.step_hold > 0.0 { &s.steps } else { &[] };
        for (place, rgba) in meter::bar(&meter::Shown { full: m.full, held, gain, blink, steps, at }, screen) {
            api.part(place, rgba);
        }
        let ground = meter::ground(full);
        if m.sign.is_none_or(|(of, was, _)| (of, was) != (screen, ground)) {
            let p = meter::sign(ground, screen);
            let (w, h) = (screen.0 as f32, screen.1 as f32);
            m.sign = Some((screen, ground, [p.x / w, p.y / h, p.wide as f32 / w, p.high as f32 / h]));
            m.picture = api.picture(m.picture, &p);
        }
        if let (Some(id), Some((.., [x, y, w, h]))) = (m.picture, m.sign) {
            api.draw(id, x, y, w, h, 1.0);
        }
        if full > 0.0 {
            let text = if meter::is_most(full) { format!("MAX x{times:.1}") } else { format!("x{times:.1}") };
            for (x, y, edge) in meter::text(screen, 0.0, 0.0) {
                api.middle(&text, x, y, meter::LETTERS, if edge { 0x0000_0090 } else { 0xF7F5_F2FF });
            }
            // The later one of the two.
            let (since, what, rgb) = if self.nuts >= self.head { (at - self.nuts, "NUT SHOT!  RESPECT", meter::PURPLE) } else { (at - self.head, "HEADSHOT!", meter::SCARLET) };
            if since < HIT_TEXT && s.hit_text {
                // It comes a little too large, and fades at the end.
                let much = ((HIT_TEXT - since) / 500.0).min(1.0) as f32;
                let size = meter::SMALL * (1.0 + 0.25 * (1.0 - since / 160.0).max(0.0) as f32);
                for (x, y, edge) in meter::text(screen, 0.0, 1.0) {
                    let rgba = if edge { 0x1400_1EC0 } else { rgb };
                    api.middle(what, x, y, size, rgba & !0xFF | ((rgba & 0xFF) as f32 * much) as u32);
                }
            }
            // It fades as the time for the next kill runs out.
            if chain > 1 {
                let much = 0.25 + 0.75 * (chain_left * 2.0).min(1.0);
                let text = format!("CHAIN {chain}");
                for (x, y, edge) in meter::text(screen, 1.0, 0.0) {
                    let rgba = if edge { 0x0000_0090 } else { 0xFFB4_AAFF };
                    api.middle(&text, x, y, meter::LETTERS, rgba & !0xFF | ((rgba & 0xFF) as f32 * much) as u32);
                }
            }
        }
    }

    /// On-screen output: the required user action, the boost, or a newly selected fire rate.
    fn show(&mut self, api: &Api, at: f64, there: bool) {
        if !there || !api.in_view() {
            return;
        }
        if let Some(what) = self.rival {
            // Displayed for a limited time, and again whenever another fire rate is requested.
            let left = 10_000.0 - (at - *self.warned.get_or_insert(at));
            if left > 0.0 {
                api.toast(what, ROW, RED, (left / FADES) as f32);
            }
            return;
        }
        let line = !self.on_phone() && self.ini.now.messages != Messages::Off;
        self.phone(api, at);
        self.gauge(api, at);
        let boosted = self.boost.now > 0.0 && line;
        if boosted {
            let headshot = at - self.head < HEADSHOT;
            let gun = self.gun.as_ref().map_or(0, |g| g.hash);
            let much = if self.full() { "MAX".into() } else { format!("+{:.0}%", self.boost.now * 100.0) };
            let limbs = if self.gore.is_on() { format!(", dismember +{:.0}%", self.ini.now.tears_off(gun) * 100.0) } else { String::new() };
            let text = format!("{}Berserk {much}: fire rate x{:.1}{limbs}", if headshot { "Headshot! " } else { "" }, self.times(gun));
            let colour = if headshot || self.full() { HOT } else { RED };
            api.toast(&text, ROW, colour, 1.0);
            api.bar(ROW, colour, self.boost.full(&self.ini.now));
        }
        if let Some((text, colour, since)) = &self.message {
            let left = SHOWN - (at - since);
            if left > 0.0 { api.toast(text, ROW + u8::from(boosted), *colour, (left / FADES) as f32) } else { self.message = None }
        }
    }

    fn tick(&mut self, api: &Api) {
        let at = self.start.elapsed().as_secs_f64() * 1000.0;
        let ([mut pressed, mut switched], mut swiped) = (PRESSED.each_ref().map(|p| p.swap(0, Relaxed) as i32), share::swipes());
        // No script runs in the pause menu, and input made there arrives all at once after it is closed.
        if at - std::mem::replace(&mut self.turned, at) > PAUSE {
            (pressed, switched, swiped) = (0, 0, 0);
        }
        if let Some((ms, ..)) = title::clock(&Live, self.base) {
            // Set back, or far ahead: a save was loaded.
            let went = self.clock.replace(ms).map_or(0, |was| ms.wrapping_sub(was) as i32);
            self.game += f64::from(went.clamp(0, 500));
            if !(0..60_000).contains(&went) && self.boost.now > 0.0 {
                say!("berserk is over: another game was loaded");
                self.boost = Boost::default();
            }
        }
        if self.ini.look() {
            self.settled();
        }
        let player = api.player();
        let hash = self.gun.as_ref().map_or(0, |g| g.hash);
        // Two modes, and each switches the other one off.
        let was = (self.ini.now.berserk, self.ini.now.rate);
        if (pressed, swiped) != (0, 0) && self.ini.now.enabled {
            self.ini.choose(pressed.wrapping_add(swiped));
            self.warned = None;
            let s = &self.ini.now;
            let (name, times) = (format!("Fire rate: {}", RATES[s.rate].0), x(s.times(hash)));
            say!("{name} {times} ({}){}", if swiped != 0 { "by a swipe" } else { "by the key" }, if was.0 { "; berserk is off" } else { "" });
            let line = format!("{}{}", if s.rate == NORMAL { "Guns fire as usual".into() } else { format!("Guns fire {times}") }, if was.0 { ", Berserk: Off" } else { "" });
            self.say(name, line, (Sign::Arrows, if self.ini.now.rate == NORMAL { bubble::GREY } else { bubble::BLUE }), at);
        }
        if switched & 1 != 0 && self.ini.now.enabled {
            self.ini.switch();
            let (on, rate) = (self.ini.now.berserk, was.1 != NORMAL);
            let name = format!("Berserk: {}", if on { "On" } else { "Off" });
            say!("{name} (by the key){}", if on && rate { "; the fire rate is the game's own" } else { "" });
            let line = match (on, rate) {
                (true, true) => "Fire rate mode: Off",
                (true, false) => "Kills speed up your guns",
                _ => "Guns fire as usual",
            };
            self.say(name, line.into(), (Sign::Axe, if on { bubble::RED } else { bubble::GREY }), at);
        }
        if !self.ini.now.berserk && self.boost.now > 0.0 {
            self.boost = Boost::default();
        }
        if at - self.looked > 2000.0 {
            self.looked = at;
            let rival = rival::look(api, self.rival);
            let bursts = rival::bursts(api);
            if bursts != self.drive.bursts {
                self.drive.bursts = bursts;
                if let Some(g) = &mut self.gun {
                    g.drive.bursts = bursts;
                }
                say!("SELECTOR {}", bursts.map_or("is gone".into(), |n| format!("is there too, with bursts of {n}")));
            }
            if rival != self.rival {
                (self.rival, self.warned) = (rival, None);
                say!("{}", rival.unwrap_or("nothing in its way any more"));
            }
        }
        let s = &self.ini.now;
        if player.is && s.enabled && s.berserk && s.kill.max(s.head).max(s.nuts) > 0.0 {
            self.kills.bullets = !guns::blows_up(hash);
            let [kills, heads, nuts, downs] = self.kills.frame(api, at, std::mem::take(&mut self.fired), player.drives);
            let nuts = if self.ini.now.nuts > 0.0 { nuts } else { 0 };
            if kills + nuts > 0 {
                let from = self.boost.full(&self.ini.now);
                let automatic = self.kinds.get(&hash).copied().unwrap_or_else(|| guns::kind(hash)).automatic();
                self.boost.add(kills, heads, nuts, automatic, self.game, &self.ini.now);
                // At the most there is nothing more to get: then all of it flashes.
                self.meter.gain = Some((if from > 0.995 { 0.0 } else { from }, at, heads + nuts > 0, nuts > 0));
                if nuts > 0 {
                    self.nuts = at;
                }
                if kills > 0 {
                    self.kill = self.game;
                }
                if heads > 0 && self.ini.now.head > 0.0 {
                    self.head = at;
                }
                say!("berserk +{:.0}%: {kills} killed, {heads} by a headshot, {nuts} hit in the balls{}, {} in a chain; fire rate {}", self.boost.now * 100.0, if automatic { ", with an automatic gun" } else { "" }, self.boost.chain(self.game, &self.ini.now), x(self.times(hash)));
            }
            // Processed after the kills: bringing a target down gives no boost by itself.
            if downs > 0 && self.boost.down(self.game, &self.ini.now) {
                say!("berserk is held for {} s at +{:.0}%: {downs} down, and alive", self.ini.now.down, self.boost.now * 100.0);
            }
        } else {
            // Who dies meanwhile is not to count later.
            self.fired = false;
            self.kills.leave();
        }
        if self.ini.now.reloads && player.loads {
            self.boost.loads(self.game);
        }
        if self.boost.falls(self.game, &self.ini.now) {
            say!("berserk is over, {:.1} s after the last kill; fire rate {}", (self.game - self.kill) / 1000.0, x(self.times(hash)));
        }
        let s = &self.ini.now;
        let most = self.full() && s.enabled && self.rival.is_none() && player.is;
        let gun = self.gun.as_ref().filter(|g| most && g.gone == 0).map(|g| g.hash);
        self.gore.frame(api, self.base, at, gun, gun.map_or(0.0, |g| s.tears_off(g)));
        self.compass.frame(self.base, player.is && self.has_gauge() && window().is_some(), at);
        self.show(api, at, player.is);
        let now = self.gun.as_ref().map_or(1.0, |g| self.times(g.hash));
        share::tell(hash, if self.ini.now.enabled && self.rival.is_none() { now } else { 1.0 });
        self.shoot(at, &player);
    }

    fn shoot(&mut self, at: f64, player: &Player) {
        let Some((ms, number, game)) = title::clock(&Live, self.base) else { return };
        let Some((then, nth)) = self.last.replace((ms, number)).filter(|l| l.1 != number) else { return };
        let real = (at - std::mem::replace(&mut self.at, at)) as f32 / 1000.0;
        // Set back (a save is loaded): no time, and not 49 days.
        let clock = (ms.wrapping_sub(then) as i32).max(0) as f32 / 1000.0;
        let dt = real.min(0.1).max(clock);
        // Some guns fire before the control counts as pressed; it is 0 up to where the gun in hand
        // fires. In a car R2 is the gas.
        let held = (player.attack || player.far > 0.0) && !player.drives;
        let pulled = !std::mem::replace(&mut self.held, held) && held;

        // Looked up in every frame: nothing is written to a gun that is not currently in the player's hand.
        let (gun, hash, s) = match title::in_hand(&Live, self.base).map(|(gun, hash)| (gun, hash, title::state(&Live, gun).map_err(|e| (hash, e)))) {
            Ok((gun, hash, Ok(s))) => (gun, hash, s),
            Ok((_, _, Err((hash, why)))) => return self.away(hash, why),
            Err(why) => return self.away(0, why),
        };
        if s.fits() || !self.gaps.contains_key(&hash) && s.may_fit(hash) {
            self.gaps.insert(hash, s.gap);
        }
        let Some(&gap) = self.gaps.get(&hash) else { return self.away(hash, "it has no time between two shots") };
        let another = self.gun.as_ref().is_none_or(|g| (g.at_memory, g.hash) != (gun, hash));
        if another {
            self.drop_it();
            say!("in hand: {}, {:.1} ms between two shots", guns::name_of(hash), gap * 1000.0);
            self.gun = Some(Gun { at_memory: gun, hash, last: None, drive: self.drive.anew(), tally: Tally::default(), with: None, slow: false, gone: 0 });
            self.busy = at;
        }
        let times = (self.ini.now.enabled && self.rival.is_none()).then(|| self.times(hash));
        let Some(g) = &mut self.gun else { return };
        g.gone = 0;
        let kind = self.kinds.entry(hash).or_insert_with(|| guns::kind(hash));
        let was = *kind;
        let word = g.last.replace(s.last).filter(|&l| l != s.last && ms.wrapping_sub(s.last) < 2000).map(|_| s.last);
        let (now, write) = g.drive.frame(kind, times, &Frame { times: s.times, gap, dt, real, game, held, loads: player.loads, clock: ms, word, frames: number.wrapping_sub(nth) });
        // Written at once, and only where that still is the timer of this gun: whatever else there is to
        // do comes after it.
        if let Some(to) = write
            && !(title::leads(&Live, gun, &s) && put(s.wait, to))
            && !std::mem::replace(&mut self.refused, true)
        {
            say!("error: the timer of {} cannot be written to", guns::name_of(hash));
        }
        if (kind.single(), kind.automatic()) != (was.single(), was.automatic()) {
            say!("{} fires {}", guns::name_of(hash), if kind.single() { "once per pull" } else { "as long as the trigger is held" });
        }
        if g.drive.below() != self.drive.below() {
            self.drive = g.drive.anew();
            say!("a wait below nothing is {}kept by the game", if self.drive.below() == Some(true) { "" } else { "NOT " });
        }
        self.fired |= word.is_some();
        let cycle = f64::from((gap + guns::stroke(hash)) / times.unwrap_or(1.0)) * 1000.0;
        g.tally.frame(at, pulled, word.map(|w| (w, cycle)));
        if word.is_some() {
            let now = times.unwrap_or(1.0);
            g.with = Some(g.with.map_or((now, now), |(a, b)| (a.min(now), b.max(now))));
            g.slow |= clock < real * 0.6;
        }
        if held || word.is_some() || now == At::Shot || player.loads {
            self.busy = at;
        }
        let over = g.tally.idle(at) > OVER.max(cycle * 2.5);
        if cfg!(feature = "frames") && at - self.busy < AFTER && self.lines < LINES {
            self.lines += 1;
            let many = if number.wrapping_sub(nth) == 1 { String::new() } else { format!(" ({} frames)", number.wrapping_sub(nth)) };
            let [a, b, c] = s.times.map(|t| t * 1000.0);
            let wrote = write.map_or(String::new(), |to| format!(" > {:.2}", to * 1000.0));
            say!(
                "F {:.1}{many} g {:.1} | {} | {} {:.2} | {a:.2} {b:.2} {c:.2}{wrote} | {now:?} | {ms} {}{} | {:.1} {:.1} |{}{}",
                real * 1000.0,
                game * 1000.0,
                times.map_or("off".into(), x),
                u8::from(player.attack),
                player.far,
                s.last,
                if word.is_some() { " S" } else { "" },
                s.rate,
                s.gap * 1000.0,
                if player.loads { " R" } else { "" },
                if player.drives { " V" } else { "" }
            );
        }
        if over {
            self.tell();
        }
    }

    /// What was fired up to now.
    fn tell(&mut self) {
        let Some(g) = &mut self.gun else { return };
        let (with, slow) = (g.with.take(), std::mem::take(&mut g.slow));
        // One shot has no rate.
        let Some(t) = g.tally.end().filter(|t| t.shots > 1) else { return };
        let as_fast = match with {
            _ if !self.ini.now.enabled || self.rival.is_some() => "Berserk off".to_owned(),
            Some((a, b)) if a != b => format!("{} to {}", x(a), x(b)),
            Some((a, _)) => x(a),
            None => String::new(),
        };
        let pulls = if t.held { String::new() } else { format!(" from {} of {} pulls", t.fired, t.pulls) };
        let most = if t.fps > 0.0 && t.right > t.fps { ", more than one a frame is not possible" } else { "" };
        let slow = if slow { ", some of it in slow motion, where that is not right" } else { "" };
        say!("{}, {as_fast}: {} shots{pulls}, {:.1} a second at {:.0} FPS, right would be {:.1}{}{most}{slow}", guns::name_of(g.hash), t.shots, t.rate, t.fps, t.right, if t.held { "" } else { " at most" });
        if cfg!(feature = "frames") {
            let gaps: Vec<String> = t.gaps.iter().take(80).map(i32::to_string).collect();
            say!("  ms from shot to shot (- a new pull): {}; seen by the timer only {}, by the gun only {}", gaps.join(" "), g.drive.wrong, g.drive.missed);
        }
    }

    fn drop_it(&mut self) {
        self.tell();
        if let Some(g) = self.gun.take() {
            self.drive = g.drive.anew();
        }
    }

    /// No gun that fires is in the player's hand.
    fn away(&mut self, hash: u32, why: &'static str) {
        if let Some(g) = &mut self.gun {
            g.gone += 1;
            if g.gone < GONE {
                return;
            }
        }
        self.drop_it();
        if self.why.len() < 60 && !self.why.contains(&(hash, why)) {
            self.why.push((hash, why));
            say!("no gun: {}{why}", if hash == 0 { String::new() } else { format!("{}: ", guns::name_of(hash)) });
        }
    }
}
