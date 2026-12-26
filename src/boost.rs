//! Boost from kills: every kill, and a headshot even more, makes the guns fire faster. After a while without a
//! kill the boost falls and finally ends. Time here is game time: it stops in the pause menu, and runs slowly
//! in slow motion and while the player is selecting a gun.

use crate::settings::Settings;

#[derive(Default)]
pub struct Boost {
    /// So much faster (0.3: 30%).
    pub now: f32,
    /// Time without a kill (ms), excluding the time during which the boost was held.
    idle: f64,
    /// Until then it is held and does not fall; whether that is only a step on its way down; and when this was last
    /// looked at (ms).
    held: f64,
    step: bool,
    /// The last step at which it stayed since the last kill (0 to 1).
    stood: Option<f32>,
    at: f64,
    /// Kills one soon after the other, and when the last one was.
    chain: u32,
    last: f64,
    /// When the last headshot or hit between the legs was.
    fine: Option<f64>,
}

impl Boost {
    /// Adds the given numbers of kills, of headshots among them, and of groin hits. `automatic`: with a gun that
    /// keeps firing, which makes such hits easy to repeat.
    pub fn add(&mut self, kills: u32, heads: u32, nuts: u32, automatic: bool, at: f64, s: &Settings) {
        let mut more = 0.0;
        for what in std::iter::repeat_n(s.head, heads as usize).chain(std::iter::repeat_n(s.nuts, nuts as usize)) {
            let again = self.fine.replace(at).is_some_and(|last| at - last <= f64::from(s.chain_time) * 1000.0);
            more += if automatic && again { what * s.again } else { what };
        }
        for _ in 0..kills {
            // Number of earlier kills in the same chain.
            let before = self.chain(at, s);
            if s.kill > 0.0 {
                more += s.kill + (s.chain * before as f32).min(s.chain_most);
            }
            (self.chain, self.last) = (before + 1, at);
        }
        if more > 0.0 {
            self.now = (self.now + more).min(s.most - 1.0);
            self.off_step();
            (self.idle, self.at, self.stood) = (0.0, at, None);
            // The reward for the most there is.
            if self.is_most(s) {
                self.hold(at, s.hold);
            }
        }
    }
    /// Number of kills in the current chain, as long as the chain lasts.
    pub fn chain(&self, at: f64, s: &Settings) -> u32 {
        if self.chain > 0 && at - self.last <= f64::from(s.chain_time) * 1000.0 && s.chain.min(s.chain_most).min(s.kill) > 0.0 { self.chain } else { 0 }
    }
    /// How much of the time for the next one is left (0 to 1).
    pub fn chain_left(&self, at: f64, s: &Settings) -> f32 {
        if self.chain(at, s) == 0 { 0.0 } else { 1.0 - ((at - self.last) / (f64::from(s.chain_time) * 1000.0).max(1.0)).clamp(0.0, 1.0) as f32 }
    }

    /// It does not fall for so long (s).
    fn hold(&mut self, at: f64, long: f32) {
        self.held = self.held.max(at + f64::from(long) * 1000.0);
    }
    /// The player incapacitated a ped that is still alive: this adds nothing, but holds the current boost briefly.
    /// Returns whether there is a boost to hold.
    pub fn down(&mut self, at: f64, s: &Settings) -> bool {
        let some = self.now > 0.0 && s.down > 0.0;
        if some {
            self.off_step();
            self.hold(at, s.down);
        }
        some
    }
    /// It does not only stay at a step any more: something else counts now.
    fn off_step(&mut self) {
        if std::mem::take(&mut self.step) {
            self.held = 0.0;
        }
    }
    /// To be called in every frame in which the player reloads, before `falls`: the boost does not fall then.
    pub fn loads(&mut self, at: f64) {
        if at > self.held {
            (self.held, self.step) = (at, false);
        }
    }

    /// In every frame; whether it is gone now.
    pub fn falls(&mut self, at: f64, s: &Settings) -> bool {
        if self.now <= 0.0 {
            return false;
        }
        let before = self.idle;
        self.idle += (at - self.at.max(self.held)).max(0.0);
        let long = (self.idle - before.max(f64::from(s.fall_after) * 1000.0)).max(0.0) / 1000.0;
        self.at = at;
        if at > self.held {
            self.step = false;
        }
        let was = self.full(s);
        // The fuller, the faster.
        self.now = (self.now - long as f32 * (s.fall.0 + (s.fall.1 - s.fall.0) * was)).min(s.most - 1.0);
        // On its way down it stays for a moment at every step that it comes past.
        if long > 0.0
            && s.step_hold > 0.0
            && let Some(&step) = s.steps.iter().filter(|&&step| was > step && self.full(s) <= step && self.stood.is_none_or(|s| step < s - 1e-4)).max_by(|a, b| a.total_cmp(b))
        {
            self.now = step * (s.most - 1.0);
            self.hold(at, s.step_hold);
            (self.step, self.stood) = (true, Some(step));
        }
        // Not a hair of it that nobody sees.
        let gone = self.now < 0.005 || s.reset > 0.0 && self.idle >= f64::from(s.reset) * 1000.0 || !s.enabled || s.kill.max(s.head).max(s.nuts) <= 0.0;
        if gone {
            (self.now, self.held, self.step) = (0.0, 0.0, false);
        }
        gone
    }

    /// Whether the boost is held now and does not fall: because of a player action, not merely at a step.
    pub fn is_held(&self, at: f64) -> bool {
        self.now > 0.0 && at <= self.held && self.held > 0.0 && !self.step
    }
    /// So long (ms) until it begins to fall after the last kill; None if it already did.
    pub fn falls_in(&self, at: f64, s: &Settings) -> Option<f64> {
        let left = f64::from(s.fall_after) * 1000.0 - self.idle;
        (self.now > 0.0 && left > 0.0 && s.fall.1 > 0.0).then(|| left + (self.held - at).max(0.0))
    }

    /// As full as it gets, as far as anybody can see.
    pub fn is_most(&self, s: &Settings) -> bool {
        self.now > 0.0 && self.full(s) > 0.995
    }

    /// Of the most there can be (0 to 1).
    pub fn full(&self, s: &Settings) -> f32 {
        if s.most > 1.0 { (self.now / (s.most - 1.0)).clamp(0.0, 1.0) } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made() -> Settings {
        crate::settings::Ini::open(None).now
    }
    /// Without chains and steps, and always as fast.
    fn plain() -> Settings {
        Settings { chain: 0.0, steps: vec![], fall: (0.1, 0.1), reset: 15.0, ..made() }
    }
    /// Frame by frame until then; what is left, and whether it went in between.
    fn until(b: &mut Boost, from: f64, to: f64, s: &Settings) -> (f32, bool) {
        let (mut at, mut gone) = (from, false);
        while at < to {
            at = (at + 16.7).min(to);
            gone |= b.falls(at, s);
        }
        (b.now, gone)
    }
    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.003
    }

    #[test]
    fn it_grows_falls_and_is_gone() {
        let s = Settings { kill: 0.1, head: 0.1, most: 2.0, fall_after: 5.0, fall: (0.1, 0.1), reset: 15.0, ..plain() };
        let mut b = Boost::default();
        assert!(!b.falls(0.0, &s));
        b.add(1, 0, 0, false, 1000.0, &s);
        b.add(2, 1, 0, false, 2000.0, &s);
        assert!(near(b.now, 0.4) && near(b.full(&s), 0.4), "{}", b.now);
        assert_eq!(until(&mut b, 2000.0, 7000.0, &s), (b.now, false));
        assert!(near(b.now, 0.4));
        // 10% a second from the fifth second on.
        assert!(near(until(&mut b, 7000.0, 9000.0, &s).0, 0.2));
        // Another kill: it does not fall for five seconds again.
        b.add(1, 0, 0, false, 9000.0, &s);
        assert!(near(until(&mut b, 9000.0, 14_000.0, &s).0, 0.3));
        let end = until(&mut b, 14_000.0, 17_100.0, &s);
        assert_eq!(end, (0.0, true));
        assert!(!b.falls(17_200.0, &s));
        // No more than the most, however many.
        b.add(40, 40, 0, false, 20_000.0, &s);
        assert_eq!((b.now, b.full(&s)), (1.0, 1.0));
    }

    #[test]
    fn it_is_gone_at_last() {
        // It falls so slowly that some of it would be left.
        let s = Settings { kill: 0.2, fall: (0.01, 0.01), fall_after: 1.0, reset: 6.0, ..plain() };
        let mut b = Boost::default();
        b.add(3, 0, 0, false, 0.0, &s);
        assert!(near(until(&mut b, 0.0, 5900.0, &s).0, 0.551));
        assert_eq!(until(&mut b, 5900.0, 6000.0, &s), (0.0, true));
        // Never, and it does not fall either.
        let s = Settings { fall: (0.0, 0.0), reset: 0.0, ..s };
        b.add(3, 0, 0, false, 10_000.0, &s);
        assert_eq!(until(&mut b, 10_000.0, 200_000.0, &s), (0.6, false));
        // Switched off in the midst of it.
        assert!(b.falls(200_001.0, &Settings { kill: 0.0, head: 0.0, nuts: 0.0, ..s }) && b.now == 0.0);
    }

    #[test]
    fn the_most_is_held() {
        let s = Settings { kill: 0.5, most: 2.0, fall_after: 5.0, fall: (0.1, 0.1), reset: 15.0, hold: 5.0, down: 3.0, ..plain() };
        let mut b = Boost::default();
        b.add(1, 0, 0, false, 0.0, &s);
        b.add(1, 0, 0, false, 1000.0, &s);
        // 5 s because it is at its most, and only then the 5 s before it falls.
        assert_eq!(until(&mut b, 1000.0, 11_000.0, &s), (1.0, false));
        assert!(near(until(&mut b, 11_000.0, 13_000.0, &s).0, 0.8));
        // Not at its most: no such reward.
        let mut b = Boost::default();
        b.add(1, 0, 0, false, 0.0, &s);
        assert!(near(until(&mut b, 0.0, 6000.0, &s).0, 0.4));
        // Off.
        let s = Settings { hold: 0.0, ..s };
        b.add(3, 0, 0, false, 6000.0, &s);
        assert!(near(until(&mut b, 6000.0, 12_000.0, &s).0, 0.9));
    }

    #[test]
    fn brought_down_holds_it_and_gives_nothing() {
        let s = Settings { kill: 0.5, most: 3.0, fall_after: 5.0, fall: (0.1, 0.1), reset: 7.0, hold: 5.0, down: 3.0, ..plain() };
        let mut b = Boost::default();
        assert!(!b.down(0.0, &s) && b.now == 0.0);
        b.add(1, 0, 0, false, 0.0, &s);
        assert!(near(until(&mut b, 0.0, 6000.0, &s).0, 0.4));
        assert!(b.down(6000.0, &s) && near(b.now, 0.4));
        assert!(near(until(&mut b, 6000.0, 9000.0, &s).0, 0.4));
        // A second one meanwhile does not add up.
        assert!(near(until(&mut b, 9000.0, 9500.0, &s).0, 0.35));
        // It goes on where it was, and so does the time until it is gone.
        assert!(!until(&mut b, 9500.0, 9900.0, &s).1 && until(&mut b, 9900.0, 10_100.0, &s) == (0.0, true));
        // Off.
        b.add(1, 0, 0, false, 20_000.0, &s);
        assert!(!b.down(20_000.0, &Settings { down: 0.0, ..s }));
    }

    #[test]
    fn only_headshots() {
        let s = Settings { kill: 0.0, head: 0.5, most: 3.0, ..plain() };
        let mut b = Boost::default();
        b.add(2, 0, 0, false, 0.0, &s);
        assert_eq!(b.now, 0.0);
        b.add(1, 1, 0, false, 0.0, &s);
        assert_eq!(b.now, 0.5);
        b.add(1, 0, 1, false, 0.0, &Settings { nuts: 0.25, ..s });
        assert_eq!(b.now, 0.75);
    }

    #[test]
    fn a_chain_gives_more() {
        let s = Settings { kill: 0.1, head: 0.05, chain: 0.03, chain_most: 0.12, chain_time: 5.0, most: 10.0, steps: vec![], ..made() };
        let mut b = Boost::default();
        // 10%, then 13, 16, 19, 22, and no more than that.
        let mut all = 0.0;
        for (n, more) in [0.1, 0.13, 0.16, 0.19, 0.22, 0.22, 0.22].into_iter().enumerate() {
            b.add(1, 0, 0, false, n as f64 * 4900.0, &s);
            all += more;
            assert!(near(b.now, all), "{n}: {} {all}", b.now);
            assert_eq!(b.chain(n as f64 * 4900.0, &s), n as u32 + 1);
        }
        let last = 6.0 * 4900.0;
        assert_eq!((b.chain(last + 5000.0, &s), b.chain(last + 5001.0, &s)), (7, 0));
        assert!(near(b.chain_left(last, &s), 1.0) && near(b.chain_left(last + 4000.0, &s), 0.2) && b.chain_left(last + 5001.0, &s) == 0.0);
        // Too late: from the beginning. Two at once are a chain too, and a headshot is on top.
        b.add(1, 0, 0, false, last + 5001.0, &s);
        assert!(near(b.now, all + 0.1) && b.chain(last + 5001.0, &s) == 1);
        let mut b = Boost::default();
        b.add(2, 1, 0, false, 0.0, &s);
        assert!(near(b.now, 0.1 + 0.13 + 0.05));
        // Off.
        let mut b = Boost::default();
        let s = Settings { chain: 0.0, ..s };
        (0..3).for_each(|n| b.add(1, 0, 0, false, f64::from(n), &s));
        assert!(near(b.now, 0.3) && b.chain(3.0, &s) == 0);
    }

    #[test]
    fn again_and_again_with_an_automatic_gun() {
        let s = Settings { kill: 0.1, head: 0.05, nuts: 0.15, again: 0.2, chain_time: 5.0, most: 10.0, ..plain() };
        let gives = |b: &mut Boost, heads, nuts, automatic, at| {
            let was = b.now;
            b.add(heads, heads, nuts, automatic, at, &s);
            ((b.now - was) * 1000.0).round()
        };
        // The first in full, then a fifth each, for groin hits and headshots alike, until there were none for a while.
        let mut b = Boost::default();
        assert_eq!([(1, 0, 0.0), (1, 0, 4000.0), (0, 1, 8000.0), (1, 0, 12_000.0), (1, 0, 17_001.0)].map(|(h, n, at)| gives(&mut b, h, n, true, at)), [150.0, 110.0, 30.0, 110.0, 150.0]);
        // Two at once.
        assert_eq!(gives(&mut Boost::default(), 2, 0, true, 0.0), 260.0);
        // With any other gun always in full, but the hits made with it are still remembered.
        let mut b = Boost::default();
        assert_eq!([(1, false, 0.0), (1, false, 1000.0), (1, true, 2000.0)].map(|(h, auto, at)| gives(&mut b, h, 0, auto, at)), [150.0, 150.0, 110.0]);
    }

    #[test]
    fn it_stays_at_every_step() {
        let s = Settings { kill: 1.0, hold: 0.0, most: 2.0, fall_after: 1.0, fall: (0.1, 0.1), reset: 0.0, steps: vec![0.5, 0.75], step_hold: 2.0, ..made() };
        let mut b = Boost::default();
        b.add(1, 0, 0, false, 0.0, &s);
        // A second, 25% in 2.5 s, and it stays for two.
        assert!(near(until(&mut b, 0.0, 3400.0, &s).0, 0.76));
        assert!(near(until(&mut b, 3400.0, 5400.0, &s).0, 0.75) && !b.is_held(5400.0) && b.falls_in(5400.0, &s).is_none());
        assert!(near(until(&mut b, 5400.0, 6500.0, &s).0, 0.65));
        assert!(near(until(&mut b, 6500.0, 9900.0, &s).0, 0.5));
        assert!(near(until(&mut b, 9900.0, 11_000.0, &s).0, 0.4));
        assert_eq!(until(&mut b, 11_000.0, 15_200.0, &s), (0.0, true));
        // A kill in the middle of a step ends it, and one that leads to a step does not stay there.
        let s = Settings { kill: 0.5, ..s };
        b.add(1, 0, 0, false, 20_000.0, &s);
        assert!(near(until(&mut b, 20_000.0, 22_000.0, &s).0, 0.4));
        // Frames as long as they get never pass one by, nor two.
        for steps in [vec![0.75, 0.74], vec![0.74, 0.75]] {
            let s = Settings { kill: 1.0, steps, fall: (3.0, 3.0), fall_after: 0.0, ..s.clone() };
            let mut b = Boost::default();
            b.add(1, 0, 0, false, 0.0, &s);
            b.falls(500.0, &s);
            assert!(near(b.now, 0.75), "{}", b.now);
        }
    }

    /// However fast the game runs, and whatever the most is.
    #[test]
    fn no_step_is_missed() {
        for fps in [15.0, 20.0, 30.0, 60.0, 144.0, 240.0, 500.0] {
            for most in [1.3f32, 2.0, 3.0, 10.0] {
                let s = Settings { kill: most - 1.0, hold: 0.0, most, fall_after: 0.0, step_hold: 2.0, ..made() };
                let mut b = Boost::default();
                b.add(1, 0, 0, false, 0.0, &s);
                let (mut at, mut long) = (0.0, [0.0; 3]);
                while b.now > 0.0 {
                    at += 1000.0 / fps;
                    b.falls(at, &s);
                    for (n, step) in s.steps.iter().enumerate() {
                        long[n] += if (b.full(&s) - step).abs() < 1e-5 { 1000.0 / fps } else { 0.0 };
                    }
                }
                assert!(long.iter().all(|&l| (1900.0..2200.0).contains(&l)), "{fps} {most}: {long:?}");
            }
        }
    }

    #[test]
    fn what_ends_a_step() {
        let s = Settings { kill: 1.0, hold: 0.0, most: 2.0, fall_after: 1.0, fall: (0.1, 0.1), reset: 0.0, steps: vec![0.5], step_hold: 5.0, ..made() };
        let at_step = || {
            let mut b = Boost::default();
            b.add(1, 0, 0, false, 0.0, &s);
            assert!(near(until(&mut b, 0.0, 6200.0, &s).0, 0.5) && !b.is_held(6200.0));
            b
        };
        // A kill: only FallAfter counts from there on.
        let mut b = at_step();
        b.add(1, 0, 0, false, 6200.0, &Settings { kill: 0.2, ..s.clone() });
        assert!(near(until(&mut b, 6200.0, 8200.0, &s).0, 0.6));
        // Reloading is a hold of its own as soon as it lasts longer than the step.
        let mut b = at_step();
        for n in 1..300 {
            let at = 6200.0 + f64::from(n) * 20.0;
            b.loads(at);
            b.falls(at, &s);
        }
        assert!(near(b.now, 0.5) && b.is_held(6200.0 + 299.0 * 20.0));
        // Somebody goes down.
        let mut b = at_step();
        assert!(b.down(6200.0, &Settings { down: 1.0, ..s.clone() }) && b.is_held(6200.0));
        assert!(near(until(&mut b, 6200.0, 8200.0, &s).0, 0.4));
    }

    #[test]
    fn nearly_the_most_is_the_most() {
        let s = Settings { kill: 0.997, hold: 5.0, most: 2.0, fall_after: 0.0, ..plain() };
        let mut b = Boost::default();
        b.add(1, 0, 0, false, 0.0, &s);
        assert!(b.is_most(&s) && near(until(&mut b, 0.0, 4900.0, &s).0, 0.997));
        // No boost for a kill: none for a chain of them either.
        let s = Settings { kill: 0.0, chain: 0.03, ..s };
        let mut b = Boost::default();
        (0..5).for_each(|n| b.add(1, 0, 0, false, f64::from(n) * 1000.0, &s));
        assert_eq!((b.now, b.chain(4000.0, &s)), (0.0, 0));
    }

    #[test]
    fn the_fuller_the_faster() {
        let s = Settings { kill: 1.0, hold: 0.0, most: 2.0, fall_after: 0.0, fall: (0.05, 0.15), reset: 0.0, steps: vec![], ..made() };
        let mut b = Boost::default();
        b.add(1, 0, 0, false, 0.0, &s);
        let top = 1.0 - until(&mut b, 0.0, 1000.0, &s).0;
        assert!((0.135..0.15).contains(&top), "{top}");
        until(&mut b, 1000.0, 9500.0, &s);
        let was = b.now;
        let low = was - until(&mut b, 9500.0, 10_500.0, &s).0;
        assert!(was > 0.02 && (0.05..0.065).contains(&low), "{was} {low}");
        // And it does come to nothing.
        assert!(until(&mut b, 10_500.0, 12_000.0, &s) == (0.0, true));
    }

    #[test]
    fn it_does_not_fall_while_he_loads() {
        let s = Settings { kill: 0.5, most: 2.0, fall_after: 1.0, ..plain() };
        let mut b = Boost::default();
        b.add(1, 0, 0, false, 0.0, &s);
        assert!(near(until(&mut b, 0.0, 2000.0, &s).0, 0.4));
        for n in 1..=120 {
            let at = 2000.0 + f64::from(n) * 25.0;
            b.loads(at);
            assert!(!b.falls(at, &s) && b.is_held(at));
        }
        assert!(near(b.now, 0.4) && near(until(&mut b, 5000.0, 6000.0, &s).0, 0.3) && !b.is_held(6000.0));
    }

    #[test]
    fn how_long_until_it_falls() {
        let s = Settings { kill: 0.5, hold: 5.0, fall_after: 5.0, ..plain() };
        let mut b = Boost::default();
        assert_eq!(b.falls_in(0.0, &s), None);
        b.add(1, 0, 0, false, 0.0, &s);
        assert_eq!(b.falls_in(0.0, &s), Some(5000.0));
        until(&mut b, 0.0, 4000.0, &s);
        assert!((b.falls_in(4000.0, &s).unwrap() - 1000.0).abs() < 1.0);
        b.add(1, 0, 0, false, 4000.0, &s);
        assert_eq!(b.falls_in(4000.0, &s), Some(10_000.0));
        until(&mut b, 4000.0, 14_500.0, &s);
        assert_eq!(b.falls_in(14_500.0, &s), None);
    }
}
