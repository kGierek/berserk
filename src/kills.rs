//! Detects the peds killed by the player. The game does not report kills, so every ped that the player aims at
//! (as in Enhanced Triggers, GPL-3.0), or that is near the player while the player shoots or drives, is checked
//! periodically until it is dead; then the game is queried for who damaged it. Only read-only natives are
//! used, and each may be missing: its data is then omitted. The game's own count supplements this (`count`).

use crate::count::Seen;
use crate::guns;

/// An entity is two cells.
pub type Ped = [u64; 2];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum State {
    Up,
    /// The ped can no longer fight but is alive: not a kill yet.
    Down,
    Dead,
}

/// What the game says of a dead one; None: it cannot be asked.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Verdict {
    pub human: Option<bool>,
    /// Whether the player damaged the ped at any time; whether the player was the last to do so.
    pub hurt: Option<bool>,
    pub last: Option<bool>,
    /// Who killed the ped, and the cause of death (a weapon hash).
    pub by: Option<By>,
    pub cause: Option<u32>,
    /// By a headshot, as the game says; and the bone that was hit last (the hash of its name).
    pub head: Option<bool>,
    pub bone: Option<u32>,
    /// How far from the player (m).
    pub far: Option<f32>,
}
/// "SKEL_Head".
const HEAD: u32 = 0x34C5_3E77;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum By {
    Player,
    HisCar,
    Another,
    Nobody,
}

impl Verdict {
    /// Attribution of the kill to the player: the player damaged the ped, or the game reports even more than that.
    /// The first is sufficient, as a ped that bleeds to death or is then killed by someone else also counts.
    fn his(&self) -> Option<&'static str> {
        if self.hurt == Some(true) {
            Some("he hurt him")
        } else if self.last == Some(true) {
            Some("he hurt him last")
        } else {
            match self.by {
                Some(By::Player) => Some("died by him"),
                Some(By::HisCar) => Some("died by his car"),
                _ => None,
            }
        }
    }
    /// Bullets only: the game also registers explosions and vehicles as head hits. `aimed`: a shot by the player
    /// passed near the head; this must suffice if the game gives no cause of death, as when the ped bled to death.
    fn headshot(&self, aimed: bool) -> bool {
        let bullet = match self.cause {
            None => true,
            Some(0) => self.head == Some(true) || aimed,
            Some(gun) => guns::known(gun) && !guns::blows_up(gun),
        };
        bullet && self.by != Some(By::HisCar) && (self.head == Some(true) || self.bone == Some(HEAD))
    }
    /// The game says that the end of it was somebody else's doing.
    fn finished_by_another(&self) -> bool {
        match self.by {
            Some(By::Another) => true,
            Some(By::Player | By::HisCar) => false,
            _ => self.last == Some(false),
        }
    }
}

/// The game, or a made-up one in the tests.
pub trait World {
    /// The peds the player aims at (or the front-seat occupants of the vehicle the player aims at).
    fn aimed(&self) -> Vec<Ped>;
    /// The peds around the player, nearest first as far as the game returns them in that order.
    fn near(&self) -> Vec<Ped>;
    /// None: the ped no longer exists.
    fn state(&self, who: Ped) -> Option<State>;
    fn verdict(&self, who: Ped) -> Verdict;
    fn hurt(&self, who: Ped) -> Option<bool>;
    /// A man, and no woman.
    fn male(&self, _who: Ped) -> Option<bool> {
        None
    }
    /// The player's line of aim: its origin and its direction (a vector of 1 m).
    fn line(&self) -> Option<Line> {
        None
    }
    fn body(&self, _who: Ped) -> Option<Body> {
        None
    }
}

pub type Line = [[f32; 3]; 2];
/// Position of a ped, of its groin (the point between the legs), and of its head (m).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub middle: [f32; 3],
    pub balls: [f32; 3],
    pub head: Option<[f32; 3]>,
    /// The facing direction, and the direction from the hips to the chest (a vector of 1 m each).
    pub front: [f32; 3],
    pub up: [f32; 3],
}
/// Maximum distance of the line from the groin for a hit, and from the ped to be relevant to it at all (m).
const BALLS: f32 = 0.1;
const HEADED: f32 = 0.25;
/// And from the front: no more than 60 degrees to a side (the cosine of that).
const FRONT: f32 = 0.5;
/// From behind and from below there is only the gap between the legs, under the backside. Its middle is so much lower
/// than that place and further back; half as wide and half as high as that (m).
const GAP: [f32; 2] = [0.06, 0.05];
const WIDE: f32 = 0.06;
const HIGH: f32 = 0.07;
/// The backside: so far behind the gap, and it ends so much above the middle of it (m).
const BEHIND: f32 = 0.12;
const UNDER: f32 = 0.05;
/// Between the legs is no way through from the side: at most so much of the shot's way (23 degrees); and from below is
/// 30 degrees and more.
const ASIDE: f32 = 0.4;
const BELOW: f32 = 0.5;
const BODY: f32 = 1.0;
/// Maximum time (ms) after such a shot for the game to report damage to the ped; otherwise the shot missed.
const HURTS: f64 = 500.0;

struct Watched {
    who: Ped,
    /// When the ped was last aimed at or nearby (ms), and which of the two ever applied.
    at: f64,
    aimed: bool,
    near: bool,
    was: State,
    /// Since when the ped has been down, and whether the player caused it.
    down: Option<(f64, Option<bool>)>,
    /// That was told.
    told: bool,
    /// How many times the ped was found dead without the game attributing it to the player: it may do so late.
    dead: u8,
    /// The ped is no longer nearby: it is checked once more, as it may have died just then.
    left: bool,
    /// Time of a shot between the legs (ms) while it is unknown whether it damaged the ped; and whether it did.
    nuts: Option<f64>,
    nutted: bool,
    /// A shot passed near the ped's head.
    headed: bool,
}

/// For how long one is looked at after that (ms): a bullet and a burning car take their time. One who is down
/// may still bleed to death.
const LATELY: f64 = 3000.0;
const DOWN: f64 = 10_000.0;
/// So long after somebody is down it is asked whether that was the player (ms).
const LATE: f64 = 300.0;
/// Peds around the player are added to the tracked ones for this long after a shot, or while the player drives.
const SHOOTS: f64 = 6000.0;
/// Check intervals (ms): the peds aimed at, the peds nearby, the state of all tracked peds.
const AIM: f64 = 50.0;
const NEAR: f64 = 150.0;
const LOOK: f64 = 100.0;
/// How many times the game is queried for the killer if it does not name the player.
const AGAIN: u8 = 3;
/// Maximum number of tracked peds, and maximum number of those taken from around the player.
const MOST: usize = 32;
pub const NEAREST: usize = 24;
/// So long after another character came, or a save (ms).
const QUIET: f64 = 5000.0;
/// So many lines are written at most.
const LINES: u32 = if cfg!(feature = "frames") { 5000 } else { 300 };

pub struct Kills {
    all: Vec<Watched>,
    me: Ped,
    shot: f64,
    aim: f64,
    near: f64,
    look: f64,
    /// The player fires bullets, not explosive projectiles.
    pub bullets: bool,
    /// The player's line of aim in the previous frame.
    line: Option<Line>,
    /// Nobody is asked about before that (ms).
    from: f64,
    count: u32,
    lines: u32,
    /// Until then the statistic may be another save's (ms).
    #[cfg(windows)]
    loaded: f64,
    #[cfg(windows)]
    statistic: crate::count::Statistic,
    #[cfg(windows)]
    both: crate::count::Count,
}

impl Default for Kills {
    fn default() -> Self {
        Self {
            all: Vec::new(),
            me: [0; 2],
            shot: f64::MIN,
            aim: f64::MIN,
            near: f64::MIN,
            look: f64::MIN,
            bullets: true,
            line: None,
            from: f64::MIN,
            count: 0,
            lines: 0,
            #[cfg(windows)]
            loaded: f64::MIN,
            #[cfg(windows)]
            statistic: Default::default(),
            #[cfg(windows)]
            both: Default::default(),
        }
    }
}

impl Kills {
    /// How many it were since the mod came, as far as they were seen.
    pub fn count(&self) -> u32 {
        self.count
    }

    fn add(&mut self, who: Ped, at: f64, aimed: bool, w: &impl World) {
        if let Some(one) = self.all.iter_mut().find(|o| o.who == who) {
            (one.at, one.aimed, one.near, one.left) = (at, one.aimed | aimed, one.near | !aimed, false);
            return;
        }
        // A body that lay there before is no kill.
        let Some(was) = w.state(who).filter(|&s| s != State::Dead) else { return };
        if self.all.len() >= MOST {
            // Peds that are only nearby are evicted first, then the one not seen for the longest time; and another ped
            // that is only nearby evicts none.
            if !aimed {
                return;
            }
            let out = (0..self.all.len()).min_by(|&a, &b| {
                let of = |i: usize| (self.all[i].aimed || self.all[i].down.is_some(), self.all[i].at);
                of(a).partial_cmp(&of(b)).unwrap_or(std::cmp::Ordering::Equal)
            });
            self.all.swap_remove(out.unwrap_or(0));
        }
        let down = (was == State::Down).then(|| (at, w.hurt(who)));
        self.all.push(Watched { who, at, aimed, near: !aimed, was, down, told: true, dead: 0, left: false, nuts: None, nutted: false, headed: false });
    }

    /// After a character switch, or when a save is loaded: no ped is the same as before, and for a while the game
    /// removes peds and places others.
    pub fn begin(&mut self, at: f64) {
        self.all.clear();
        self.from = at + QUIET;
    }

    /// One frame: `at` in ms; `shot`: the player fires in it. Returns the player's kills as far as known now.
    pub fn step(&mut self, me: Ped, at: f64, shot: bool, drives: bool, w: &impl World, say: &mut impl FnMut(String)) -> Seen {
        let mut seen = Seen::default();
        if std::mem::replace(&mut self.me, me) != me {
            self.begin(at);
        }
        if shot {
            self.shot = at;
        }
        if at < self.from {
            return seen;
        }
        // On a shot, the ped being fired at is looked up immediately.
        if shot || at - self.aim >= AIM {
            self.aim = at;
            for who in w.aimed() {
                self.add(who, at, true, w);
            }
        }
        if (drives || at - self.shot < SHOOTS) && at - self.near >= NEAR {
            self.near = at;
            // Who is not near any more is soon taken away by the game, and is no longer to be asked about.
            self.all.iter_mut().for_each(|one| one.left = !one.aimed && one.down.is_none() && one.dead == 0);
            for who in w.near().into_iter().filter(|&who| who != me).take(NEAREST) {
                self.add(who, at, false, w);
            }
        }
        // The shot may have been fired in the previous frame; the player then already aims elsewhere.
        let now = if self.all.is_empty() { None } else { w.line() };
        let before = std::mem::replace(&mut self.line, now);
        if shot && self.bullets {
            self.hits(at, [before, now], w, say);
        }
        if at - self.look < LOOK {
            return seen;
        }
        self.look = at;
        let mut all = std::mem::take(&mut self.all);
        all.retain_mut(|one| {
            // Gone is not dead: the game takes away who is far off.
            let Some(now) = w.state(one.who) else { return false };
            // Regardless of what happens to the ped afterwards; once per ped.
            if let Some(hit) = one.nuts {
                if w.male(one.who) == Some(false) {
                    // Nothing there.
                    (one.nuts, one.nutted) = (None, true);
                } else if w.hurt(one.who) == Some(true) && w.verdict(one.who).human != Some(false) {
                    (one.nuts, one.nutted) = (None, true);
                    seen.nuts += 1;
                    self.note(say, || "NUTSHOT".into());
                } else if at - hit > HURTS {
                    one.nuts = None;
                    self.note(say, || "no nutshot: it did not hurt him".into());
                }
            }
            let was = std::mem::replace(&mut one.was, now);
            match now {
                State::Up => one.down = None,
                State::Down if was == State::Up => (one.down, one.told) = (Some((at, w.hurt(one.who))), false),
                _ => {}
            }
            if now != State::Dead {
                // The game may report late that it was the player.
                if let Some((since, by)) = one.down.filter(|_| !one.told) {
                    let his = by == Some(true) || w.hurt(one.who) == Some(true);
                    if !his && at - since < LATE {
                        return true;
                    }
                    (one.down, one.told) = (Some((since, by.map(|_| his))), true);
                    seen.downs += u32::from(his && w.verdict(one.who).human != Some(false));
                    self.note(say, || format!("{}: down, and lives ({})", from(one), answer("hurt by him", one.down.and_then(|d| d.1))));
                }
                return !one.left && at - one.at < if one.down.is_some() { DOWN } else { LATELY };
            }
            let v = w.verdict(one.who);
            let his = v.his();
            one.dead += 1;
            if his.is_none() && one.dead < AGAIN {
                return true;
            }
            let counts = his.filter(|_| v.human != Some(false));
            if counts.is_some() {
                self.count += 1;
                seen.dead += 1;
                seen.heads += u32::from(v.headshot(one.headed) && !v.finished_by_another());
            } else if his.is_some() {
                seen.beasts += 1;
            }
            let (shot, n) = (self.shot, self.count);
            self.note(say, || line(one, &v, counts, n, at, shot));
            false
        });
        // `note` and `add` do not touch it meanwhile.
        self.all = all;
        seen
    }

    /// Determines which peds the player fired at, and whether the shot went between the legs.
    fn hits(&mut self, at: f64, lines: [Option<Line>; 2], w: &impl World, say: &mut impl FnMut(String)) {
        let off = |p: [f32; 3]| lines.iter().flatten().filter_map(|l| past(l, p)).min_by(f32::total_cmp);
        let mut told: Option<(f32, Body, bool)> = None;
        for one in self.all.iter_mut().filter(|one| one.was != State::Dead) {
            let Some(body) = w.body(one.who) else { continue };
            let Some(far) = off(body.balls).filter(|_| off(body.middle).is_some_and(|far| far < BODY)) else { continue };
            let hit = lines.iter().flatten().any(|l| struck(l, &body));
            if hit && !one.nutted {
                one.nuts = Some(at);
            }
            one.headed |= body.head.and_then(off).is_some_and(|far| far < HEADED);
            if told.is_none_or(|(least, ..)| far < least) {
                told = Some((far, body, hit));
            }
        }
        if let Some((far, body, hit)) = told.filter(|t| t.2 || cfg!(feature = "frames")) {
            let head = body.head.and_then(off).map_or_else(String::new, |far| format!(", {far:.2} m past the head"));
            let from = lines.iter().flatten().last().map_or_else(String::new, |l| {
                let ([aside, high], faces) = (gap(l, &body), -dot(l[1], body.front));
                format!(", {:.0} degrees from his front, {aside:.2} m beside and {high:+.2} m above the gap", faces.clamp(-1.0, 1.0).acos().to_degrees())
            });
            self.note(say, || format!("a shot {far:.2} m past the balls{from}{}{head}", if hit { ": a hit" } else { "" }));
        }
    }

    fn note(&mut self, say: &mut impl FnMut(String), text: impl FnOnce() -> String) {
        if self.lines < LINES {
            self.lines += 1;
            say(text());
            if self.lines == LINES {
                say("enough of them written down: from here on they are only counted".into());
            }
        }
    }
}

/// Which way a camera looks that is turned so (radians): up and down, to the side it leans, and around.
fn ahead([up, _, around]: [f32; 3]) -> [f32; 3] {
    [-around.sin() * up.cos(), around.cos() * up.cos(), up.sin()]
}
/// Distance at which the line passes a point; None if the point is behind the player.
fn past([from, ahead]: &Line, p: [f32; 3]) -> Option<f32> {
    let to: [f32; 3] = std::array::from_fn(|i| p[i] - from[i]);
    let along: f32 = (0..3).map(|i| to[i] * ahead[i]).sum();
    (along > 0.0).then(|| apart(to, ahead.map(|x| x * along)))
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
/// Point on the line nearest to the middle of the gap between the ped's legs, relative to that middle.
fn nearest([from, ahead]: &Line, body: &Body) -> [f32; 3] {
    let gap: [f32; 3] = std::array::from_fn(|i| from[i] - (body.balls[i] - body.up[i] * GAP[0] - body.front[i] * GAP[1]));
    let along = dot(gap, *ahead);
    std::array::from_fn(|i| gap[i] - ahead[i] * along)
}
/// How far beside the middle of the gap it passes, and how far above it.
fn gap(line: &Line, body: &Body) -> [f32; 2] {
    let near = nearest(line, body);
    let high = dot(near, body.up);
    [(dot(near, near) - high.powi(2) - dot(near, body.front).powi(2)).max(0.0).sqrt(), high]
}
/// Whether a shot along the line hits the ped between the legs. From the front nothing is in the way.
/// From behind it must pass below the buttocks, and from below between the legs.
fn struck(line: &Line, body: &Body) -> bool {
    let ahead = line[1];
    if past(line, body.balls).is_none() {
        return false;
    }
    let (back, rises) = (dot(ahead, body.front), dot(ahead, body.up));
    if -back > FRONT {
        return past(line, body.balls).is_some_and(|far| far < BALLS);
    }
    let near = nearest(line, body);
    let ([aside, high], ahead_or_back) = (gap(line, body), dot(near, body.front));
    if aside > WIDE || high.hypot(ahead_or_back) > HIGH || (1.0 - back.powi(2) - rises.powi(2)).max(0.0).sqrt() > ASIDE {
        return false;
    }
    // Height of the line at the position of the buttocks.
    rises > BELOW || back > 0.1 && high + (-BEHIND - ahead_or_back) / back * rises < UNDER
}
fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}
/// Midpoint between the tops of the legs, offset slightly away from the chest and to the front; and the facing
/// and up directions. None: the points are invalid, as the game returns something else for an unknown bone.
fn balls(chest: [f32; 3], left: [f32; 3], right: [f32; 3]) -> Option<[[f32; 3]; 3]> {
    let hips: [f32; 3] = std::array::from_fn(|i| (left[i] + right[i]) / 2.0);
    let long = apart(hips, chest);
    ((0.08..0.45).contains(&apart(left, right)) && (0.12..0.7).contains(&long)).then(|| {
        let (up, side): ([f32; 3], [f32; 3]) = (std::array::from_fn(|i| chest[i] - hips[i]), std::array::from_fn(|i| right[i] - left[i]));
        let front: [f32; 3] = std::array::from_fn(|i| up[(i + 1) % 3] * side[(i + 2) % 3] - up[(i + 2) % 3] * side[(i + 1) % 3]);
        let front = front.map(|x| x / apart(front, [0.0; 3]).max(1e-6));
        let up = up.map(|x| x / long);
        [std::array::from_fn(|i| hips[i] - up[i] * 0.06 + front[i] * 0.08), front, up]
    })
}

fn from(one: &Watched) -> &'static str {
    match (one.aimed, one.near) {
        (true, true) => "aimed at, near",
        (true, false) => "aimed at",
        _ => "near",
    }
}
fn answer(what: &str, yes: Option<bool>) -> String {
    format!("{what}: {}", yes.map_or("?", |y| if y { "yes" } else { "no" }))
}

/// Everything the game reported, so that the rule can be corrected. `n`: the ped's number if it counts.
fn line(one: &Watched, v: &Verdict, counts: Option<&str>, n: u32, at: f64, shot: f64) -> String {
    let head = match counts {
        Some(why) => format!(
            "KILL {n}{}: {why}{}",
            if v.headshot(one.headed) { ", HEADSHOT" } else { "" },
            if v.finished_by_another() { ", though another finished him" } else { "" }
        ),
        None if v.his().is_some() => "a death that does not count: no human".to_owned(),
        None => "a death that does not count: not by him".to_owned(),
    };
    let by = match v.by {
        None => "?",
        Some(By::Player) => "him",
        Some(By::HisCar) => "his car",
        Some(By::Another) => "another",
        Some(By::Nobody) => "nobody",
    };
    let cause = v.cause.map_or_else(|| "?".to_owned(), |c| if c == 0 { "0".to_owned() } else { crate::guns::name_of(c) });
    let down = one.down.map_or_else(|| "not down before".to_owned(), |(since, by)| format!("down for {:.1} s before ({})", (at - since) / 1000.0, answer("by him", by)));
    let after = if shot == f64::MIN { "no shot of his yet".to_owned() } else { format!("{:.0} ms after his last shot", at - shot) };
    format!(
        "{head} | {} | {}, {}, died by: {by}, of: {cause}, {}, {}, last hit: {} | {}, {after}, {down}",
        from(one),
        answer("hurt by him", v.hurt),
        answer("hurt last by him", v.last),
        answer("human", v.human),
        answer("headshot", v.head),
        v.bone.map_or_else(|| "?".to_owned(), |b| if b == HEAD { "the head".to_owned() } else { format!("{b:08x}") }),
        v.far.map_or_else(|| "? m".to_owned(), |m| format!("{m:.0} m")),
    )
}

#[cfg(windows)]
mod natives {
    use super::*;
    use crate::mem::{Live, Memory, pointer, u64_in};
    use crate::vh::Api;

    pub const PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;
    /// (player 0, output location) -> whether there is one: the target of free aiming, and the target held by the
    /// aim assist. Kerosene queries both, as one is empty while the other is not.
    const AIMED_AT: [u64; 2] = [0xF47C_F152_597E_83EE, 0x6637_598F_5199_C222];
    const EXISTS: u64 = 0xD1F0_E988_2BD4_2914;
    const IS_PED: u64 = 0xD225_B15A_307E_896E;
    const IS_VEHICLE: u64 = 0xA033_13B3_3C26_950B;
    /// (vehicle, seat; -1 the driver's) -> who sits there.
    const IN_SEAT: u64 = 0x8F49_AC99_44BF_22DD;
    /// (ped, where to put it, -1): puts there where a list of the game is (Kerosene's find, MIT): how many at
    /// +0x10, and from +0x28 on two cells for each. About 16 people.
    const NEARBY: u64 = 0x8173_B594_DC07_0A03;
    /// Not the game's IS_PED_DEAD_OR_DYING and its like: asked often, they hung it (Kerosene's notes).
    const IS_DEAD: u64 = 0x18AF_B445_82A4_E077;
    const INCAPACITATED: u64 = 0x2BFD_D4D2_0167_4F42;
    /// (whom, by whom, vehicles too, no reset).
    const HURT_BY: u64 = 0xEEBC_5379_8491_8413;
    /// (whom, by whom, with its vehicle, with its mount).
    const LAST_HURT_BY: u64 = 0x0053_6222_C13D_725E;
    const SOURCE_OF_DEATH: u64 = 0x147B_8D73_6C37_49B2;
    const CAUSE_OF_DEATH: u64 = 0x4D2D_23A6_E900_1BD5;
    const IS_HUMAN: u64 = 0x566D_8862_467F_F9E2;
    /// The game's code reads a bit of the person for it, and says no if there is nobody.
    const IS_MALE: u64 = 0x8B77_45B9_9260_A055;
    const BY_HEADSHOT: u64 = 0xCA87_839B_F905_6B37;
    /// (who, where to put the hash of the bone's name).
    const LAST_BONE: u64 = 0x4261_5B63_28A6_9F09;
    /// A ped killed by the player often has a little health left, and the game does not report it as dead yet
    /// (found by Kerosene). Does not apply if that is its maximum health, e.g. an animal. (ped), (ped, false).
    const HEALTH: u64 = 0x158C_3F08_7DC9_7878;
    const MOST_HEALTH: u64 = 0x92E8_F3C3_EA28_A89F;
    const LEFT: i32 = 20;
    /// (0): a save is being loaded.
    const LOADS: u64 = 0x6F9A_64F3_8E2B_40A7;
    /// (ped, no).
    const VEHICLE_OF: u64 = 0xE5D1_5782_9F6B_52FE;
    const COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
    /// Where the camera is; and (2) how it is turned (radians).
    const CAMERA: u64 = 0xF467_A691_A6AC_DFDF;
    const TURNED: u64 = 0xA7D6_A859_FDAD_2D4A;
    /// (who, the hash of the bone's name, and so far from it) -> where it is.
    const BONE: u64 = 0xBF17_94B1_E83F_8039;
    /// "SKEL_Spine3", and where the legs begin: "SKEL_L_Thigh" and "SKEL_R_Thigh".
    const CHEST: u64 = 0x2B3F_A955;
    const LEGS: [u64; 2] = [0x3314_F242, 0x364E_7F26];

    /// Where the game puts something.
    #[repr(align(16))]
    pub struct Put(pub [u64; 4]);

    pub struct Natives<'a> {
        pub api: &'a Api,
        pub me: Ped,
    }

    impl Natives<'_> {
        /// None where it cannot be asked.
        fn yes(&self, id: u64, cells: &[u64]) -> Option<bool> {
            self.api.has(id).then(|| self.api.ask(id, cells)[0] & 0xFF != 0)
        }
        fn by_him(&self, id: u64, who: Ped) -> Option<bool> {
            self.yes(id, &[who[0], who[1], self.me[0], self.me[1], 1, 0])
        }
        fn nothing_left(&self, who: Ped) -> bool {
            let some = |id: u64, cells: &[u64]| self.api.has(id).then(|| self.api.ask(id, cells)[0] as i32);
            some(HEALTH, &who).is_some_and(|h| h <= LEFT) && some(MOST_HEALTH, &[who[0], who[1], 0]).is_some_and(|h| h > LEFT * 3)
        }
        fn bone(&self, who: Ped, bone: u64) -> Option<[f32; 3]> {
            self.api.has(BONE).then(|| self.api.ask(BONE, &[who[0], who[1], bone, 0, 0])).map(|[a, b]| [a as u32, (a >> 32) as u32, b as u32].map(f32::from_bits))
        }
        fn at(&self, who: Ped) -> Option<[f32; 3]> {
            self.api.has(COORDS).then(|| self.api.ask(COORDS, &[who[0], who[1], 1])).map(|[a, b]| [a as u32, (a >> 32) as u32, b as u32].map(f32::from_bits))
        }
    }

    impl World for Natives<'_> {
        fn aimed(&self) -> Vec<Ped> {
            let mut aimed: Vec<Ped> = Vec::new();
            for id in AIMED_AT {
                let mut put = Put([0; 4]);
                let to = &raw mut put.0;
                if self.yes(id, &[0, to as u64]) != Some(true) {
                    continue;
                }
                // SAFETY: our own, just above; written by the game.
                let [a, b, ..] = unsafe { to.read_volatile() };
                let who = [a, b];
                if who == [0; 2] || who == self.me || aimed.contains(&who) || self.yes(EXISTS, &who) == Some(false) {
                    continue;
                }
                if self.yes(IS_PED, &who) != Some(false) {
                    aimed.push(who);
                } else if self.yes(IS_VEHICLE, &who) == Some(true) && self.api.has(IN_SEAT) {
                    // At a vehicle: who sits in front in it.
                    for seat in [-1i32, 0] {
                        let who = self.api.ask(IN_SEAT, &[a, b, u64::from(seat as u32)]);
                        if who != [0; 2] && who != self.me {
                            aimed.push(who);
                        }
                    }
                }
            }
            aimed
        }

        fn near(&self) -> Vec<Ped> {
            if !self.api.has(NEARBY) {
                return Vec::new();
            }
            let mut put = Put([0; 4]);
            let to = &raw mut put.0;
            self.api.ask(NEARBY, &[self.me[0], self.me[1], to as u64, u64::from(-1i32 as u32)]);
            // SAFETY: as above.
            let list = unsafe { to.read_volatile() }[0];
            // Read as everything else is: where nothing is, there is nobody.
            let Some(n) = Some(list).filter(|&p| pointer(p)).and_then(|p| Live.u64(p + 0x10)).filter(|n| (1..=512).contains(n)) else { return Vec::new() };
            let all = Live.bytes(list + 0x28, (n as usize).min(NEAREST + 1) * 16);
            all.chunks_exact(16).filter_map(|c| Some([u64_in(c, 0)?, u64_in(c, 8)?])).filter(|who| *who != [0; 2]).collect()
        }

        fn state(&self, who: Ped) -> Option<State> {
            let dead = self.yes(IS_DEAD, &who) == Some(true);
            if dead || self.nothing_left(who) {
                // One who is gone may be called dead.
                return (self.yes(EXISTS, &who) != Some(false)).then_some(if dead { State::Dead } else { State::Down });
            }
            Some(if self.yes(INCAPACITATED, &who) == Some(true) { State::Down } else { State::Up })
        }

        fn hurt(&self, who: Ped) -> Option<bool> {
            self.by_him(HURT_BY, who)
        }

        fn male(&self, who: Ped) -> Option<bool> {
            self.yes(IS_MALE, &who)
        }

        fn line(&self) -> Option<Line> {
            if !self.api.has(CAMERA) || !self.api.has(TURNED) {
                return None;
            }
            let three = |[a, b]: [u64; 2]| [a as u32, (a >> 32) as u32, b as u32].map(f32::from_bits);
            let (from, turned) = (three(self.api.ask(CAMERA, &[])), three(self.api.ask(TURNED, &[2])));
            let line = [from, ahead(turned)];
            line.iter().flatten().all(|x| x.is_finite()).then_some(line)
        }

        fn body(&self, who: Ped) -> Option<Body> {
            let middle = self.at(who)?;
            let bones = self.bone(who, CHEST).zip(self.bone(who, LEGS[0])).zip(self.bone(who, LEGS[1]));
            let [balls, front, up] = bones.and_then(|((chest, left), right)| balls(chest, left, right)).filter(|&[b, ..]| apart(b, middle) < 1.5)?;
            let head = self.bone(who, u64::from(HEAD)).filter(|&h| apart(h, middle) < 1.5);
            Some(Body { middle, balls, head, front, up })
        }

        fn verdict(&self, who: Ped) -> Verdict {
            let by = self.api.has(SOURCE_OF_DEATH).then(|| self.api.ask(SOURCE_OF_DEATH, &who)).map(|by| {
                if by == self.me {
                    By::Player
                } else if by == [0; 2] {
                    By::Nobody
                } else if self.api.has(VEHICLE_OF) && self.api.ask(VEHICLE_OF, &[self.me[0], self.me[1], 0]) == by {
                    By::HisCar
                } else {
                    By::Another
                }
            });
            let far = self.at(self.me).zip(self.at(who)).map(|(a, b)| apart(a, b));
            Verdict {
                human: self.yes(IS_HUMAN, &who),
                hurt: self.by_him(HURT_BY, who),
                last: self.by_him(LAST_HURT_BY, who),
                by,
                cause: self.api.has(CAUSE_OF_DEATH).then(|| self.api.ask(CAUSE_OF_DEATH, &who)[0] as u32),
                head: self.yes(BY_HEADSHOT, &who),
                bone: {
                    let mut put = Put([0; 4]);
                    let to = &raw mut put.0;
                    // SAFETY: our own, just above; written by the game.
                    self.yes(LAST_BONE, &[who[0], who[1], to as u64]).map(|_| unsafe { to.read_volatile() }[0] as u32)
                },
                far: far.filter(|m| m.is_finite()),
            }
        }
    }

    /// (where the id is: what, of what, whose, nothing; where to put it) -> whether there is one.
    const STATISTIC: u64 = 0x37FD_10C1_8980_43D5;
    /// The hashes of the names "kills", "charjason" and "charlucia".
    const KILLS: u32 = 0x9752_184E;
    const WHOSE: [u32; 2] = [0x2535_0E5C, 0xB363_4B85];

    /// How many both of them have killed, as the game counts it.
    fn statistic(api: &Api) -> [Option<i32>; 2] {
        WHOSE.map(|whose| {
            let id = Put([u64::from(KILLS), u64::from(whose), 0, 0]);
            let mut put = Put([0; 4]);
            let to = &raw mut put.0;
            let there = api.has(STATISTIC) && api.ask(STATISTIC, &[(&raw const id.0) as u64, to as u64])[0] & 0xFF != 0;
            // SAFETY: our own, just above; written by the game.
            there.then(|| unsafe { to.read_volatile() }[0] as i32)
        })
    }

    impl Kills {
        /// Nobody counts for now: what the game counts meanwhile is forgotten.
        pub fn leave(&mut self) {
            self.all.clear();
            (self.statistic, self.both) = Default::default();
        }

        /// Called by the script every frame, with the time in ms. Returns the number of kills by the player since the
        /// previous frame, the number of headshots among them, the number of peds hit between the legs (dead or not),
        /// and the number of peds downed but not killed.
        pub fn frame(&mut self, api: &Api, at: f64, shot: bool, drives: bool) -> [u32; 4] {
            let me = api.ask(PLAYER_PED_ID, &[]);
            if me == [0; 2] || api.has(LOADS) && api.ask(LOADS, &[0])[0] & 0xFF != 0 {
                self.begin(at);
                self.loaded = self.from;
                self.both = Default::default();
                return [0; 4];
            }
            let seen = self.step(me, at, shot, drives, &Natives { api, me }, &mut |text| crate::say!("{text}"));
            let told = self.statistic.more(statistic(api), at < self.loaded);
            if let Some(told @ 1..) = told {
                self.note(&mut |text| crate::say!("{text}"), || format!("the game counts {told} more"));
            }
            let (kills, heads) = self.both.new(at, seen, told);
            [kills, heads, seen.nuts, seen.downs]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

    /// One of the made-up people.
    #[derive(Clone, Copy)]
    struct One {
        state: State,
        v: Verdict,
    }
    const NO: Verdict = Verdict { human: Some(true), hurt: Some(false), last: Some(false), by: Some(By::Nobody), cause: Some(0), head: Some(false), bone: Some(0), far: Some(5.0) };
    const HIS: Verdict = Verdict { human: Some(true), hurt: Some(true), last: Some(true), by: Some(By::Player), cause: Some(0x5EA6_E528), head: Some(false), bone: Some(0x1234), far: Some(12.0) };
    const UP: One = One { state: State::Up, v: NO };

    #[derive(Default)]
    struct Town {
        all: RefCell<HashMap<Ped, One>>,
        aimed: RefCell<Vec<Ped>>,
        near: RefCell<Vec<Ped>>,
        line: Cell<Option<Line>>,
        women: Cell<bool>,
        front: Cell<Option<[f32; 3]>>,
        asked: Cell<usize>,
    }
    impl World for Town {
        fn aimed(&self) -> Vec<Ped> {
            self.asked.set(self.asked.get() + 1);
            self.aimed.borrow().clone()
        }
        fn near(&self) -> Vec<Ped> {
            self.asked.set(self.asked.get() + 1);
            self.near.borrow().clone()
        }
        fn state(&self, who: Ped) -> Option<State> {
            self.asked.set(self.asked.get() + 1);
            self.all.borrow().get(&who).map(|o| o.state)
        }
        fn verdict(&self, who: Ped) -> Verdict {
            self.all.borrow()[&who].v
        }
        fn hurt(&self, who: Ped) -> Option<bool> {
            self.all.borrow()[&who].v.hurt
        }
        fn male(&self, _: Ped) -> Option<bool> {
            Some(!self.women.get())
        }
        fn line(&self) -> Option<Line> {
            self.line.get()
        }
        /// Every ped stands 10 m away, offset to the side by as many metres as its number.
        fn body(&self, who: Ped) -> Option<Body> {
            let x = who[0] as f32;
            Some(Body { middle: [x, 10.0, 1.0], balls: [x, 10.0, 0.9], head: Some([x, 10.0, 1.6]), front: self.front.get().unwrap_or([0.0, -1.0, 0.0]), up: [0.0, 0.0, 1.0] })
        }
    }

    struct Play {
        town: Town,
        kills: Kills,
        at: f64,
        said: Vec<String>,
        heads: u32,
        nuts: u32,
        downs: u32,
    }
    const ME: Ped = [77, 7];
    fn ped(n: u64) -> Ped {
        [n, 1]
    }
    impl Play {
        fn new(people: u64) -> Self {
            let town = Town::default();
            town.all.borrow_mut().extend((1..=people).map(|n| (ped(n), UP)));
            // The player has already been present for a while.
            Self { town, kills: Kills { me: ME, ..Kills::default() }, at: 1000.0, said: Vec::new(), heads: 0, nuts: 0, downs: 0 }
        }
        fn aim(&self, at: &[u64]) {
            *self.town.aimed.borrow_mut() = at.iter().map(|&n| ped(n)).collect();
        }
        fn near(&self, at: &[u64]) {
            *self.town.near.borrow_mut() = at.iter().map(|&n| ped(n)).collect();
        }
        fn is(&self, n: u64, state: State, v: Verdict) {
            self.town.all.borrow_mut().insert(ped(n), One { state, v });
        }
        /// So many ms at 60 frames a second, with a shot in the first of them or not.
        fn run(&mut self, ms: f64, shot: bool, drives: bool) -> u32 {
            let (mut n, until, mut shot) = (0, self.at + ms, shot);
            while self.at < until {
                let seen = self.kills.step(ME, self.at, std::mem::take(&mut shot), drives, &self.town, &mut |l| self.said.push(l));
                n += seen.dead;
                self.heads += seen.heads;
                self.nuts += seen.nuts;
                self.downs += seen.downs;
                self.at += 16.7;
            }
            n
        }
    }

    #[test]
    fn one_he_aims_at_and_shoots() {
        let mut p = Play::new(1);
        p.aim(&[1]);
        assert_eq!(p.run(300.0, true, false), 0);
        p.is(1, State::Dead, HIS);
        assert_eq!(p.run(300.0, false, false), 1);
        assert_eq!((p.run(9000.0, true, false), p.kills.count()), (0, 1), "once, though he lies there");
        assert_eq!(p.said, ["KILL 1: he hurt him | aimed at | hurt by him: yes, hurt last by him: yes, died by: him, of: BZI Vatra, human: yes, headshot: no, last hit: 00001234 | 12 m, 301 ms after his last shot, not down before"]);
    }

    #[test]
    fn who_only_stands_near_counts_too() {
        let mut p = Play::new(3);
        p.near(&[1, 2, 3]);
        // No ped around the player is tracked before the player shoots.
        p.run(500.0, false, false);
        assert!(p.kills.all.is_empty());
        p.run(200.0, true, false);
        p.is(2, State::Dead, HIS);
        p.is(3, State::Dead, NO);
        assert_eq!(p.run(500.0, false, false), 1);
        assert!(p.said[0].starts_with("KILL 1: he hurt him | near"), "{:?}", p.said);
        assert!(p.said[1].starts_with("a death that does not count: not by him | near"), "{:?}", p.said);
        // Long after the player's last shot, no ped is tracked any more.
        p.run(10_000.0, false, false);
        assert!(p.kills.all.is_empty());
    }

    #[test]
    fn a_body_that_lay_there_is_no_kill() {
        let mut p = Play::new(1);
        p.is(1, State::Dead, HIS);
        (p.aim(&[1]), p.near(&[1]));
        assert_eq!(p.run(1000.0, true, false), 0);
    }

    #[test]
    fn hurt_by_him_and_finished_by_another() {
        let mut p = Play::new(1);
        p.aim(&[1]);
        p.run(100.0, true, false);
        p.is(1, State::Dead, Verdict { last: Some(false), by: Some(By::Another), ..HIS });
        assert_eq!(p.run(300.0, false, false), 1);
        assert!(p.said[0].starts_with("KILL 1: he hurt him, though another finished him |"), "{:?}", p.said);
    }

    #[test]
    fn run_over_or_blown_up() {
        let mut p = Play::new(2);
        p.near(&[1, 2]);
        p.run(300.0, false, true);
        p.is(1, State::Dead, Verdict { hurt: Some(false), last: Some(false), by: Some(By::HisCar), cause: Some(0), ..HIS });
        // The game says who it was a little later.
        p.is(2, State::Dead, NO);
        assert_eq!(p.run(110.0, false, true), 1);
        p.is(2, State::Dead, HIS);
        assert_eq!(p.run(200.0, false, true), 1);
        assert_eq!(p.kills.count(), 2);
        assert!(p.said[0].starts_with("KILL 1: died by his car") && p.said[1].starts_with("KILL 2: he hurt him"), "{:?}", p.said);
    }

    #[test]
    fn an_animal_does_not_count_and_where_that_is_not_known_it_does() {
        let mut p = Play::new(2);
        p.aim(&[1, 2]);
        p.run(100.0, true, false);
        p.is(1, State::Dead, Verdict { human: Some(false), ..HIS });
        assert_eq!(p.run(300.0, false, false), 0);
        assert!(p.said[0].starts_with("a death that does not count: no human"), "{:?}", p.said);
        p.is(2, State::Dead, Verdict { human: None, ..HIS });
        assert_eq!(p.run(300.0, false, false), 1);
    }

    #[test]
    fn between_the_legs() {
        let mut p = Play::new(3);
        p.aim(&[1, 2, 3]);
        p.run(200.0, false, false);
        let aims = |p: &Play, n: u64, up: f32| p.town.line.set(Some([[n as f32, 0.0, up], [0.0, 1.0, 0.0]]));
        // The ped survives: still a groin hit, but only one per ped.
        aims(&p, 1, 0.95);
        p.run(20.0, true, false);
        p.is(1, State::Up, HIS);
        assert_eq!((p.run(400.0, false, false), p.nuts), (0, 1));
        p.run(400.0, true, false);
        assert_eq!(p.nuts, 1);
        assert_eq!(p.said.iter().filter(|l| *l == "NUTSHOT").count(), 1);
        // The ped dies from it: a kill and a groin hit.
        aims(&p, 2, 0.85);
        p.run(20.0, true, false);
        p.is(2, State::Dead, HIS);
        assert_eq!((p.run(400.0, false, false), p.nuts), (1, 2));
        // A shot into the abdomen; and one that causes no damage due to an obstacle, even if a later one does.
        aims(&p, 3, 1.3);
        p.run(20.0, true, false);
        p.is(3, State::Up, HIS);
        assert_eq!((p.run(400.0, false, false), p.nuts), (0, 2));
        p.is(3, State::Up, NO);
        aims(&p, 3, 0.9);
        p.run(1000.0, true, false);
        p.is(3, State::Up, HIS);
        assert_eq!((p.run(1000.0, false, false), p.nuts), (0, 2));
        // From behind, such a shot hits the buttocks, and a lower one is between the legs; from the side neither
        // counts, but at an angle it does.
        for (front, up, n) in [([0.0, 1.0, 0.0], 0.93, 0), ([0.0, 1.0, 0.0], 0.84, 1), ([1.0, 0.0, 0.0], 0.9, 0), ([1.0, 0.0, 0.0], 0.84, 0), ([0.64, -0.77, 0.0], 0.9, 1)] {
            let mut p = Play::new(1);
            p.town.front.set(Some(front));
            p.aim(&[1]);
            p.run(200.0, false, false);
            aims(&p, 1, up);
            p.run(20.0, true, false);
            p.is(1, State::Up, HIS);
            assert_eq!((p.run(400.0, false, false), p.nuts), (0, n), "{front:?} {up}");
        }
        // Nor with what blows up.
        let mut p = Play::new(1);
        p.kills.bullets = false;
        p.aim(&[1]);
        p.run(200.0, false, false);
        aims(&p, 1, 0.9);
        p.run(20.0, true, false);
        p.is(1, State::Dead, HIS);
        assert_eq!((p.run(400.0, false, false), p.nuts), (1, 0));
        // A woman has none; that she is killed counts as with anybody.
        let mut p = Play::new(1);
        p.town.women.set(true);
        p.aim(&[1]);
        p.run(200.0, false, false);
        aims(&p, 1, 0.9);
        p.run(20.0, true, false);
        p.is(1, State::Dead, HIS);
        assert_eq!((p.run(900.0, false, false), p.nuts), (1, 0));
        // An animal is nobody.
        let mut p = Play::new(1);
        p.aim(&[1]);
        p.run(200.0, false, false);
        aims(&p, 1, 0.9);
        p.run(20.0, true, false);
        p.is(1, State::Up, Verdict { human: Some(false), ..HIS });
        assert_eq!((p.run(900.0, false, false), p.nuts), (0, 0));
    }

    #[test]
    fn only_bullets_make_headshots() {
        let hit = Verdict { head: Some(false), bone: Some(HEAD), ..HIS };
        assert!(hit.headshot(false) && Verdict { head: Some(true), bone: None, ..HIS }.headshot(false));
        // An explosion, a grenade, a rocket, the player's vehicle, and being run over.
        for cause in [0xA7C6_FE59, 0xC24E_18BF, 0x1FEF_3CBD, 0x2335_D2E1] {
            assert!(!Verdict { cause: Some(cause), ..hit }.headshot(true), "{cause:x}");
        }
        assert!(!Verdict { by: Some(By::HisCar), ..hit }.headshot(true));
        // The ped bled to death.
        let bled = Verdict { cause: Some(0), by: Some(By::Nobody), ..hit };
        assert!(bled.headshot(true) && !bled.headshot(false));
    }

    #[test]
    fn how_far_a_shot_passes_by() {
        let line = |turned| [[0.0, 0.0, 1.6], ahead(turned)];
        // Straight ahead, to the north; and 10 m away 0.7 m lower.
        let low = (-0.7f32 / 10.0).atan();
        assert!((past(&line([0.0; 3]), [0.0, 10.0, 0.9]).unwrap() - 0.7).abs() < 0.001);
        assert!(past(&line([low, 0.0, 0.0]), [0.0, 10.0, 0.9]).unwrap() < 0.001);
        // A quarter turn to the left is west; nothing behind the player is hit.
        let west = [low, 0.0, std::f32::consts::FRAC_PI_2];
        assert!(past(&line(west), [-10.0, 0.0, 0.9]).unwrap() < 0.001);
        assert_eq!(past(&line(west), [10.0, 0.0, 0.9]), None);
    }

    #[test]
    fn from_every_side() {
        // The ped stands at 0/0, facing north; the hip height is 0.96 m, so the middle of the gap is at 0.84 m.
        let [balls, front, up] = balls([0.0, 0.0, 1.24], [-0.1, 0.0, 0.96], [0.1, 0.0, 0.96]).unwrap();
        let body = Body { middle: [0.0, 0.0, 1.0], balls, head: None, front, up };
        let shot = |from: [f32; 3], to: [f32; 3]| {
            let way: [f32; 3] = std::array::from_fn(|i| to[i] - from[i]);
            struck(&[from, way.map(|x| x / apart(way, [0.0; 3]))], &body)
        };
        // From behind, 5 m away and at camera height: between the legs, the buttocks, the thighs, the knees.
        for far in [-2.0, -5.0, -20.0] {
            let from = [0.4, far, 1.6];
            assert!(shot(from, [0.0, 0.0, 0.83]), "{far}");
            assert!(!shot(from, [0.0, -0.1, 0.95]) && !shot(from, [0.0, -0.1, 1.05]), "{far}");
            assert!(!shot(from, [0.1, 0.0, 0.83]) && !shot(from, [-0.1, 0.0, 0.83]) && !shot(from, [0.0, 0.0, 0.7]), "{far}");
            assert!(!shot(from, [0.09, -0.12, 0.95]), "{far}");
        }
        // From below: straight up, from behind and from the front; through a thigh it is none.
        assert!(shot([0.0, 0.0, -3.0], [0.0, 0.0, 0.84]) && shot([0.0, -2.0, -1.0], [0.0, 0.0, 0.84]) && shot([0.0, 2.0, -1.0], balls));
        assert!(!shot([0.1, 0.0, -3.0], [0.1, 0.0, 0.84]) && !shot([3.0, 0.0, -1.0], [0.0, 0.0, 0.84]));
        // From above through the ped, and from the side; from the front as before; and away from the ped.
        assert!(!shot([0.0, 0.0, 5.0], [0.0, 0.0, 0.84]) && !shot([0.0, -1.0, 4.0], [0.0, 0.0, 0.84]) && !shot([4.0, 0.0, 1.0], [0.0, 0.0, 0.84]));
        assert!(shot([0.5, 5.0, 1.6], balls) && shot([4.0, 3.0, 1.6], balls) && !shot([0.0, 5.0, 1.6], [0.0, 6.0, 1.7]));
    }

    #[test]
    fn where_they_are() {
        // The ped is standing: chest at 1.3 m, hips at 0.96 m.
        let at = balls([5.0, 5.0, 1.24], [4.9, 5.0, 0.96], [5.1, 5.0, 0.96]).unwrap();
        assert!(apart(at[0], [5.0, 5.08, 0.90]) < 0.001 && apart(at[1], [0.0, 1.0, 0.0]) < 0.001, "{at:?}");
        // The ped has turned around.
        let at = balls([5.0, 5.0, 1.24], [5.1, 5.0, 0.96], [4.9, 5.0, 0.96]).unwrap();
        assert!(apart(at[1], [0.0, -1.0, 0.0]) < 0.001, "{at:?}");
        // The ped lies face down, with the head to the east: the left side is then to the north.
        let at = balls([5.28, 5.0, 0.1], [5.0, 5.1, 0.1], [5.0, 4.9, 0.1]).unwrap();
        assert!(apart(at[0], [4.94, 5.0, 0.02]) < 0.001 && apart(at[1], [0.0, 0.0, -1.0]) < 0.001, "{at:?}");
        // All bones at one place: the game does not know them.
        assert_eq!(balls([5.0; 3], [5.0; 3], [5.0; 3]), None);
        assert_eq!(balls([0.0; 3], [4.9, 5.0, 0.96], [5.1, 5.0, 0.96]), None);
    }

    #[test]
    fn headshots() {
        let mut p = Play::new(3);
        p.aim(&[1, 2, 3]);
        p.run(100.0, true, false);
        p.is(1, State::Dead, Verdict { head: Some(true), ..HIS });
        p.is(2, State::Dead, Verdict { bone: Some(HEAD), ..HIS });
        p.is(3, State::Dead, HIS);
        let (town, at) = (&p.town, p.at + 100.0);
        assert_eq!(p.kills.step(ME, at, false, false, town, &mut |l| p.said.push(l)), Seen { dead: 3, heads: 2, beasts: 0, downs: 0, nuts: 0 });
        assert_eq!(p.said.iter().filter(|l| l.contains(", HEADSHOT: he hurt him")).count(), 2, "{:?}", p.said);
    }

    /// A ped no longer nearby is checked once more and not again; one that was aimed at, for a while longer.
    #[test]
    fn who_goes_away() {
        let mut p = Play::new(4);
        (p.near(&[1, 2, 3]), p.aim(&[4]));
        p.run(300.0, true, false);
        assert_eq!(p.kills.all.len(), 4);
        (p.near(&[]), p.aim(&[]));
        // One of them died just then.
        p.is(2, State::Dead, HIS);
        assert_eq!(p.run(300.0, false, false), 1);
        assert_eq!(p.kills.all.iter().map(|o| o.who).collect::<Vec<_>>(), [ped(4)]);
        p.run(4000.0, false, false);
        assert!(p.kills.all.is_empty());
    }

    #[test]
    fn gone_is_not_dead() {
        let mut p = Play::new(1);
        p.aim(&[1]);
        p.run(300.0, true, false);
        p.town.all.borrow_mut().remove(&ped(1));
        assert_eq!(p.run(500.0, false, false), 0);
        p.is(1, State::Dead, HIS);
        assert_eq!((p.run(500.0, false, false), p.said.len()), (0, 0));
    }

    /// A ped that the player only downed is not a kill until it is dead.
    #[test]
    fn down_and_then_dead() {
        let mut p = Play::new(4);
        p.aim(&[1, 2, 3, 4]);
        p.run(100.0, true, false);
        p.is(1, State::Down, HIS);
        p.is(2, State::Down, NO);
        p.is(3, State::Down, HIS);
        p.is(4, State::Down, Verdict { head: Some(true), ..HIS });
        assert_eq!((p.run(200.0, false, false), p.heads, p.downs), (0, 0, 3));
        // The game may report later that it was the player: it is queried for a short time.
        assert!(p.said.len() == 3 && p.said[0].starts_with("aimed at: down, and lives (hurt by him: yes)"), "{:?}", p.said);
        assert_eq!(p.run(300.0, false, false), 0);
        assert!(p.said[3].contains("(hurt by him: no)"), "{:?}", p.said);
        // Two bleed to death, one is then killed by the player, one gets up again.
        p.aim(&[]);
        assert_eq!(p.run(5000.0, false, false), 0);
        p.is(1, State::Dead, HIS);
        p.is(2, State::Dead, HIS);
        p.is(3, State::Up, HIS);
        p.is(4, State::Dead, Verdict { head: Some(true), ..HIS });
        assert_eq!((p.run(300.0, false, false), p.heads), (3, 1));
        assert_eq!(p.downs, 3, "each of them once");
        assert!(p.said[4].starts_with("KILL 1: he hurt him") && p.said[4].contains("down for 5."), "{:?}", p.said);
        p.run(4000.0, false, false);
        assert!(p.kills.all.is_empty());
    }

    #[test]
    fn who_says_late_that_it_was_him() {
        let mut p = Play::new(2);
        p.aim(&[1, 2]);
        p.run(100.0, true, false);
        (p.is(1, State::Down, NO), p.is(2, State::Down, Verdict { human: Some(false), ..HIS }));
        p.run(150.0, false, false);
        p.is(1, State::Down, HIS);
        p.run(1000.0, false, false);
        assert_eq!(p.downs, 1, "and an animal is nobody");
    }

    #[test]
    fn a_headshot_by_another() {
        let mut p = Play::new(1);
        p.aim(&[1]);
        p.run(100.0, true, false);
        p.is(1, State::Dead, Verdict { head: Some(true), last: Some(false), by: Some(By::Another), ..HIS });
        assert_eq!((p.run(300.0, false, false), p.heads), (1, 0));
    }

    #[test]
    fn a_crowd() {
        let mut p = Play::new(60);
        p.near(&(1..=40).collect::<Vec<_>>());
        p.run(400.0, true, false);
        assert_eq!(p.kills.all.len(), NEAREST);
        // A ped the player aims at is added nevertheless, and is not evicted again.
        for n in 41..=60 {
            p.aim(&[n]);
            p.run(60.0, true, false);
        }
        assert_eq!(p.kills.all.len(), MOST);
        assert!((41..=60).all(|n| p.kills.all.iter().any(|o| o.who == ped(n))));
        for n in 41..=60 {
            p.is(n, State::Dead, HIS);
        }
        assert_eq!(p.run(200.0, false, false), 20);
    }

    #[test]
    fn another_character_begins_anew() {
        let mut p = Play::new(1);
        p.aim(&[1]);
        p.run(300.0, true, false);
        p.aim(&[]);
        p.is(1, State::Dead, HIS);
        let (town, at) = (&p.town, p.at + 200.0);
        assert_eq!(p.kills.step([78, 7], at, false, false, town, &mut |_| ()), Seen::default());
        assert_eq!(p.run(500.0, false, false), 0);
        // Nobody is asked about for a while.
        let asked = p.town.asked.get();
        p.run(4000.0, true, true);
        assert_eq!(p.town.asked.get(), asked);
        p.run(2000.0, true, true);
        assert!(p.town.asked.get() > asked);
    }

    #[test]
    fn without_any_answer_nothing_counts() {
        let mut p = Play::new(1);
        p.aim(&[1]);
        p.run(300.0, true, false);
        p.is(1, State::Dead, Verdict::default());
        assert_eq!(p.run(500.0, false, false), 0);
        assert_eq!(p.said, ["a death that does not count: not by him | aimed at | hurt by him: ?, hurt last by him: ?, died by: ?, of: ?, human: ?, headshot: ?, last hit: ? | ? m, 501 ms after his last shot, not down before"]);
    }

    /// The worst case for the game: as many people as are kept, all the time.
    #[test]
    fn what_it_costs() {
        let mut p = Play::new(60);
        p.near(&(1..=40).collect::<Vec<_>>());
        for n in 41..=60 {
            p.aim(&[n]);
            p.run(60.0, true, false);
        }
        p.aim(&[60, 59]);
        let before = p.town.asked.get();
        for _ in 0..10 {
            p.run(1000.0, true, false);
        }
        let asked = (p.town.asked.get() - before) / 10;
        assert!((300..500).contains(&asked), "{asked} questions a second");
    }

    #[test]
    fn the_log_ends_and_the_count_goes_on() {
        let mut p = Play::new(0);
        for n in 1..=400 {
            p.is(n, State::Up, NO);
            p.aim(&[n]);
            p.run(110.0, true, false);
            p.is(n, State::Dead, HIS);
            assert_eq!(p.run(110.0, false, false), 1);
        }
        assert_eq!((p.kills.count(), p.said.len()), (400, LINES as usize + 1));
    }
}
