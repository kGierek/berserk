//! For the log: how fast a gun fired, and how fast it should have.

/// The shots fired with one gun, until a pause in firing.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    /// Pulls of the trigger; those that had a shot; whether this one has.
    pulls: u32,
    fired: u32,
    pull_fired: bool,
    /// The shots: ms of the game's clock, how long until the next one should come (ms), and whether that
    /// was at a new pull.
    shots: Vec<(u32, f64, bool)>,
    new: bool,
    frames: u32,
    /// The frame and the time (ms) of the first shot and of the last.
    span: Option<((u32, f64), (u32, f64))>,
    /// When there was a shot or a pull last (ms).
    busy: f64,
}

/// What there is to tell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    pub shots: usize,
    pub pulls: u32,
    pub fired: u32,
    /// Shots a second and what they should have been: while the trigger was held on, or over all.
    pub rate: f64,
    pub right: f64,
    pub held: bool,
    pub fps: f64,
    /// ms from shot to shot; at a new pull with a minus.
    pub gaps: Vec<i32>,
}

impl Tally {
    /// A frame at `at` (ms). `pulled`: the trigger went down; `shot`: the gun says that it fired at that
    /// time (ms of the game's clock), and the next one should come so many ms after it.
    pub fn frame(&mut self, at: f64, pulled: bool, shot: Option<(u32, f64)>) {
        self.frames += 1;
        if pulled {
            (self.busy, self.new, self.pull_fired) = (at, true, false);
            self.pulls += 1;
        }
        if let Some((ms, next)) = shot {
            self.busy = at;
            self.fired += u32::from(!std::mem::replace(&mut self.pull_fired, true));
            self.shots.push((ms, next, std::mem::take(&mut self.new)));
            let here = (self.frames, at);
            self.span = Some((self.span.map_or(here, |s| s.0), here));
        }
    }

    /// How long (ms) the player has been idle.
    pub fn idle(&self, at: f64) -> f64 {
        if self.shots.is_empty() && self.pulls == 0 { 0.0 } else { at - self.busy }
    }

    pub fn end(&mut self) -> Option<Told> {
        let t = std::mem::take(self);
        let ((from, start), (to, end)) = t.span?;
        let gaps: Vec<(i32, f64, bool)> = t.shots.windows(2).map(|w| (w[1].0.wrapping_sub(w[0].0) as i32, w[0].1, w[1].2)).collect();
        // Excludes the time spent reloading with the trigger pulled.
        let soon = |g: &&(i32, f64, bool)| f64::from(g.0) < g.1 * 2.5 + 250.0;
        let held: Vec<_> = gaps.iter().filter(|g| !g.2).filter(soon).collect();
        let some = if held.is_empty() { gaps.iter().filter(soon).collect() } else { held };
        let (took, right): (f64, f64) = some.iter().fold((0.0, 0.0), |a, g| (a.0 + f64::from(g.0), a.1 + g.1));
        let per = |ms: f64| if ms > 0.0 { some.len() as f64 * 1000.0 / ms } else { 0.0 };
        Some(Told {
            shots: t.shots.len(),
            pulls: t.pulls,
            fired: t.fired,
            rate: per(took),
            right: per(right),
            held: some.iter().any(|g| !g.2),
            fps: if end > start { f64::from(to - from) * 1000.0 / (end - start) } else { 0.0 },
            gaps: gaps.iter().map(|g| if g.2 { -g.0 } else { g.0 }).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_magazine() {
        let mut t = Tally::default();
        t.frame(0.0, true, None);
        for i in 0..30u32 {
            t.frame(f64::from(i + 1) * 50.0, false, Some((1000 + i * 50, 42.0)));
        }
        assert_eq!(t.idle(1600.0), 100.0);
        let told = t.end().unwrap();
        assert_eq!((told.shots, told.pulls, told.fired, told.held, told.gaps), (30, 1, 1, true, vec![50; 29]));
        assert!((told.rate - 20.0).abs() < 0.01 && (told.right - 1000.0 / 42.0).abs() < 0.01 && (told.fps - 20.0).abs() < 0.01);
        assert_eq!((t.end(), t.idle(1e9)), (None, 0.0));
    }

    #[test]
    fn clicks() {
        // Every 200 ms, one in five without a shot, and one reload.
        let (mut t, mut ms) = (Tally::default(), 5000);
        for i in 0..20u32 {
            ms += if i == 10 { 3000 } else { 200 };
            t.frame(f64::from(ms), true, None);
            t.frame(f64::from(ms) + 20.0, false, (i % 5 != 4).then_some((ms, 160.0)));
        }
        let told = t.end().unwrap();
        assert_eq!((told.shots, told.pulls, told.fired, told.held), (16, 20, 16, false));
        // 12 times 200 ms and twice 400 ms.
        assert!((told.rate - 14.0 * 1000.0 / 3200.0).abs() < 0.01 && (told.right - 6.25).abs() < 0.01, "{told:?}");
        assert!(told.gaps.contains(&-3200));
    }
}
