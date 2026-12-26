//! Long tests: an in-game recording replayed through `Drive::frame`, and a more accurate model of the game.
use super::*;

#[derive(Clone, Debug)]
pub struct Rec {
    run: usize,
    line: u32,
    gun: u32,
    real: f32,
    attack: bool,
    far: f32,
    t: [f32; 3],
    gap: f32,
    last: u32,
    s: bool,
    state: char,
    dt: f32,
}

pub fn recording() -> Vec<Rec> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/test/frames.txt")).unwrap();
    text.lines()
        .map(|l| {
            let p: Vec<&str> = l.split_whitespace().collect();
            let f = |i: usize| p[i].parse::<f32>().unwrap();
            Rec {
                run: p[0].parse().unwrap(),
                line: p[1].parse().unwrap(),
                gun: p[2].parse().unwrap(),
                real: f(3) / 1000.0,
                attack: p[4] == "1",
                far: f(5),
                t: [f(6) / 1000.0, f(7) / 1000.0, f(8) / 1000.0],
                gap: f(9) / 1000.0,
                last: p[10].parse().unwrap(),
                s: p[11] == "1",
                state: p[12].chars().next().unwrap(),
                dt: f(13) / 1000.0,
            }
        })
        .collect()
}

/// The recording through the drive. `known`: the kinds as title.rs has them, else nothing is known.
/// `plan`: as the mod would be told; what it wants to write is thrown away, and the recorded wait is what was written.
fn replay(known: bool, plan: Option<f32>, clock_too: bool, say: bool) -> (u32, u32, u32, u32, u32, Vec<String>) {
    let all = recording();
    let (mut stamps, mut hits, mut wrong, mut missed) = (0, 0, 0, 0);
    let mut others = vec![];
    let mut kinds = std::collections::HashMap::<u32, Kind>::new();
    let mut drive = Drive::default();
    let mut clock = 0.0f64;
    let mut table = std::collections::BTreeMap::<(char, String), u32>::new();
    let (mut at_before, mut drive_missed) = (At::Else, 0);
    for (i, r) in all.iter().enumerate() {
        let new = i == 0 || all[i - 1].run != r.run;
        let next = all.get(i + 1).filter(|n| n.run == r.run);
        if new {
            drive_missed += drive.missed;
            drive = drive.anew();
            clock = 1_000_000.0;
            at_before = At::Else;
            if r.state == 'X' {
                // The recording begins with a shot: the test build wrote nothing down while nothing was done. It was ready before.
                drive.last = Some([3.0, 2.5, 0.0]);
                drive.at = At::Ready;
                drive.before = r.real;
            }
        }
        let was = clock as u32;
        let step = if r.dt > 0.0 { r.dt } else if r.dt == 0.0 { 0.0 } else { r.real };
        clock += f64::from(step) * 1000.0;
        // The stamp of a shot is the clock of its frame.
        if let Some(n) = next.filter(|n| n.s) {
            clock = f64::from(n.last) + 0.5;
        }
        let real_shot = r.state == 'X';
        let times = if real_shot { [r.t[0], r.t[1], 0.0] } else { r.t };
        let moved = if new { 0.0 } else { (clock as u32).wrapping_sub(was) as i32 as f32 / 1000.0 };
        let moved = if (0.0..1.0).contains(&moved) { moved } else { r.dt.max(0.0) };
        let f = Frame {
            times,
            gap: r.gap,
            dt: r.real.min(0.1).max(moved),
            real: r.real,
            game: if clock_too { r.dt.max(0.0) } else { 0.0 },
            held: r.attack || r.far > 0.0,
            loads: false,
            clock: clock as u32,
            word: r.s.then_some(r.last),
            frames: 1,
        };
        let kind = kinds.entry(r.gun).or_insert_with(|| if known { crate::guns::kind(r.gun) } else { Kind::default() });
        let k0 = *kind;
        let (at, _) = drive.frame(kind, plan, &f);
        if k0.held != kind.held && say {
            others.push(format!("L{}: {:x} is taken for AUTOMATIC here", r.line, r.gun));
        }
        if !k0.single() && kind.single() && say {
            others.push(format!("L{}: {:x} fires once per pull", r.line, r.gun));
        }
        // What was really left in the timer.
        drive.last = Some(r.t);
        stamps += u32::from(r.s);
        if at == At::Shot {
            if real_shot { hits += 1 } else { wrong += 1; others.push(format!("L{}: a shot that is none: {:?} before {:?}", r.line, r.t, all[i.max(1) - 1].t)) }
        } else if real_shot {
            missed += 1;
            others.push(format!("L{}: a shot not seen ({at:?}): {:?} before {:?}", r.line, r.t, all[i.max(1) - 1].t));
        }
        *table.entry((r.state, format!("{at:?}"))).or_default() += 1;
        let new = new && r.state != 'X';
        let ok = matches!((r.state, at), ('X', At::Shot) | ('W', At::Wait) | ('P', At::Next) | ('R', At::Ready) | ('E' | 'L' | 'Z', At::Else | At::Still)) || new;
        if !ok && r.state != 'X' && at != At::Shot {
            others.push(format!("L{} {:x}: state {} is told as {at:?} (after {at_before:?}): {:?} before {:?}", r.line, r.gun, r.state, r.t, all[i.max(1) - 1].t));
        }
        at_before = at;
    }
    drive_missed += drive.missed;
    if say {
        println!("known {known}, plan {plan:?}, the game's own dt given {clock_too}: {stamps} stamps, {hits} shots seen, {wrong} that were none, {missed} not seen; the drive says it missed {drive_missed}");
        for (k, v) in &table {
            println!("   {} -> {:6} {v}", k.0, k.1);
        }
        println!("   kinds at the end: {kinds:x?}");
    }
    (stamps, hits, wrong, missed, drive_missed, others)
}

#[test]
fn r1_the_recording() {
    for known in [true, false] {
        for clock_too in [false, true] {
            for plan in [None, Some(1.0)] {
                let r = replay(known, plan, clock_too, true);
                for o in &r.5 {
                    println!("      {o}");
                }
                assert_eq!((r.0, r.2), (289, 0), "a shot that is none");
                assert!(r.1 + r.4 >= 289 && r.3 <= 1, "{} seen, {} not", r.1, r.3);
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------
// A closer model of the game: replay.py's timer (3,765 frames), its own dt (that of the frame before, never under the
// limiter's), frames without the script, and frames in which the script is before the timer.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum St {
    Ready,
    Shot,
    Timed(usize),
    /// Nothing moves.
    Drawn,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum World {
    Ready,
    Past,
    Stays,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Below {
    Kept,
    /// Set to nothing when the timer moves on.
    Clamped,
    /// Only where the wait begins, after the shot.
    ClampedAtItsStart,
    /// A wait below nothing is one that is over: the gun fires at once.
    Over,
    /// What is written in the midst of the wait is lost: the game has its own count.
    OnlyInTheShot,
}
#[derive(Clone, Debug)]
pub struct Weapon {
    pub hash: u32,
    pub gap: f32,
    pub auto: bool,
    pub size: u32,
    pub pump: Vec<f32>,
    pub reload: Vec<f32>,
    pub world: World,
    pub below: Below,
    /// An automatic gun with no rounds: None: as a pistol; Some: the state after a shot runs on so long.
    pub empty: Option<f32>,
    pub st: St,
    pub stages: Vec<(char, f32)>,
    pub t: [f32; 3],
    pub rounds: u32,
    pub queue: bool,
    pub stamp: u32,
    pub was: bool,
    /// R was pressed: it is loaded as soon as the gun has nothing else to do.
    pub want_load: bool,
    pub due: bool,
    pub own: f32,
}
impl Weapon {
    pub fn new(hash: u32, gap_ms: f32, auto: bool, size: u32) -> Self {
        Self { hash, gap: gap_ms / 1000.0, auto, size, pump: vec![], reload: vec![1.6, 0.4], world: World::Ready, below: Below::Kept, empty: Some(0.15), st: St::Ready, stages: vec![], t: [3.0, 2.8, 0.0], rounds: size, queue: false, stamp: 0, was: false, want_load: false, due: false, own: 0.0 }
    }
    pub fn vatra() -> Self {
        Self::new(0x5EA6_E528, 63.2, true, 50)
    }
    pub fn pistol() -> Self {
        Self::new(0x5875_B5DC, 160.0, false, 20)
    }
    pub fn pump() -> Self {
        Self { pump: vec![0.2, 0.1], ..Self::new(0xF238_661C, 330.0, false, 10) }
    }
    fn fire(&mut self, over: f32) {
        (self.st, self.t, self.due) = (St::Shot, [over, over, 0.0], true);
        self.rounds -= 1;
    }
    fn load(&mut self, dt: f32) {
        self.want_load = false;
        self.stages = self.reload.iter().map(|&d| ('E', d)).collect();
        self.st = St::Timed(0);
        self.t = [dt, 0.0, dt];
    }
    pub fn loading(&self) -> bool {
        matches!(self.st, St::Timed(n) if self.stages[n].0 == 'E')
    }
    pub fn waiting(&self) -> bool {
        matches!(self.st, St::Timed(n) if self.stages[n].0 == 'W')
    }
    /// The timer's turn.
    pub fn update(&mut self, dt: f32, held: bool) {
        self.due = false;
        let pull = held && !self.was;
        self.was = held;
        if self.below == Below::Clamped || self.below == Below::ClampedAtItsStart && self.st == St::Shot {
            self.t[2] = self.t[2].max(0.0);
        }
        if self.below == Below::Over && self.t[2] < 0.0 {
            self.t[2] = self.gap;
        }
        if self.below == Below::OnlyInTheShot {
            if self.waiting() { self.t[2] = self.own } else if self.st == St::Shot { self.own = self.t[2] }
            self.own += dt;
        }
        match self.st {
            St::Drawn => return,
            St::Shot => {
                if self.auto && self.rounds == 0 && self.empty.is_some() {
                    if self.t[0] >= self.empty.unwrap() || self.want_load {
                        self.load(dt);
                    } else {
                        self.t[0] += dt;
                        self.t[1] += dt;
                    }
                    return;
                }
                if self.auto && self.world == World::Stays && !held {
                    if self.want_load {
                        self.load(dt);
                    } else {
                        self.t[0] += dt;
                        self.t[1] += dt;
                    }
                    return;
                }
                (self.t[0], self.t[1], self.queue) = (0.0, 0.0, false);
                self.stages = vec![('W', self.gap)];
                if self.rounds > 0 {
                    self.stages.extend(self.pump.iter().map(|&d| ('P', d)));
                }
                self.st = St::Timed(0);
            }
            St::Ready => {
                if self.rounds > 0 && !self.want_load && if self.auto { held } else { pull } {
                    return self.fire(dt);
                }
                if self.want_load || self.rounds == 0 && self.t[1] + dt >= 0.095 {
                    return self.load(dt);
                }
                self.t[0] += dt;
                self.t[1] += dt;
                return;
            }
            St::Timed(_) => {}
        }
        let St::Timed(mut n) = self.st else { unreachable!() };
        if self.stages[n].0 == 'P' && pull {
            self.queue = true;
        }
        self.t[0] += dt;
        self.t[2] += dt;
        while self.t[2] >= self.stages[n].1 {
            if self.stages[n].0 == 'W' && self.auto && self.world == World::Past && !held && !self.want_load {
                return;
            }
            let over = self.t[2] - self.stages[n].1;
            self.t[2] = 0.0;
            if self.want_load && self.stages[n].0 != 'E' && n + 1 == self.stages.len() {
                // Loaded right out of the wait or the stroke.
                self.load(over);
                return;
            }
            if n + 1 < self.stages.len() {
                n += 1;
                self.st = St::Timed(n);
                self.t = [over, 0.0, over];
                continue;
            }
            if self.stages[n].0 == 'E' {
                self.rounds = self.size;
            }
            if self.rounds > 0 && !self.want_load && (self.queue || self.auto && held) {
                return self.fire(over);
            }
            (self.st, self.t[1]) = (St::Ready, over);
            return;
        }
    }
}

pub struct Rng(pub u64);
impl Rng {
    pub fn one(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 40) as f64 / (1u64 << 24) as f64
    }
}

/// The game, the script of script.rs around the drive, and the tally.
pub struct Sim {
    pub w: Weapon,
    pub drive: Drive,
    pub kind: Kind,
    pub plan: Option<f32>,
    pub rng: Rng,
    pub clock: f64,
    pub real: f64,
    pub looked: f64,
    pub looked_clock: u32,
    pub frame: f64,
    pub jitter: f64,
    pub floor: f64,
    pub prev: f64,
    pub skip: f64,
    pub lag: f64,
    pub lagging: u32,
    pub last_word: Option<u32>,
    pub shots: Vec<f64>,
    /// Pulls as the game saw them: when, how many shots.
    pub pulls: Vec<(f64, u32)>,
    pub skipped: u32,
    pub lagged: u32,
    pub n: u32,
    pub trace: Vec<String>,
    pub keep: bool,
    pub load_flag_after: f32,
    pub loads_left: f32,
    pub wrote_in_load: u32,
    pub blocked: bool,
    pub since: u32,
    /// The gun tells of its shot in the very frame of it.
    pub at_once: bool,
}
impl Sim {
    pub fn new(w: Weapon, plan: Option<f32>, fps: f64) -> Self {
        let kind = crate::guns::kind(w.hash);
        let frame = 1000.0 / fps;
        Self { w, drive: Drive::default(), kind, plan, rng: Rng(99), clock: 5_000_000.0, real: 0.0, looked: 0.0, looked_clock: 5_000_000, frame, jitter: 0.08, floor: 0.0, prev: frame, skip: 0.0, lag: 0.0, lagging: 0, last_word: None, shots: vec![], pulls: vec![], skipped: 0, lagged: 0, n: 0, trace: vec![], keep: false, load_flag_after: 0.0, loads_left: 0.0, wrote_in_load: 0, blocked: false, since: 0, at_once: false }
    }
    fn script(&mut self, held: bool) {
        self.n += 1;
        let real = ((self.real - self.looked) / 1000.0) as f32;
        self.looked = self.real;
        let ms = self.clock as u32;
        let moved = ms.wrapping_sub(self.looked_clock) as f32 / 1000.0;
        self.looked_clock = ms;
        let dt = real.min(0.1).max(moved);
        let word = self.last_word.replace(self.w.stamp).filter(|&l| l != self.w.stamp).map(|_| self.w.stamp);
        let loads = self.w.loading() || self.loads_left > 0.0;
        let f = Frame { times: self.w.t, gap: self.w.gap, dt, real, game: 0.0, held, loads, clock: ms, word, frames: std::mem::take(&mut self.since) };
        let (wrong, missed) = (self.drive.wrong, self.drive.missed);
        let (at, write) = self.drive.frame(&mut self.kind, self.plan, &f);
        if self.keep {
            let t = self.w.t.map(|t| (t * 1e4).round() / 10.0);
            self.trace.push(format!("{:6} {:7.1} dt {:5.1} {} | {:?} {:?} | {}{} {}{}{}", self.n, self.clock - 5e6, dt * 1e3, u8::from(held), t, at, write.map_or("-".into(), |w| format!("> {:.1}", w * 1e3)), if word.is_some() { " S" } else { "" }, if loads { "R " } else { "" }, if self.drive.missed != missed { "missed " } else { "" }, if self.drive.wrong != wrong { "wrong" } else { "" }));
        }
        if let Some(to) = write {
            self.w.t[2] = to;
            self.wrote_in_load += u32::from(self.w.loading());
        }
    }
    /// One frame. Whether the gun fired.
    pub fn step(&mut self, ms: f64, held: bool) -> bool {
        let dt = self.prev.max(self.floor);
        self.since += 1;
        self.prev = ms;
        self.real += ms;
        self.clock += dt;
        if held && !self.w.was {
            self.pulls.push((self.clock, 0));
        }
        let skip = self.skip > 0.0 && self.rng.one() < self.skip;
        if self.lagging == 0 && self.lag > 0.0 && self.rng.one() < self.lag {
            self.lagging = 1 + (self.rng.one() * 3.0) as u32;
        }
        let lag = self.lagging > 0;
        if lag && !skip {
            self.lagging -= 1;
            self.lagged += 1;
            self.script(held);
        }
        let was_loading = self.w.loading();
        self.w.update((dt / 1000.0) as f32, held);
        if was_loading && !self.w.loading() {
            self.loads_left = self.load_flag_after;
        }
        self.loads_left -= (dt / 1000.0) as f32;
        if self.at_once && self.w.due {
            self.w.stamp = self.clock as u32;
        }
        if !lag && !skip {
            self.script(held);
        }
        self.skipped += u32::from(skip);
        if self.w.due {
            self.w.stamp = self.clock as u32;
            self.shots.push(self.clock);
            if let Some(p) = self.pulls.last_mut() {
                p.1 += 1;
            }
        }
        if self.keep && (lag || skip) {
            let what = if skip { "the frame went by without the script" } else { "the script was before the timer" };
            self.trace.push(format!("       {what}{}", if self.w.due { ", and the gun fired in it" } else { "" }));
        } else if self.keep && self.w.due {
            self.trace.push("       it fires".into());
        }
        self.w.due
    }
    pub fn run(&mut self, ms: f64, held: impl Fn(f64) -> bool) -> u32 {
        let (start, before) = (self.real, self.shots.len());
        while self.real - start < ms {
            let one = self.frame * (1.0 - self.jitter + 2.0 * self.jitter * self.rng.one());
            let at = self.real + one - start;
            self.step(one, held(at));
        }
        (self.shots.len() - before) as u32
    }
    pub fn rate(&self) -> f64 {
        (self.shots.len() - 1) as f64 * 1000.0 / (self.shots[self.shots.len() - 1] - self.shots[0])
    }
}

const FPS: [f64; 11] = [15.0, 20.0, 24.0, 30.0, 40.0, 53.0, 60.0, 90.0, 120.0, 144.0, 240.0];


/// Clicks as a finger makes them: one every `every` ms or so, let go for the rest of it; in real time, not in frames.
pub fn clicks(seed: u64, every: f64, down: f64, n: usize) -> Vec<(f64, f64)> {
    let mut rng = Rng(seed * 7919 + 13);
    (0..5).for_each(|_| _ = rng.one());
    let mut t = 300.0;
    (0..n)
        .map(|_| {
            let one = every * (0.93 + 0.14 * rng.one());
            let from = t;
            t += one;
            (from, from + one * (down - 0.05 + 0.1 * rng.one()))
        })
        .collect()
}
pub fn is_down(c: &[(f64, f64)], t: f64) -> bool {
    let i = c.partition_point(|c| c.0 <= t);
    i > 0 && t < c[i - 1].1
}




/// R pressed at some moment: how long until it is loaded, against the game without the mod.
#[test]
fn r6_reload() {
    for (name, w) in [("Vatra", Weapon::vatra()), ("pistol", Weapon::pistol()), ("pump", Weapon::pump()), ("unknown automatic", Weapon { hash: 0x1234, ..Weapon::vatra() })] {
        for fps in [20.0, 60.0] {
            for plan in [Some(1.5), Some(3.0), Some(0.5)] {
                for trigger_held in [false, true] {
                    // The longest that loading itself took, and the longest from R to its start.
                    let mut worst = (0.0f64, 9e9f64, 0.0f64);
                    for i in 0..120u32 {
                        let mut s = Sim::new(Weapon { size: 1000, rounds: 1000, ..w.clone() }, plan, fps);
                        s.rng = Rng(u64::from(i) * 31 + 5);
                        s.run(300.0, |_| false);
                        // Two clicks, then the shot after which R is pressed.
                        for _ in 0..2 {
                            s.run(200.0, |_| true);
                            s.run(1500.0, |_| false);
                        }
                        let n = s.shots.len();
                        let mut k = 0;
                        while s.shots.len() == n && k < 2000 {
                            // A new click every ten frames, should the first be lost.
                            s.step(s.frame, k % 10 < 7);
                            k += 1;
                        }
                        assert!(s.shots.len() > n);
                        // At some time after the shot.
                        s.run(f64::from(i) * 6.0, |t| trigger_held || t < 60.0);
                        s.w.want_load = true;
                        let r = s.real;
                        while !s.w.loading() && s.real - r < 9000.0 {
                            s.step(s.frame, trigger_held);
                        }
                        let from = s.real;
                        while s.w.loading() && s.real - from < 30_000.0 {
                            s.step(s.frame, trigger_held);
                        }
                        let took = s.real - from;
                        worst = (worst.0.max(took), worst.1.min(took), worst.2.max(from - r));
                    }
                    let frame = 1000.0 / fps;
                    let bad = worst.0 > 2000.0 + 2.0 * frame || worst.1 < 2000.0 - 2.0 * frame || worst.2 > f64::from(w.gap) * 1000.0 + 300.0 + 2.0 * frame;
                    if bad {
                        println!("{name} at {fps} FPS, {:?}, trigger {}: loading took {:.0} to {:.0} ms (2000 without the mod); from R to its start up to {:.0} ms", plan.unwrap(), if trigger_held { "held" } else { "let go" }, worst.1, worst.0, worst.2);
                    }
                }
            }
        }
    }
}

/// Anything, in any order, with pulls that are looked at one by one. What is wrong is told with its trace.
#[test]
fn r7_fuzz() {
    fuzz(60_000, 0.0, 0.0, false);
}
#[test]
fn r8_fuzz_with_frames_that_go_by() {
    fuzz(60_000, 1.0 / 300.0, 0.0, true);
}
#[test]
fn r9_fuzz_with_the_script_before_the_timer() {
    fuzz(60_000, 0.0, 1.0 / 600.0, true);
}
fn fuzz(seeds: u64, skip: f64, lag: f64, calm: bool) {
    let plans = [None, Some(1.0), Some(1.5), Some(3.0), Some(0.5)];
    let mut kinds = std::collections::BTreeMap::<String, (u32, String)>::new();
    let mut looked_at = 0;
    for seed in 0..seeds {
        let mut d = Rng(seed * 7919 + 3);
        (0..4).for_each(|_| _ = d.one());
        let mut pick = |n: usize| ((d.one() * n as f64) as usize).min(n - 1);
        let mut w = match pick(4) {
            0 | 1 => Weapon::vatra(),
            2 => Weapon::new(0x01B4_2DD9, 100.0, true, 30),
            _ => Weapon::new(0x241C_85A2, 55.0, true, 30),
        };
        // As it is in the game: when the wait is over the gun is ready, whether it has rounds or not.
        w.world = World::Ready;
        w.empty = [Some(0.0), Some(0.15), Some(0.4), None][pick(4)];
        w.size = [4, 7, 30, 50][pick(4)];
        w.rounds = w.size;
        let fps = FPS[pick(11)];
        let mut s = Sim::new(w, plans[pick(5)], fps);
        s.rng = Rng(seed * 104_729 + 1);
        s.keep = true;
        s.jitter = [0.02, 0.08, 0.3][pick(3)];
        (s.skip, s.lag) = (skip, lag);
        s.run(300.0, |_| false);
        let mut history = String::new();
        for _ in 0..12 {
            // Calm: no other gun in between, and no other plan.
            let what = if calm { [2, 5, 6, 7, 8, 9][pick(6)] } else { pick(10) };
            match what {
                0 => {
                    s.plan = plans[pick(5)];
                    history += &format!(" plan {:?};", s.plan);
                }
                1 => {
                    let ms = [2.0, 60.0, 120.0, 200.0][pick(4)];
                    let held = s.w.was;
                    s.step(ms, held);
                    history += &format!(" a frame of {ms};");
                }
                2 if !s.w.loading() && s.w.rounds < s.w.size => {
                    s.w.want_load = true;
                    let held = pick(2) == 0;
                    s.run(300.0, |_| held);
                    history += &format!(" R {held};");
                }
                3 => {
                    // Another gun and back.
                    s.drive = s.drive.anew();
                    s.last_word = None;
                    history += " put away;";
                }
                4 => {
                    // Mode changes with the trigger held.
                    s.run([30.0, 100.0, 300.0][pick(3)], |_| true);
                    s.plan = plans[pick(5)];
                    s.run([30.0, 100.0, 300.0][pick(3)], |_| true);
                    history += &format!(" held through a change to {:?};", s.plan);
                }
                _ => {
                    // A pull that is looked at. Let go before, for a frame at least.
                    let off = [1.0, 40.0, 90.0, 300.0][pick(4)];
                    let long = [40.0, 90.0, 250.0, 900.0][pick(4)];
                    s.run(off, |_| false);
                    if s.w.was {
                        s.step(s.frame, false);
                    }
                    let (n, from) = (s.shots.len(), s.clock);
                    let since = s.shots.last().map_or(1e9, |l| s.clock - l);
                    let free = !s.w.loading() && !s.w.want_load && s.w.rounds > 0;
                    s.run(long, |_| true);
                    looked_at += 1;
                    let mine: Vec<f64> = s.shots[n..].iter().map(|t| t - from).collect();
                    let gap = f64::from(s.w.gap) * 1000.0;
                    let own = gap / f64::from(s.plan.unwrap_or(1.0));
                    let mut wrong = vec![];
                    let frame = s.frame * (1.0 + s.jitter);
                    if free {
                        // When the first shot has to be there.
                        let first = (own - since).max(0.0) + if s.w.world == World::Stays { gap } else { 0.0 } + 2.0 * frame + 3.0;
                        if long > first && mine.first().is_none_or(|&t| t > first) {
                            wrong.push(format!("late: the first shot after {:?} ms, not {first:.0}", mine.first()));
                        }
                    }
                    // Two shots nearer than the plan allows, by more than a frame.
                    for m in s.shots[n.saturating_sub(1)..].windows(2) {
                        if m[1] - m[0] < own - 2.1 * frame - 1.0 {
                            wrong.push(format!("early: {:.0} ms from shot to shot, not {own:.0}", m[1] - m[0]));
                        }
                    }
                    history += &format!(" off {off}, on {long};");
                    for x in wrong {
                        let key = x.split(':').next().unwrap().to_owned();
                        let e = kinds.entry(key).or_insert((0, String::new()));
                        e.0 += 1;
                        if e.0 <= 3 {
                            let t = s.trace.len();
                            e.1 += &format!("seed {seed}, {} {:?} {:?} at {fps}: {x}\n  {history}\n{}\n", crate::guns::name_of(s.w.hash), s.w.world, s.plan, s.trace[t.saturating_sub(45)..].join("\n"));
                        }
                    }
                }
            }
        }
    }
    println!("{looked_at} pulls looked at");
    for (k, (n, e)) in &kinds {
        println!("==== {k}: {n} times\n{e}");
    }
}

/// The same clicks in the same frames, without the mod and with it.
#[test]
fn r10_against_the_game() {
    let guns = [("pistol", Weapon::pistol()), ("pistol 190", Weapon::new(0x5694_B416, 190.0, false, 15)), ("six-shot", Weapon::new(0x796A_1F2A, 450.0, false, 6)), ("pump", Weapon::pump()), ("unknown pistol", Weapon { hash: 0x77, ..Weapon::pistol() }), ("unknown automatic", Weapon { hash: 0x78, ..Weapon::vatra() }), ("Vatra", Weapon::vatra())];
    for (name, w) in guns {
        for fps in [20.0, 30.0, 53.0, 60.0, 144.0] {
            for plan in [Some(1.0), Some(1.5), Some(3.0), Some(0.5)] {
                let mut sum = [0u32; 2];
                let mut loads = [(0u32, 0.0f64); 2];
                let mut fewer = 0;
                let mut worst = (0i64, 0u64);
                for seed in 0..60u64 {
                    let every = [140.0, 180.0, 250.0, 400.0, 700.0][(seed % 5) as usize];
                    let c = clicks(seed, every, 0.55, 60);
                    let mut shots = [0u32; 2];
                    for (i, with) in [None, plan].into_iter().enumerate() {
                        let mut s = Sim::new(Weapon { empty: Some(0.15), ..w.clone() }, with, fps);
                        s.rng = Rng(seed * 104_729 + 77);
                        s.jitter = 0.04;
                        let mut began = None;
                        while s.real < c[59].0 + 500.0 {
                            let one = s.frame * (0.96 + 0.08 * s.rng.one());
                            let held = is_down(&c, s.real + one);
                            s.step(one, held);
                            match (began, s.w.loading()) {
                                (None, true) => began = Some(s.real),
                                (Some(b), false) => {
                                    loads[i].0 += 1;
                                    loads[i].1 += s.real - b;
                                    began = None;
                                }
                                _ => {}
                            }
                        }
                        shots[i] = s.shots.len() as u32;
                        sum[i] += shots[i];
                    }
                    let d = i64::from(shots[1]) - i64::from(shots[0]);
                    if d < worst.0 {
                        worst = (d, seed);
                    }
                    fewer += u32::from(d < 0);
                }
                let mean = |l: (u32, f64)| if l.0 > 0 { l.1 / f64::from(l.0) } else { 0.0 };
                let slow = plan.unwrap() < 1.0;
                let bad = !slow && fewer > 0 || (mean(loads[0]) - mean(loads[1])).abs() > 1000.0 / fps * 0.6 + 6.0 && loads[1].0 > 0;
                if bad || name == "pistol" && fps == 20.0 {
                    println!("{name} at {fps}, {:?}: {} shots without the mod, {} with it; fewer in {fewer} of 60 runs (most: {} in run {}); a reload takes {:.0} and {:.0} ms", plan.unwrap(), sum[0], sum[1], worst.0, worst.1, mean(loads[0]), mean(loads[1]));
                }
            }
        }
    }
}

/// Rates with the trigger held, and what comes after a slow phase.
#[test]
fn r13_rates() {
    let (mut worst, mut n) = ((0.0f64, String::new()), 0);
    let mut early = (0.0f64, String::new());
    for gap in [50.0f32, 55.0, 63.2, 75.0, 80.0, 92.3, 100.0, 120.0, 150.0, 330.0, 450.0] {
        for fps in FPS {
            for times in [0.5f32, 0.75, 1.0, 1.5, 3.0] {
                for (skip, lag, jitter) in [(0.0, 0.0, 0.08), (0.0, 0.0, 0.35), (1.0 / 300.0, 0.0, 0.08), (0.0, 1.0 / 600.0, 0.08)] {
                    let mut s = Sim::new(Weapon { size: 1_000_000, rounds: 1_000_000, ..Weapon::new(0x5EA6_E528, gap, true, 1) }, Some(times), fps);
                    (s.skip, s.lag, s.jitter) = (skip, lag, jitter);
                    s.run(300.0, |_| false);
                    s.run(20_000.0, |_| true);
                    // With uneven frames no more than one shot a frame: what could be had.
                    let own = f64::from(gap) / f64::from(times);
                    let right = f64::min(1000.0 / own, fps);
                    let near_the_limit = (1000.0 / own / fps - 1.0).abs() < 0.25;
                    let off = s.rate() / right - 1.0;
                    n += 1;
                    if off.abs() > worst.0.abs() && !near_the_limit {
                        worst = (off, format!("{gap} ms x{times} at {fps}, skip {skip:.4}, lag {lag:.4}, jitter {jitter}: {:.2} a second, not {right:.2}", s.rate()));
                    }
                    if off.abs() > 0.02 && !near_the_limit {
                        println!("{gap} ms x{times} at {fps}, skip {skip:.4}, lag {lag:.4}, jitter {jitter}: {:.2} a second, not {right:.2} ({:+.1} %)", s.rate(), off * 100.0);
                    }
                    let short = s.shots.windows(2).map(|w| w[1] - w[0]).fold(1e9, f64::min);
                    let e = (own - short) / s.frame;
                    if e > early.0 && own > s.frame && skip == 0.0 && lag == 0.0 {
                        early = (e, format!("{gap} ms x{times} at {fps}, jitter {jitter}: {short:.1} ms instead of {own:.1}"));
                    }
                }
            }
        }
    }
    println!("{n} runs; the worst rate: {:+.1} %, {}", worst.0 * 100.0, worst.1);
    println!("the shortest time between two shots: {:.2} frames less than it should be, {}", early.0, early.1);

    // A slow phase: the frames take three times as long for a second, then as before. How many shots in the next half second?
    let mut most = (0.0, String::new());
    for gap in [55.0f32, 63.2, 100.0] {
        for fps in [30.0, 60.0, 144.0] {
            for times in [0.5f32, 1.0, 1.5, 3.0] {
                for slow in [70.0, 100.0, 150.0, 240.0] {
                    let mut s = Sim::new(Weapon { size: 1_000_000, rounds: 1_000_000, ..Weapon::new(0x5EA6_E528, gap, true, 1) }, Some(times), fps);
                    s.run(300.0, |_| false);
                    s.run(1000.0, |_| true);
                    for _ in 0..8 {
                        s.step(slow, true);
                    }
                    s.step(s.frame, true);
                    let from = s.clock;
                    s.run(500.0, |_| true);
                    let got = s.shots.iter().filter(|&&t| t > from).count() as f64;
                    let right = f64::min(500.0 * f64::from(times) / f64::from(gap), 0.5 * fps);
                    if got - right > most.0 {
                        most = (got - right, format!("{gap} ms x{times} at {fps} after frames of {slow} ms: {got} in half a second, {right:.1} would be right"));
                    }
                }
            }
        }
    }
    println!("after a slow phase at most {:.1} shots too many: {}", most.0, most.1);
}



/// The first tries at stopping and at slowing down, whatever the game makes of a wait below nothing.
#[test]
fn r16_below_nothing() {
    for below in [Below::Kept, Below::Clamped, Below::ClampedAtItsStart, Below::Over, Below::OnlyInTheShot] {
        for world in [World::Ready, World::Past, World::Stays] {
            for (what, plan) in [("x0.75", Some(0.75)), ("x0.5", Some(0.5))] {
                for fps in [20.0, 60.0] {
                    let mut s = Sim::new(Weapon { world, below, size: 10_000, rounds: 10_000, ..Weapon::vatra() }, plan, fps);
                    s.run(300.0, |_| false);
                    let mut told = None;
                    let shots: Vec<u32> = (0..7)
                        .map(|i| {
                            let n = s.run(1000.0, |_| true);
                            s.run(250.0, |_| false);
                            if told.is_none() && s.drive.below().is_some() { told = Some((i, s.drive.below().unwrap())) }
                            n
                        })
                        .collect();
                    println!("{below:?}, {world:?}, {what} at {fps}: shots of a pull of 1 s: {shots:?}; known at pull {told:?}");
                }
            }
        }
    }
}

/// The pump, clicked all the time as in the recording (a click every 170 ms or so): how long from shot to shot?
#[test]
fn r17_the_pump() {
    for fps in [20.0, 30.0, 56.0, 144.0] {
        for (times, twice) in [(None, false), (Some(1.0f32), false), (Some(1.0f32), true), (Some(1.5), false), (Some(1.5), true), (Some(3.0), true), (Some(0.5), false), (Some(0.5), true)] {
            let mut s = Sim::new(Weapon { size: 1_000_000, rounds: 1_000_000, ..Weapon::pump() }, times, fps);
            if twice {
                // Two calm clicks before, each when it was ready.
                for _ in 0..2 {
                    s.run(100.0, |_| true);
                    s.run(1900.0, |_| false);
                }
            }
            let (n0, from) = (s.shots.len(), s.real);
            s.floor = if fps == 20.0 { 50.0 } else { 0.0 };
            s.jitter = 0.03;
            let c = clicks(3, 170.0, 0.55, 700);
            while s.real - from < c[699].0 {
                let one = s.frame * (0.97 + 0.06 * s.rng.one());
                let held = is_down(&c, s.real - from + one);
                s.step(one, held);
            }
            let n = s.shots.len();
            let took = (s.shots[n - 1] - s.shots[n0 + 2]) / (n - n0 - 3) as f64;
            let right = 630.0 / f64::from(times.unwrap_or(1.0));
            println!("pump at {fps}, {}{}: {took:.0} ms from shot to shot ({:.2} a second); right {right:.0}; {:+.0} % as many shots as there should be; kind {:?}", times.map_or("no mod".into(), |t| format!("x{t}")), if twice { ", after two calm shots" } else { "" }, 1000.0 / took, (right / took - 1.0) * 100.0, s.kind);
        }
    }
}

/// Pistols clicked faster than they may fire: never faster than they should be, and how far below.
#[test]
fn r18_pistols_clicked_too_fast() {
    let mut worst = (-1.0, String::new());
    for (name, w) in [("160 ms", Weapon::pistol()), ("190 ms", Weapon::new(0x5694_B416, 190.0, false, 15)), ("450 ms", Weapon::new(0x796A_1F2A, 450.0, false, 6))] {
        for fps in [20.0, 30.0, 56.0, 144.0] {
            for times in [0.5f32, 1.0, 1.5, 3.0] {
                for every in [90.0, 110.0, 130.0, 150.0, 170.0, 220.0, 300.0] {
                    for (skip, lag) in [(0.0, 0.0), (1.0 / 300.0, 1.0 / 1000.0)] {
                        let mut s = Sim::new(Weapon { size: 1_000_000, rounds: 1_000_000, ..w.clone() }, Some(times), fps);
                        s.floor = if fps == 20.0 { 50.0 } else { 0.0 };
                        s.jitter = 0.03;
                        (s.skip, s.lag) = (skip, lag);
                        let c = clicks(3, every, 0.55, 700);
                        while s.real < c[699].0 && !s.kind.held {
                            let one = s.frame * (0.97 + 0.06 * s.rng.one());
                            let held = is_down(&c, s.real + one);
                            s.step(one, held);
                        }
                        if s.shots.len() < 50 {
                            continue;
                        }
                        let own = f64::from(w.gap) * 1000.0 / f64::from(times);
                        let e = s.rate() * own / 1000.0 - 1.0;
                        if e > worst.0 {
                            worst = (e, format!("{name} x{times} at {fps}, a click every {every}, skip {skip:.4}: {:.2} a second, right {:.2} at most", s.rate(), 1000.0 / own));
                        }
                    }
                }
            }
        }
    }
    println!("the fastest over what it should be: {:+.1} %, {}", worst.0 * 100.0, worst.1);
}



/// Every kind of gun, anything in any order; then a calm click: it fires at once, and a reload takes as long as ever.
#[test]
fn r21_nothing_stays_blocked() {
    let plans = [None, Some(1.0), Some(1.5), Some(3.0), Some(0.5)];
    let (mut n, mut bad) = (0, vec![]);
    let mut loads = std::collections::BTreeMap::<String, (u32, f64, f64)>::new();
    for seed in 0..20_000u64 {
        let mut d = Rng(seed * 7919 + 3);
        (0..4).for_each(|_| _ = d.one());
        let mut pick = |n: usize| ((d.one() * n as f64) as usize).min(n - 1);
        let mut w = match pick(6) {
            0 => Weapon::vatra(),
            1 => Weapon { hash: 0x77, ..Weapon::vatra() },
            2 => Weapon::pistol(),
            3 => Weapon { hash: 0x78, ..Weapon::pistol() },
            4 => Weapon::pump(),
            _ => Weapon::new(0x796A_1F2A, 450.0, false, 6),
        };
        w.world = [World::Ready, World::Past, World::Stays][pick(3)];
        w.below = [Below::Kept, Below::Clamped][pick(2)];
        w.empty = [Some(0.15), None][pick(2)];
        if w.world == World::Past {
            // Not both: such a gun would never load by itself, with the mod or without.
            w.empty = Some(0.15);
        }
        let fps = FPS[pick(11)];
        let what = crate::guns::name_of(w.hash);
        let mut s = Sim::new(w, plans[pick(5)], fps);
        s.rng = Rng(seed * 104_729 + 1);
        s.keep = true;
        (s.skip, s.lag) = [(0.0, 0.0), (0.01, 0.003)][pick(2)];
        s.run(300.0, |_| false);
        for _ in 0..10 {
            for _ in 0..pick(5) {
                match pick(7) {
                    0 => s.plan = plans[pick(5)],
                    1 => _ = s.step([2.0, 60.0, 120.0, 240.0][pick(4)], pick(2) == 0),
                    2 if !s.w.loading() && s.w.rounds < s.w.size => {
                        s.w.want_load = true;
                    }
                    3 => {
                        s.drive = s.drive.anew();
                        s.last_word = None;
                    }
                    k => _ = s.run([20.0, 60.0, 150.0, 500.0, 1500.0][pick(5)], |_| k % 2 == 0),
                }
            }
            // Calm: let go, loaded if it has to be.
            let was = s.w.loading() || s.w.want_load || s.w.rounds == 0;
            let quiet = s.wrote_in_load;
            let from = s.real;
            let rests = |s: &Sim| s.w.st == St::Ready || s.w.auto && (s.w.st == St::Shot || s.w.waiting() && s.w.t[2] > 1.0);
            while s.real - from < 2800.0 || s.w.loading() || s.w.want_load || !rests(&s) {
                s.step(s.frame, false);
                if s.real - from > 9000.0 {
                    break;
                }
            }
            _ = quiet;
            let e = loads.entry(what.clone()).or_insert((0, 0.0, 0.0));
            if was {
                e.0 += 1;
                e.1 = e.1.max(s.real - from);
            }
            if s.w.loading() || s.w.want_load || s.w.rounds == 0 {
                let t = s.trace.len();
                bad.push((seed, format!("{what} at {fps}, {:?} {:?}: never loaded, {:?} rounds {} want {}\n{}\n...\n{}", s.plan, s.w.world, s.w.st, s.w.rounds, s.w.want_load, s.trace[t.saturating_sub(4 + (9000.0 / s.frame) as usize)..].iter().take(14).cloned().collect::<Vec<_>>().join("\n"), s.trace[t - 3..].join("\n"))));
                continue;
            }
            let had = s.shots.len();
            let mut k = 0;
            let extra = if s.w.auto && s.w.world == World::Stays && s.w.st == St::Shot { f64::from(s.w.gap) * 1000.0 } else { 0.0 };
            while s.shots.len() == had && k < 60 {
                s.step(s.frame, true);
                k += 1;
            }
            n += 1;
            if f64::from(k) * s.frame > 2.0 * s.frame + extra * 1.1 + 1.0 {
                let t = s.trace.len();
                bad.push((seed, format!("{what} at {fps}, {:?} {:?}: a calm click fires after {k} frames\n{}", s.plan, s.w.world, s.trace[t.saturating_sub(12)..].join("\n"))));
            }
        }
    }
    println!("{n} calm clicks; {} not at once", bad.len());
    for (seed, b) in bad.iter().take(6) {
        println!("seed {seed}: {b}");
    }
    println!("the longest wait for a reload: {loads:?}");
}



// ------------------------------------------------------------------------------------------------
// What was wrong once.

/// 1. The pump at x1.5, clicked all the time: 420 ms from shot to shot, whatever it has fired before.
#[test]
fn f1_the_pump_keeps_its_pace() {
    for fps in [20.0, 30.0, 56.0] {
        for (times, right) in [(1.0f32, 630.0), (1.5, 420.0)] {
            let mut s = Sim::new(Weapon { size: 1_000_000, rounds: 1_000_000, ..Weapon::pump() }, Some(times), fps);
            // Two shots out of being ready: the first of two magazines, say.
            for _ in 0..2 {
                s.run(100.0, |_| true);
                s.run(1900.0, |_| false);
            }
            let (n, from, c) = (s.shots.len(), s.real, clicks(3, 170.0, 0.55, 300));
            s.run(c[299].0, |t| is_down(&c, t));
            _ = from;
            let took = (s.shots[s.shots.len() - 1] - s.shots[n + 2]) / (s.shots.len() - n - 3) as f64;
            assert!((took / right - 1.0).abs() < 0.03, "x{times} at {fps}: {took:.0} ms, not {right}");
        }
    }
}

/// 2. One frame without the mod, just as the trigger was let go, makes no automatic gun of a pistol.
#[test]
fn f2_a_pistol_stays_a_pistol() {
    let mut s = Sim::new(Weapon::pistol(), Some(1.5), 20.0);
    s.jitter = 0.0;
    s.run(300.0, |_| false);
    for n in 0..30 {
        s.skip = if n == 5 { 2.0 } else { 0.0 };
        s.step(50.0, n % 3 != 2);
    }
    assert!(!s.kind.held && s.kind.single(), "{:?}", s.kind);
}



/// 5. Reloading right after a shot, as soon as the gun has no other action pending: the duration is unchanged.
#[test]
fn f5_loading_is_no_stroke() {
    for w in [Weapon::pistol(), Weapon::pump()] {
        for times in [0.5f32, 1.5, 3.0] {
            let mut s = Sim::new(w.clone(), Some(times), 60.0);
            s.run(300.0, |_| false);
            s.run(60.0, |_| true);
            s.w.want_load = true;
            while !s.w.loading() {
                s.step(s.frame, false);
            }
            let from = s.real;
            while s.w.loading() {
                s.step(s.frame, false);
            }
            let took = s.real - from;
            assert!((took - 2000.0).abs() < 40.0, "{:x} x{times}: {took:.0} ms, not 2000", s.w.hash);
        }
    }
}

