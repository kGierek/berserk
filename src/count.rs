//! The game's own count of the player's kills: a statistic that increases when the player has killed someone,
//! and not yet when the target is only incapacitated (the yellow mark on the crosshair; the red one is for a
//! kill). Measured in game, it changed within 0.15 s of 53 of the 55 deaths that the mod detected. Where it
//! is available, it is therefore the only count used. It also includes animals: the mod subtracts those, as
//! it detects who died; the mod also determines which kill was a headshot.

/// The game's statistic "kills", of Jason and of Lucia: what it said last.
#[derive(Default)]
pub struct Statistic {
    was: [Option<i32>; 2],
    there: bool,
}
/// More than that at once are no kills: a save was loaded.
const SAVE: i32 = 30;

impl Statistic {
    /// How many more there are, by what it says now. None: there is no such statistic. `quiet`: a save was
    /// loaded just now.
    pub fn more(&mut self, now: [Option<i32>; 2], quiet: bool) -> Option<u32> {
        let mut more = 0;
        for (was, now) in self.was.iter_mut().zip(now) {
            let Some(now) = now else { continue };
            if let Some(was) = was.replace(now)
                && !quiet
                && (was..=was.saturating_add(SAVE)).contains(&now)
            {
                more += (now - was) as u32;
            }
            self.there = true;
        }
        self.there.then_some(more)
    }
}

/// What was detected in a frame: kills by the player, how many of them by a headshot, and how many animals.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub dead: u32,
    pub heads: u32,
    pub beasts: u32,
    /// Incapacitated by the player, and alive.
    pub downs: u32,
    /// Hit between the legs, whatever came of it.
    pub nuts: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Who {
    Human,
    Headshot,
    Beast,
}

/// The game's count and what was seen, put together: they are within 0.15 s of each other, either one first.
#[derive(Default)]
pub struct Count {
    told: Vec<f64>,
    seen: Vec<(f64, Who)>,
}
/// So long (ms) one that the game counts waits to be seen; then it counts as a kill all the same.
const UNSEEN: f64 = 200.0;
/// Time (ms) a detected death waits for the game to count it; after that it is not the player's kill.
const UNTOLD: f64 = 500.0;

impl Count {
    /// A frame, at `at` ms: the new kills, and how many of them by a headshot.
    pub fn new(&mut self, at: f64, seen: Seen, told: Option<u32>) -> (u32, u32) {
        let Some(told) = told else { return (seen.dead, seen.heads) };
        for (n, who) in [(seen.heads, Who::Headshot), (seen.dead.saturating_sub(seen.heads), Who::Human), (seen.beasts, Who::Beast)] {
            self.seen.extend((0..n).map(|_| (at, who)));
        }
        self.told.extend((0..told).map(|_| at));
        self.seen.retain(|&(t, _)| at - t < UNTOLD);
        let (mut kills, mut heads) = (0, 0);
        self.told.retain(|&t| {
            if self.seen.is_empty() {
                let alone = at - t >= UNSEEN;
                kills += u32::from(alone);
                return !alone;
            }
            let (_, who) = self.seen.remove(0);
            kills += u32::from(who != Who::Beast);
            heads += u32::from(who == Who::Headshot);
            false
        });
        (kills, heads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_statistic() {
        let mut s = Statistic::default();
        assert_eq!(s.more([None, None], false), None, "not there");
        // What it says first is no kill.
        assert_eq!(s.more([Some(133), Some(49)], false), Some(0));
        assert_eq!(s.more([Some(134), Some(49)], false), Some(1));
        assert_eq!(s.more([Some(136), Some(50)], false), Some(3));
        // For a moment it cannot be read.
        assert_eq!(s.more([None, None], false), Some(0));
        assert_eq!(s.more([Some(137), Some(50)], false), Some(1));
        // An older save, and a newer one.
        assert_eq!(s.more([Some(100), Some(50)], false), Some(0));
        assert_eq!(s.more([Some(137), Some(50)], false), Some(0));
        assert_eq!(s.more([Some(140), Some(50)], true), Some(0));
        assert_eq!(s.more([Some(141), Some(50)], false), Some(1));
    }

    const DEAD: Seen = Seen { dead: 1, heads: 0, beasts: 0, downs: 0, nuts: 0 };
    const HEAD: Seen = Seen { dead: 1, heads: 1, beasts: 0, downs: 0, nuts: 0 };
    const BEAST: Seen = Seen { dead: 0, heads: 0, beasts: 1, downs: 0, nuts: 0 };
    const NOBODY: Seen = Seen { dead: 0, heads: 0, beasts: 0, downs: 0, nuts: 0 };

    #[test]
    fn whichever_comes_first() {
        let mut c = Count::default();
        assert_eq!(c.new(0.0, HEAD, Some(0)), (0, 0));
        assert_eq!(c.new(100.0, NOBODY, Some(1)), (1, 1));
        assert_eq!(c.new(1000.0, NOBODY, Some(1)), (0, 0));
        assert_eq!(c.new(1100.0, HEAD, Some(0)), (1, 1));
        assert_eq!(c.new(2000.0, DEAD, Some(1)), (1, 0));
        assert_eq!(c.new(3000.0, NOBODY, Some(0)), (0, 0));
        // Three at once, and one of them is not seen.
        assert_eq!(c.new(4000.0, Seen { dead: 2, heads: 1, beasts: 0, downs: 0, nuts: 0 }, Some(3)), (2, 1));
        assert_eq!(c.new(4250.0, NOBODY, Some(0)), (1, 0));
    }

    #[test]
    fn only_one_of_them() {
        let mut c = Count::default();
        // Not seen: a kill, a little later.
        assert_eq!(c.new(0.0, NOBODY, Some(1)), (0, 0));
        assert_eq!(c.new(150.0, NOBODY, Some(0)), (0, 0));
        assert_eq!(c.new(200.0, NOBODY, Some(0)), (1, 0));
        // Detected, but not counted by the game: no kill, and it is not matched to the next one.
        assert_eq!(c.new(1000.0, HEAD, Some(0)), (0, 0));
        assert_eq!(c.new(1500.0, NOBODY, Some(1)), (0, 0));
        assert_eq!(c.new(1700.0, NOBODY, Some(0)), (1, 0));
    }

    #[test]
    fn animals() {
        let mut c = Count::default();
        assert_eq!(c.new(0.0, BEAST, Some(1)), (0, 0));
        assert_eq!(c.new(1000.0, NOBODY, Some(1)), (0, 0));
        assert_eq!(c.new(1100.0, BEAST, Some(0)), (0, 0));
        assert_eq!(c.new(5000.0, NOBODY, Some(0)), (0, 0));
        assert_eq!(c.new(6000.0, Seen { dead: 1, heads: 0, beasts: 1, downs: 0, nuts: 0 }, Some(2)), (1, 0));
    }

    /// Without the statistic there is only what was seen.
    #[test]
    fn no_statistic() {
        let mut c = Count::default();
        assert_eq!(c.new(0.0, Seen { dead: 3, heads: 1, beasts: 2, downs: 0, nuts: 0 }, None), (3, 1));
    }
}
