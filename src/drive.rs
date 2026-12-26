//! What is done to a gun's timer, so that it fires faster or slower than it would.
//!
//! The timer has three times (s), as they were recorded in the game: that of the state it is
//! in, that since the gun is ready (in the frame of a shot: how late the shot was), and the
//! wait, which counts up to the gun's gap between two shots. In every frame the game first
//! moves the timer on, then the mod runs, then the game fires.
//!
//! A wait that begins with more than nothing is over sooner, and one that begins below
//! nothing later. So in the frame of a shot the wait is set to what leaves it as long as it
//! is to take: the gap divided by the multiplier, less what the shot was late by; without that
//! the rate would depend on the frame rate (see Fire Rate Fix).
//!
//! A reload and the stroke of a pump go through the same three times. So only one wait is ever
//! touched later on: the one that goes on, to the last fraction of a ms, from what was put in at
//! a shot.
//!
//! The gun itself says when it fired, a frame late. Now and then a frame of the game goes by
//! without the mod, or a gun that comes to hand looks as if it fired: the gun's own word counts then.

/// Two times that grew by the same are the same within this (s).
const SAME: f32 = 0.0002;
/// Not nothing, so that the wait after a shot can be told from one that began anew.
const MARK: f32 = 0.001;
/// No wait is made longer than this (s).
const LONGEST: f32 = 20.0;
/// Of the gap: no wait is put nearer to its end than this.
const MOST: f32 = 0.95;
/// Two frames are not exactly as long as the clock's whole ms say.
const EVEN: f32 = 0.002;
/// So many frames as long as this one are surely more than one, though not all are as long.
const SPARE: f32 = 1.5;
/// So often a wait below nothing has to be lost until it is taken for certain.
const SURE: u8 = 3;
/// The gun's word for a shot has the time of the frame in which it was, or so near to it (ms).
const NEAR: i32 = 4;

/// What a frame brought.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// The timer: the state it is in, ready, the wait.
    pub times: [f32; 3],
    /// The gun's own time between two shots (s).
    pub gap: f32,
    /// How long the frame took (s); `real` by the computer's clock, `game` by the game's.
    pub dt: f32,
    pub real: f32,
    pub game: f32,
    /// The game sees the trigger pulled.
    pub held: bool,
    pub loads: bool,
    /// The game's clock (ms); and the gun's word, if that is new: when it fired last.
    pub clock: u32,
    pub word: Option<u32>,
    /// By the game's number of the frame: how many since the last look. Above 1: some went by without the mod.
    pub frames: u32,
}

/// What the timer does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum At {
    /// Something else: it is loaded, say, or it only just came to hand.
    #[default]
    Else,
    /// It has not moved since the frame before.
    Still,
    /// The gun fires in this frame.
    Shot,
    /// The wait after a shot.
    Wait,
    /// Another wait right after that one: the stroke of a pump.
    Next,
    /// It waits for a pull of the trigger, or for rounds.
    Ready,
}

/// How a weapon fires: as long as the trigger is held, or once per pull.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kind {
    held: bool,
    pulls: u8,
    /// Shots in a row straight out of the wait, with the trigger held since the last.
    runs: u8,
}

impl Kind {
    /// So many shots in a row, each at a new pull, and never one with the trigger held on.
    const SURE: u8 = 2;
    pub const AUTOMATIC: Self = Self { held: true, pulls: 0, runs: 0 };
    pub const SINGLE: Self = Self { held: false, pulls: Self::SURE, runs: 0 };
    pub fn single(self) -> bool {
        !self.held && self.pulls >= Self::SURE
    }
    pub fn automatic(self) -> bool {
        self.held
    }
}

#[derive(Clone, Debug, Default)]
pub struct Drive {
    /// How many times as fast it is to fire; `None`: it is left alone.
    times: Option<f32>,
    /// The timer as it was left a frame ago, with what was written; what it did then; how
    /// long that frame took.
    last: Option<[f32; 3]>,
    at: At,
    before: f32,
    /// How long until the next shot may come (s).
    left: f32,
    /// The trigger has been pulled since the last shot. When that was, as long as the gun has not
    /// said so too.
    on: bool,
    open: Option<u32>,
    /// It may only have looked like a shot: the gun just came to hand.
    doubt: bool,
    /// The game reported a reload in the frame of the shot, which gives no information on the wait after the shot.
    loads: bool,
    /// The wait under way began with a time of the mod's. One that began at nothing may as
    /// well be a reload.
    ours: bool,
    /// The time below nothing that is in the wait is the mod's: another mod may hold the gun with one of its own.
    low: bool,
    /// What it was when the gun was put away like that.
    away: Option<f32>,
    /// Whether the game goes on from a time below nothing, once that is known; how often it
    /// looked as if not.
    below: Option<bool>,
    lost: u8,
    /// For weapons that fire once per pull: the time of all frames until now, and when the
    /// next pull may count (s).
    time: f64,
    next: f64,
    /// SELECTOR is present: the number of shots per burst. It detects a shot one frame late, counts two shots in
    /// two consecutive frames as one, and then withholds the trigger from the game. So each of the first shots of a
    /// pull, up to the burst length, is followed by a frame without one, as is usual in the game itself; otherwise
    /// a slow computer fires one too many (observed in game: four, the third always in the frame after the second).
    pub bursts: Option<u32>,
    /// Shots since the trigger was pulled.
    row: u32,
    /// Shots that only looked like one, and shots that the mod did not see.
    pub wrong: u32,
    pub missed: u32,
}

impl Drive {
    /// For a gun that comes to hand: what was found out about the game stays.
    pub fn anew(&self) -> Self {
        let away = self.last.map(|t| t[2]).filter(|_| self.low).or(self.away);
        Self { below: self.below, lost: self.lost, away, bursts: self.bursts, ..Self::default() }
    }
    pub fn below(&self) -> Option<bool> {
        self.below
    }

    /// A frame: what the timer does, and what the wait is to be, if not what it is.
    pub fn frame(&mut self, kind: &mut Kind, times: Option<f32>, f: &Frame) -> (At, Option<f32>) {
        let before = std::mem::replace(&mut self.before, f.dt);
        let took = if f.real < 0.1 { f.real } else { f.dt };
        self.time += f64::from(took);
        self.on &= f.held;
        if !f.held {
            self.row = 0;
        }
        let old = std::mem::replace(&mut self.times, times);
        // The gun's word on the frame before. If it is of a later shot than the one that was seen,
        // there was another in a frame that the mod did not see.
        let missed = f.word.is_some_and(|at| self.open.take().is_none_or(|seen| at.wrapping_sub(seen) as i32 > NEAR));
        self.missed += u32::from(missed);
        // It only just came to hand: what it does shows from the next frame on.
        let Some(last) = self.last.replace(f.times) else {
            self.low = self.away.take().is_some_and(|was| f.times[2] >= was - SAME);
            let to = self.free(f, 0.0);
            return (At::Else, self.wrote(to));
        };
        if last == f.times {
            // A multiplier that is new now is still new when the timer goes on.
            self.times = old;
            return (At::Still, None);
        }
        if self.at == At::Shot && self.doubt && self.open.take().is_some() {
            // It only looked like one: so does a gun that gets ready after it came to hand.
            self.at = At::Ready;
            self.wrong += 1;
        }
        // It never goes down: further down it is somebody else's.
        self.low &= f.times[2] < 0.0 && f.times[2] >= last[2] - SAME;
        let (mut at, grown) = self.what(last, f, before, !kind.held);
        let [now, ready, wait] = f.times;
        let own = |times: Option<f32>| f.gap / times.unwrap_or(1.0);
        if missed && !f.loads && ready == 0.0 && (now - wait).abs() < SAME && now < 3.0 * f.dt.max(before) {
            // The shot was in a frame that the mod did not see: this wait began at nothing.
            (self.left, self.ours, self.on) = (own(times), times.is_some(), f.held);
            return self.wait(At::Wait, f, now, 0.0);
        }
        self.is_below_kept(last, f, at, before);
        let was = std::mem::replace(&mut self.at, at);
        let write = match at {
            At::Shot => {
                // The mod's turn was before the timer's, or the gun tells at once: the word is of this very shot.
                let told = missed && f.frames == 1;
                self.missed -= u32::from(told);
                self.shot(kind, f, was, grown, own(times));
                self.open = (!told).then_some(f.clock);
                (self.doubt, self.loads) = (was == At::Else, f.loads);
                self.ours = times.is_some();
                self.ours.then(|| self.put(f)).map(|to| if to.abs() < MARK { MARK } else { to })
            }
            At::Wait | At::Next if f.loads && !(at == At::Wait && self.loads) => {
                (at, self.at, self.ours) = (At::Else, At::Else, false);
                self.left -= took;
                self.free(f, took)
            }
            At::Wait => return self.wait(at, f, grown, own(times) - own(old)),
            // It begins with what the wait before was late by.
            At::Next => times.filter(|&x| x != 1.0).map(|x| (wait + if was == At::Next && now > last[0] { grown } else { before } * (x - 1.0)).max(MARK)),
            At::Else | At::Ready | At::Still => {
                self.ours = false;
                self.free(f, took)
            }
        };
        (at, self.wrote(write))
    }

    fn wrote(&mut self, write: Option<f32>) -> Option<f32> {
        if let (Some(to), Some(last)) = (write, &mut self.last) {
            last[2] = to;
            self.low = to < 0.0;
        }
        write
    }

    /// The wait after a shot goes on, by `grown`; `more`: so much longer it is to be, as the multiplier
    /// is another now.
    fn wait(&mut self, at: At, f: &Frame, grown: f32, more: f32) -> (At, Option<f32>) {
        self.at = at;
        self.left += more - grown;
        // Once more when the mod is switched off.
        let ours = self.ours;
        self.ours &= self.times.is_some();
        let write = ours.then(|| self.put(f)).filter(|to| {
            let ahead = f.times[2] - to;
            // Not back from where it nearly was over.
            ahead.abs() > 2.0 * SAME && !(ahead > 0.0 && *to >= f.gap * MOST)
        });
        (at, self.wrote(write))
    }

    /// Where the wait is to be now.
    fn put(&self, f: &Frame) -> f32 {
        let to = (f.gap - self.left).clamp(-LONGEST, f.gap * MOST);
        if to < MARK && self.below == Some(false) { MARK } else { to }
    }

    /// A negative time set by the mod is removed once it is no longer the wait after a shot (for example, during a
    /// reload). One not set by the mod is kept: a mod with fire modes may use it to keep the gun from firing.
    fn free(&mut self, f: &Frame, took: f32) -> Option<f32> {
        self.left -= took;
        let [now, ready, wait] = f.times;
        // What waits has waited for as long as it is in that state, but for the mod.
        let to = if ready > 0.0 { f.gap - self.left } else { now };
        (self.low && wait < 0.0).then_some(to.min(f.gap * MOST)).filter(|to| *to > wait + SAME)
    }

    /// What the timer does now, and how much it has gone on by since the frame before.
    /// `strokes`: it may be a gun with a pump. With another one, what comes after the wait is a reload.
    fn what(&self, [then, was_ready, left]: [f32; 3], f: &Frame, before: f32, strokes: bool) -> (At, f32) {
        let [now, ready, wait] = f.times;
        let longest = f.dt.max(before) + EVEN;
        let same = |a: f32, b: f32| (a - b).abs() < SAME;
        // How far that is from what a frame takes. The game often goes by the frame before.
        let off = |t: f32| [f.dt, before, f.game].iter().filter(|d| (0.001..1.0).contains(*d)).map(|d| (t - d).abs()).fold(1.0, f32::min);
        // Since the frame before, if the wait after a shot was over in this one.
        let over = now + f.gap - left;
        if ready > 0.0 {
            let shot = ready == now
                && wait == 0.0
                && match self.at {
                    // With no rounds left the state after a shot runs on, and is no shot.
                    At::Shot => ready <= longest && off(over) < off(now - then),
                    // Fired by a pull that was kept. The stroke went faster, so it can be over by more than a frame.
                    At::Next => true,
                    // Out of a wait: a wait that is over may continue to run until the trigger is pulled.
                    _ if was_ready == 0.0 => ready <= longest || (0.0..=longest).contains(&over),
                    // Out of being ready: that begins anew then.
                    _ => ready <= longest && (was_ready != then || left != 0.0 || off(now) < off(now - then)),
                };
            return if shot { (At::Shot, if matches!(self.at, At::Shot | At::Wait) { over } else { now }) } else { (At::Ready, 0.0) };
        }
        let begins = strokes && same(wait, now) && (now <= longest || self.at == At::Next);
        match self.at {
            At::Shot if same(wait - left, now) => (At::Wait, now),
            At::Wait | At::Next if now >= then && same(wait - left, now - then) => (self.at, now - then),
            At::Shot | At::Wait if begins && left + longest >= f.gap => (At::Next, now),
            At::Next if begins => (At::Next, now),
            _ => (At::Else, 0.0),
        }
    }

    /// A shot in this frame: how long the next one is to wait. `own`: the gap as it is to be.
    fn shot(&mut self, kind: &mut Kind, f: &Frame, was: At, grown: f32, own: f32) {
        if self.on && matches!(was, At::Shot | At::Wait) {
            kind.runs = kind.runs.saturating_add(1);
            kind.held |= kind.runs >= 2;
        } else {
            kind.runs = 0;
            if was == At::Ready {
                kind.pulls = kind.pulls.saturating_add(1);
            }
        }
        self.on = f.held;
        self.row += 1;
        self.left = match self.times {
            // The game begins at nothing.
            None => own,
            Some(_) if kind.single() && was != At::Next => self.single(own, f.dt),
            Some(_) => {
                let late = match was {
                    // Out of a wait set by the mod: taken from the mod's own count, as that wait may have been set short of its
                    // end. If it was over before this frame, the trigger was pulled in this frame.
                    At::Shot | At::Wait => grown - self.left.max(0.0),
                    At::Next => f.times[1],
                    // The trigger was pulled at some point during this frame.
                    _ => f.times[1] * 0.5,
                };
                own - late.clamp(0.0, own)
            }
        };
        if self.times.is_some() && !kind.single() && self.bursts.is_some_and(|n| self.row <= n) {
            self.left = self.left.max(SPARE * f.dt.max(f.game) + EVEN);
        }
    }

    /// The pull came at some time in this frame, so perhaps right at its start: the next may
    /// come a gap after that, and the weapon has to be ready a frame before the game sees it
    /// (see Fire Rate Fix).
    fn single(&mut self, own: f32, dt: f32) -> f32 {
        let frame = f64::from(dt);
        self.next = self.next.max(self.time - frame) + f64::from(own);
        ((self.next - frame - self.time) as f32 - EVEN).min(own)
    }

    /// A wait was put below nothing: whether the game went on from there.
    fn is_below_kept(&mut self, [_, _, left]: [f32; 3], f: &Frame, at: At, before: f32) {
        if left >= 0.0 || !matches!(self.at, At::Shot | At::Wait) || self.below.is_some() {
            return;
        }
        let frame = f.dt.max(before) + EVEN;
        if at == At::Wait {
            self.below = Some(true);
        } else if at == At::Shot && left + frame * 1.5 < f.gap || at == At::Else && f.times[2] >= 0.0 && f.times[2] <= frame {
            self.lost += 1;
            self.below = (self.lost >= SURE).then_some(false);
        }
    }
}

/// Long tests: an in-game recording frame by frame, and any other player actions at random.
#[cfg(all(test, feature = "long"))]
#[path = "../test/long.rs"]
mod long;

#[cfg(test)]
mod tests {
    use super::*;

    /// Behaviour of an automatic gun when the trigger is released. The game uses the first of these
    /// (recorded in game); the mod also works with the others.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum LetGo {
        /// The wait runs to its end, and then the gun is ready, as a pistol is.
        Ready,
        /// The wait runs on past its end until the next pull.
        Past,
        /// Right after a shot, the state of the shot runs on, and the wait begins with the next pull.
        Stays,
    }
    const LET_GO: [LetGo; 3] = [LetGo::Ready, LetGo::Past, LetGo::Stays];

    /// The game's own behaviour, as measured in game (five guns that fire once per pull, frame by
    /// frame); details that are not known are selectable here.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum State {
        Ready,
        Fired,
        Wait,
        Stroke(usize),
        Load,
    }
    #[derive(Clone, Debug)]
    struct Gun {
        gap: f32,
        automatic: bool,
        size: u32,
        /// The stroke of a pump: more waits, unless that was the last shell. A pull that begins in them is kept.
        strokes: &'static [f32],
        /// Whether the game goes on from a time below nothing.
        keeps: bool,
        let_go: LetGo,
        /// With no rounds left an automatic gun gets ready as ever, and is loaded a moment later (so it is
        /// in the game); or the state after the shot runs on, for so long, and then it is loaded.
        lingers: Option<f32>,
        state: State,
        t: [f32; 3],
        rounds: u32,
        was: bool,
        queued: bool,
    }
    const LOAD: f32 = 2.0;
    impl Gun {
        fn new(gap_ms: f32, automatic: bool, size: u32) -> Self {
            Self { gap: gap_ms / 1000.0, automatic, size, strokes: &[], keeps: true, let_go: LetGo::Ready, lingers: None, state: State::Ready, t: [3.0, 3.0, 0.0], rounds: size, was: false, queued: false }
        }
        /// The timer's turn in a frame. Whether the gun fires in it.
        fn turn(&mut self, dt: f32, held: bool) -> bool {
            let pull = held && !self.was;
            self.was = held;
            if !self.keeps {
                self.t[2] = self.t[2].max(0.0);
            }
            match self.state {
                State::Ready if self.rounds > 0 && (pull || self.automatic && held) => return self.fire(dt),
                State::Ready if self.rounds == 0 && self.t[1] > 0.1 => return self.load(dt),
                State::Ready => {
                    self.t[0] += dt;
                    self.t[1] += dt;
                    return false;
                }
                State::Fired if self.automatic => {
                    let runs_on = self.rounds == 0 && self.lingers.is_some();
                    if runs_on && self.lingers.is_some_and(|l| self.t[0] >= l) {
                        return self.load(dt);
                    } else if runs_on || self.let_go == LetGo::Stays && !held {
                        self.t[0] += dt;
                        self.t[1] += dt;
                        return false;
                    }
                }
                _ => {}
            }
            if self.state == State::Fired {
                // What is in the wait stays there.
                (self.t[0], self.t[1], self.state, self.queued) = (0.0, 0.0, State::Wait, false);
            }
            if matches!(self.state, State::Stroke(_)) {
                self.queued |= pull;
            }
            self.t[0] += dt;
            self.t[2] += dt;
            loop {
                let (long, next) = match self.state {
                    State::Load => (LOAD, None),
                    State::Stroke(n) => (self.strokes[n], Some(n + 1)),
                    _ => (self.gap, Some(0)),
                };
                let over = self.t[2] - long;
                if over < 0.0 || self.state == State::Wait && self.automatic && self.let_go == LetGo::Past && !held && self.rounds > 0 {
                    return false;
                }
                if let Some(n) = next.filter(|&n| n < self.strokes.len() && self.rounds > 0) {
                    (self.state, self.t) = (State::Stroke(n), [over, 0.0, over]);
                    continue;
                }
                if self.state == State::Load {
                    self.rounds = self.size;
                }
                if (self.automatic && held || self.queued) && self.rounds > 0 {
                    return self.fire(over.max(1e-6));
                }
                (self.t[1], self.t[2], self.state) = (over.max(1e-6), 0.0, State::Ready);
                return false;
            }
        }
        fn fire(&mut self, over: f32) -> bool {
            (self.state, self.t) = (State::Fired, [over, over, 0.0]);
            self.rounds -= 1;
            true
        }
        fn load(&mut self, dt: f32) -> bool {
            // What is in the wait stays there here too.
            (self.state, self.t) = (State::Load, [dt, 0.0, self.t[2] + dt]);
            false
        }
    }

    struct Dice(u64);
    impl Dice {
        /// 0 to 1.
        fn one(&mut self) -> f64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 40) as f64 / (1u64 << 24) as f64
        }
        fn pick(&mut self, n: usize) -> usize {
            (self.one() * n as f64) as usize % n
        }
    }

    /// Another mod: its turn is before this one's or after it; it holds the gun now, by the timer (far below nothing,
    /// or at nothing), or by letting go of the trigger, which this mod sees or not.
    #[derive(Clone, Copy)]
    struct Other {
        first: bool,
        /// Maximum number of shots, counted from shot `from` on, for as long as the trigger is pulled.
        burst: usize,
        from: usize,
        pulled: bool,
        below: bool,
        by_timer: bool,
        seen: bool,
        /// It goes by the rounds: what is fired in a frame it sees in the next one. So does SELECTOR.
        late: bool,
    }

    impl Other {
        fn holds(&self, shots: usize) -> bool {
            self.pulled && shots - self.from >= self.burst
        }
    }

    /// The game with the mod in it.
    struct Game {
        other: Option<Other>,
        /// How many shots SELECTOR knew of before the last frame, and now; and whether one was in the last frame.
        known: [usize; 2],
        fired: bool,
        gun: Gun,
        drive: Drive,
        kind: Kind,
        plan: Option<f32>,
        dice: Dice,
        /// ms: now; how long the frames are, and how long the last was.
        clock: f64,
        frame: f64,
        last: f64,
        /// How often a frame goes by without the mod (0 to 1).
        skips: f64,
        /// The gun has fired since the mod last looked: when.
        word: Option<u32>,
        shots: Vec<f64>,
        writes: Vec<(f64, f32, State)>,
        since: u32,
        /// The mod told a shot that was none, or did not see one.
        wrong: u32,
        missed: u32,
    }
    impl Game {
        fn new(gun: Gun, plan: Option<f32>, fps: f64) -> Self {
            let kind = if gun.automatic { Kind::AUTOMATIC } else { Kind::default() };
            let frame = 1000.0 / fps;
            let mut g = Self { other: None, known: [0; 2], fired: false, gun, drive: Drive::default(), kind, plan, dice: Dice(7), clock: 5_000_000.0, frame, last: frame, skips: 0.0, word: None, shots: vec![], writes: vec![], since: 0, wrong: 0, missed: 0 };
            g.run(300.0, |_| false);
            g
        }
        /// One frame of `ms`. The game goes by how long the frame before was, the mod sees this one.
        fn step(&mut self, ms: f64, held: bool) -> bool {
            let was = self.clock as u32;
            self.since += 1;
            self.clock += ms;
            let game = std::mem::replace(&mut self.last, ms) as f32 / 1000.0;
            let pulled = held;
            let known = self.known[0];
            self.known[0] = self.known[1];
            let held = held && !self.other.is_some_and(|o| o.holds(if o.late { known } else { self.shots.len() }) && !o.by_timer);
            let shot = self.gun.turn(game, held);
            let held = if self.other.is_some_and(|o| !o.seen) { pulled } else { held };
            if shot {
                self.shots.push(self.clock);
                self.known[1] += usize::from(!self.fired);
            }
            self.fired = shot;
            self.others(true);
            if self.skips > 0.0 && self.dice.one() < self.skips {
                self.word = shot.then_some(self.clock as u32).or(self.word);
                self.missed += u32::from(shot);
                return shot;
            }
            let real = ms as f32 / 1000.0;
            let clock = (self.clock as u32 - was) as f32 / 1000.0;
            let f = Frame { times: self.gun.t, gap: self.gun.gap, dt: real.min(0.1).max(clock), real, game: 0.0, held, loads: self.gun.state == State::Load && self.gun.t[0] > 0.05, clock: self.clock as u32, word: std::mem::replace(&mut self.word, shot.then_some(self.clock as u32)), frames: std::mem::take(&mut self.since) };
            let new = self.drive.last.is_none();
            let (at, write) = self.drive.frame(&mut self.kind, self.plan, &f);
            self.wrong += u32::from(at == At::Shot && !shot);
            self.missed += u32::from(at != At::Shot && shot);
            // Switched off, nothing tells two shots in two frames that are as long from none.
            assert!(new || self.skips > 0.0 || self.other.is_some() || (at == At::Shot) == shot || at == At::Still && self.plan.is_none(), "{at:?}, and a shot: {shot}; {f:?}");
            if let Some(to) = write {
                assert!(to.is_finite() && (-LONGEST..=self.gun.gap.max(3.0)).contains(&to));
                self.writes.push((self.clock, to, self.gun.state));
                self.gun.t[2] = to;
            }
            self.others(false);
            shot
        }
        /// What another mod does to the timer, in its turn.
        fn others(&mut self, first: bool) {
            let Some(o) = self.other.filter(|o| o.by_timer && o.first == first) else { return };
            let holds = o.holds(self.shots.len());
            if holds && matches!(self.gun.state, State::Fired | State::Wait) {
                self.gun.t[2] = if o.below { -10.0 } else { 0.0 };
            } else if !holds && self.gun.t[2] < -5.0 {
                self.gun.t[2] = 0.0;
            }
        }
        /// For so many ms, with the trigger as `held` says by the ms since then.
        fn run(&mut self, ms: f64, held: impl Fn(f64) -> bool) -> usize {
            let (start, before) = (self.clock, self.shots.len());
            while self.clock - start < ms {
                let one = self.frame * (0.92 + 0.16 * self.dice.one());
                let at = self.clock + one - start;
                self.step(one, held(at));
            }
            self.shots.len() - before
        }
        fn rate(&self) -> f64 {
            rate(&self.shots)
        }
    }
    fn rate(s: &[f64]) -> f64 {
        (s.len() - 1) as f64 * 1000.0 / (s[s.len() - 1] - s[0])
    }

    const FPS: [f64; 9] = [15.0, 20.0, 29.0, 30.0, 40.0, 43.0, 60.0, 90.0, 144.0];

    #[test]
    fn as_fast_as_it_is_told() {
        for gap in [55.0, 63.2, 75.0, 100.0, 270.0] {
            for fps in FPS {
                for times in [0.5, 0.75, 1.0, 1.5, 3.0] {
                    let mut g = Game::new(Gun::new(gap, true, 1000), Some(times), fps);
                    g.run(9000.0, |_| true);
                    let right = f64::min(1000.0 / f64::from(gap) * f64::from(times), fps);
                    assert!((g.rate() / right - 1.0).abs() < 0.02, "{gap} ms x{times} at {fps}: {}, not {right}", g.rate());
                }
            }
        }
    }

    /// Observed in game: about one frame in a hundred was not processed by the mod.
    #[test]
    fn a_frame_without_the_mod_does_no_harm() {
        for fps in FPS {
            for times in [0.5, 1.0, 1.5] {
                let mut g = Game::new(Gun::new(63.2, true, 1000), Some(times), fps);
                g.skips = 0.01;
                g.run(20_000.0, |_| true);
                let right = f64::min(15.82 * f64::from(times), fps);
                assert!((g.rate() / right - 1.0).abs() < 0.03, "x{times} at {fps}: {}, not {right}", g.rate());
                // Not known is only one more if two of them go by in a row.
                assert!(g.wrong == 0 && g.missed - g.drive.missed <= g.missed / 20 + 1, "{} {} {}", g.missed, g.wrong, g.drive.missed);
            }
        }
    }

    #[test]
    fn switched_off_it_only_looks() {
        for fps in FPS {
            for let_go in LET_GO {
                let mut g = Game::new(Gun { let_go, ..Gun::new(63.2, true, 30) }, None, fps);
                g.run(9000.0, |t| t % 3000.0 < 2500.0);
                assert!(g.writes.is_empty() && g.shots.len() > 30);
            }
        }
    }

    /// Magazines are emptied with the trigger held throughout: the reload time is unchanged.
    #[test]
    fn loading_is_left_alone() {
        for (lingers, let_go) in [None, Some(0.0), Some(0.3)].into_iter().flat_map(|l| LET_GO.map(|g| (l, g))) {
            for fps in FPS {
                for p in [Some(1.0), Some(3.0), Some(0.5), None] {
                    let mut g = Game::new(Gun { lingers, let_go, ..Gun::new(63.2, true, 6) }, p, fps);
                    let (mut began, mut loaded) = (None, 0);
                    let mut was = g.gun.state;
                    for _ in 0..(40.0 * fps) as u32 {
                        g.step(1000.0 / fps, true);
                        if g.gun.state == State::Load && was != State::Load {
                            began = Some(g.clock);
                            // It does not begin later than without the mod, or only by as much as the shots are slower.
                            let since = g.clock - g.shots[g.shots.len() - 1];
                            let gap = 63.2 / f64::from(p.unwrap_or(1.0));
                            let most = lingers.map_or(gap + 100.0, |l| f64::from(l) * 1000.0) + 4500.0 / fps;
                            assert!(since < most, "{p:?} at {fps}, {lingers:?}: {since} ms until it is loaded, {most} at most");
                        } else if was == State::Load && g.gun.state != State::Load {
                            let took = g.clock - began.take().unwrap();
                            // Off by what the mod had put into the wait at the last shot: a gap at most.
                            assert!((took - 2000.0).abs() < 2200.0 / fps + 1.0 + 63.2, "{p:?} at {fps}: {took} ms");
                            loaded += 1;
                        }
                        was = g.gun.state;
                    }
                    // Held only until the game reports the reload, which happens slightly late here; the value set
                    // below zero is then reverted.
                    let touched = g.writes.iter().filter(|w| w.2 == State::Load).count();
                    assert!(loaded > 3 && touched <= loaded * (fps as usize / 20 + 3), "{p:?} at {fps}: {loaded}, {touched}");
                }
            }
        }
    }

    #[test]
    fn where_nothing_below_nothing_is_kept() {
        for fps in [20.0, 30.0, 60.0, 144.0] {
            let gun = Gun { keeps: false, ..Gun::new(63.2, true, 10_000) };
            let mut g = Game::new(gun, Some(0.5), fps);
            g.run(9000.0, |_| true);
            assert_eq!(g.drive.below(), Some(false));
            // The first three were too early.
            let rate = rate(&g.shots[4..]);
            assert!((rate / 7.91 - 1.0).abs() < 0.02, "{fps}: {rate}");
        }
        let mut g = Game::new(Gun::new(63.2, true, 10_000), Some(0.5), 60.0);
        g.run(900.0, |_| true);
        assert_eq!(g.drive.below(), Some(true));
    }

    /// Pulls every `every` ms: how many of them fired, and how many shots a second.
    fn pulls(gap: f32, times: f32, fps: f64, every: f64) -> (f64, f64) {
        let mut g = Game::new(Gun::new(gap, false, 10_000), Some(times), fps);
        g.kind = Kind::SINGLE;
        let shots = g.run(every * 200.0, |t| t % every < every * 0.6);
        (shots as f64 / 200.0, g.rate())
    }

    #[test]
    fn a_pistol_fires_at_every_pull_in_time() {
        for fps in [20.0, 24.0, 30.0, 47.0, 60.0, 144.0] {
            assert!(pulls(160.0, 1.0, fps, 180.0).0 > 0.96, "{fps}: {:?}", pulls(160.0, 1.0, fps, 180.0));
        }
        // Faster than it could.
        for fps in [30.0, 47.0, 60.0, 144.0] {
            assert!(pulls(160.0, 1.5, fps, 125.0).0 > 0.96, "{fps}: {:?}", pulls(160.0, 1.5, fps, 125.0));
            assert!(pulls(160.0, 1.0, fps, 125.0).1 < 1000.0 / 160.0 * 1.02);
            assert!(pulls(160.0, 0.5, fps, 125.0).1 < 1000.0 / 320.0 * 1.02);
        }
    }

    #[test]
    fn the_stroke_of_a_pump_goes_with_it() {
        const STROKES: &[f32] = &[0.2, 0.1];
        for fps in [20.0, 60.0, 144.0] {
            for times in [0.5, 1.0, 1.5, 3.0] {
                let right = 630.0 / f64::from(times);
                // A click whenever it is ready.
                let mut g = Game::new(Gun { strokes: STROKES, ..Gun::new(330.0, false, 10_000) }, Some(times), fps);
                let mut held = false;
                for _ in 0..(30.0 * fps) as u32 {
                    held = !held && g.gun.state == State::Ready;
                    g.step(1000.0 / fps, held);
                }
                // Up to three additional frames until the trigger is clicked and released; the last frame of each
                // stroke runs at the game's own pace, and the gun is ready two frames early.
                let took = 1000.0 / g.rate();
                assert!(took > right - 1000.0 / fps * 2.5 - 5.0 && took < right + 1000.0 / fps * 4.0, "x{times} at {fps}: {took}, not {right}");
                // Clicks all the time: each shot comes of one that was too early.
                let mut g = Game::new(Gun { strokes: STROKES, ..Gun::new(330.0, false, 10_000) }, Some(times), fps);
                let every = f64::max(60.0, 2200.0 / fps);
                g.run(30_000.0, |t| t % every < every * 0.5);
                let took = 1000.0 / g.rate();
                assert!(took > right - 1000.0 / fps * 2.5 - 5.0 && took < right + every + 1000.0 / fps * 2.0, "x{times} at {fps}, kept: {took}, not {right}");
            }
        }
    }

    /// The multiplier changes in a frame in which the timer stands still: that is not lost.
    #[test]
    fn a_change_while_nothing_moves() {
        let mut g = Game::new(Gun::new(330.0, true, 1000), Some(0.1), 60.0);
        g.run(100.0, |_| true);
        assert_eq!((g.shots.len(), g.gun.state), (1, State::Wait));
        g.plan = Some(1.0);
        let still = Frame { times: g.gun.t, gap: g.gun.gap, dt: 0.0167, real: 0.0167, game: 0.0, held: true, loads: false, clock: g.clock as u32, word: None, frames: 1 };
        assert_eq!(g.drive.frame(&mut g.kind, g.plan, &still), (At::Still, None));
        let from = g.clock;
        g.run(600.0, |_| true);
        assert!(g.shots[1] - from < 330.0, "{} ms", g.shots[1] - from);
    }

    #[test]
    fn what_kind_it_is() {
        let mut g = Game::new(Gun::new(160.0, false, 100), Some(1.0), 60.0);
        g.run(1000.0, |t| t % 250.0 < 100.0);
        assert!(g.kind.single());
        // One that fires as long as the trigger is held, and is not known.
        let mut g = Game::new(Gun::new(80.0, true, 100), Some(1.0), 60.0);
        g.kind = Kind::default();
        g.run(1000.0, |t| t % 250.0 < 50.0);
        g.run(300.0, |_| true);
        assert!(!g.kind.single() && g.kind.held);
    }

    /// It comes to hand, and the frame in which it gets ready looks like a shot: that is taken back,
    /// and what was written for it is no harm.
    #[test]
    fn a_gun_that_comes_to_hand() {
        for times in [0.5, 1.0, 3.0] {
            let mut g = Game::new(Gun::new(63.2, true, 100_000), Some(times), 60.0);
            for i in 1..=20 {
                // Drawn for half a second, with the trigger pulled already.
                g.drive = Drive { wrong: g.drive.wrong, ..g.drive.anew() };
                let f = |g: &mut Game, t: [f32; 3]| {
                    let f = Frame { times: t, gap: 0.0632, dt: 0.0167, real: 0.0167, game: 0.0, held: true, loads: false, clock: 0, word: None, frames: 1 };
                    g.drive.frame(&mut g.kind, g.plan, &f)
                };
                f(&mut g, [0.4, 0.0, 0.0]);
                f(&mut g, [0.4167, 0.0, 0.0]);
                let (at, to) = f(&mut g, [0.0167, 0.0167, 0.0]);
                assert_eq!(at, At::Shot);
                (g.gun.t, g.gun.state) = ([0.0167, 0.0167, to.unwrap()], State::Ready);
                let shots = g.shots.len();
                g.run(2000.0, |_| true);
                let right = f64::min(1000.0 / 63.2 * f64::from(times), 60.0);
                assert!((rate(&g.shots[shots..]) / right - 1.0).abs() < 0.03, "x{times}: {}, not {right}", rate(&g.shots[shots..]));
                assert_eq!(g.drive.wrong, i);
                g.run(300.0, |_| false);
            }
            assert!(g.kind.held);
        }
    }

    /// Another mod with fire modes is present: one shot per pull, or bursts of three. How such a mod implements
    /// this is unspecified, so all conceivable variants are covered: it releases the trigger for the player, with
    /// this mod detecting that or not; or it blocks the gun through the same timer, far below zero or exactly at
    /// zero, before this mod or after it. The other mod sets the number of shots, this mod the rate within a burst.
    #[test]
    fn along_with_fire_modes() {
        for (way, first, burst) in (0..4).flat_map(|w| [(w, true, 1), (w, false, 1), (w, true, 3), (w, false, 3)]) {
            for fps in [20.0, 30.0, 60.0, 144.0] {
                // At nothing, and before this mod: that is what the game itself has there at a shot. It is held a
                // frame later, which is too late where every frame has a shot.
                if way == 3 && first && fps < 60.0 {
                    continue;
                }
                for times in [0.75, 1.0, 1.5, 2.0] {
                    let mut g = Game::new(Gun::new(63.2, true, 100_000), Some(times), fps);
                    let (mut pulls, mut all) = (0, Vec::new());
                    for _ in 0..25 {
                        let from = g.shots.len();
                        for (long, pulled) in [(900.0, true), (400.0, false)] {
                            let until = g.clock + long;
                            while g.clock < until {
                                let ms = g.frame * (0.92 + 0.16 * g.dice.one());
                                g.other = Some(Other { first, burst, from, pulled, below: way == 2, by_timer: way >= 2, seen: way == 0, late: false });
                                g.step(ms, pulled);
                            }
                        }
                        pulls += 1;
                        all.push(g.shots[from..].to_vec());
                    }
                    let right = f64::min(15.82 * f64::from(times), fps);
                    assert_eq!(all.iter().map(Vec::len).sum::<usize>(), pulls * burst, "way {way}, first {first}, {burst} at {fps}, x{times}");
                    if burst > 1 {
                        let mean = all.iter().map(|b| (b[2] - b[0]) / 2.0).sum::<f64>() / all.len() as f64;
                        // Three shots: to half a frame.
                        assert!((mean - 1000.0 / right).abs() < 550.0 / fps + 2.0, "way {way}, first {first}, at {fps}, x{times}: {mean} ms");
                    }
                }
            }
        }
    }

    /// SELECTOR 1.1.0 withholds the trigger from the game once enough rounds are gone, detected one frame late.
    /// At 20 frames per second it fired two instead of one, as this mod placed the second in the very next frame.
    #[test]
    fn along_with_selector() {
        for (seen, burst) in [(true, 1), (false, 1), (true, 3), (false, 3), (true, 2), (true, 5)] {
            for fps in [15.0, 20.0, 30.0, 60.0, 144.0] {
                for times in [0.75, 1.0, 1.5, 2.0, 3.0] {
                    for gap in [50.0, 63.2, 100.0] {
                        let mut g = Game::new(Gun::new(gap, true, 100_000), Some(times), fps);
                        // What its ini says of bursts; a gun set to single shots fires one all the same.
                        g.drive.bursts = Some(if burst == 1 { 3 } else { burst as u32 });
                        for _ in 0..20 {
                            let (from, known) = (g.shots.len(), g.known[1]);
                            for (long, pulled) in [(1500.0, true), (300.0, false)] {
                                let until = g.clock + long;
                                while g.clock < until {
                                    let ms = g.frame * (0.92 + 0.16 * g.dice.one());
                                    g.other = Some(Other { first: true, burst, from: known, pulled, below: false, by_timer: false, seen, late: true });
                                    g.step(ms, pulled);
                                }
                            }
                            assert_eq!(g.shots.len() - from, burst, "at {fps}, x{times}, {gap} ms, the mod sees it: {seen}");
                        }
                        // Full auto is as fast as ever.
                        g.other = None;
                        g.run(9000.0, |_| true);
                        let shots = &g.shots[g.shots.len() - 60..];
                        let right = f64::min(1000.0 / f64::from(gap) * f64::from(times), fps);
                        assert!((rate(shots) / right - 1.0).abs() < 0.03, "at {fps}, x{times}, {gap} ms: {}, not {right}", rate(shots));
                    }
                }
            }
        }
    }

    /// Any player actions in any order: the gun is never left blocked, and nothing except the wait after
    /// a shot is extended.
    #[test]
    fn nothing_stays_blocked() {
        let plans = [None, Some(1.0), Some(1.5), Some(3.0), Some(0.5), Some(0.75), Some(1.1), Some(10.0), Some(0.1)];
        for seed in 0..1500u64 {
            let mut dice = Dice(seed * 7919 + 1);
            let gap = [55.0, 63.2, 75.0, 100.0, 330.0][dice.pick(5)];
            let fps = [16.0, 20.0, 30.0, 45.0, 60.0, 120.0, 240.0][dice.pick(7)];
            let let_go = LET_GO[dice.pick(3)];
            let gun = Gun { lingers: [None, Some(0.0), Some(0.2)][dice.pick(3)], let_go, ..Gun::new(gap, true, [3, 6, 30][dice.pick(3)]) };
            let mut g = Game::new(gun, plans[dice.pick(9)], fps);
            g.skips = [0.0, 0.0, 0.02][dice.pick(3)];
            for _ in 0..60 {
                match dice.pick(8) {
                    0 => g.plan = plans[dice.pick(9)],
                    1 => _ = g.step([1.0, 90.0, 180.0][dice.pick(3)], dice.pick(2) == 0),
                    // The gun is put away and taken out again.
                    2 => {
                        g.skips = f64::max(g.skips, 1e-9); // its first frame may be a shot
                        g.drive = g.drive.anew();
                    }
                    n => {
                        let long = [20.0, 60.0, 150.0, 700.0][dice.pick(4)];
                        g.run(long, |_| n % 2 == 0);
                    }
                }
            }
            g.skips = 0.0;
            // The next pull fires at once, however slow the gun was made.
            for _ in 0..6 {
                g.run(3600.0, |_| false);
                if g.gun.state == State::Load {
                    g.run(2300.0, |_| false);
                }
                assert!(g.gun.state != State::Load && g.gun.t[2] >= 0.0, "seed {seed}: {:?}", g.gun);
                g.gun.rounds = 30;
                let before = g.clock;
                // Where the wait only begins with the pull, it is the gun's own.
                let own = if g.gun.state == State::Fired { f64::from(gap) } else { 0.0 };
                g.run(1000.0 / fps * 3.0 + own, |_| true);
                let first = g.shots.iter().find(|&&s| s > before).map(|s| s - before);
                assert!(first.is_some_and(|t| t < 1000.0 / fps * 1.3 + 1.0 + own * 1.1), "seed {seed}, {:?} at {fps}: {first:?} {let_go:?}", g.plan);
            }
            // Values below zero occur only in the wait after a shot, and in a reload until the game
            // reports it: never for long.
            let below: Vec<f64> = g.writes.iter().filter(|w| w.1 < 0.0 && w.2 == State::Load).map(|w| w.0).collect();
            let long = below.windows(2).fold((0.0f64, 0.0f64), |(all, now), w| {
                let now = if w[1] - w[0] < 100.0 { now + w[1] - w[0] } else { 0.0 };
                (all.max(now), now)
            });
            assert!(long.0 < 240.0 + 3000.0 / fps, "seed {seed}: {long:?}");
        }
    }
}
