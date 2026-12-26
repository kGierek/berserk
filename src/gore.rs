//! While the boost is at its maximum, the player's hits cause more dismemberment. What a hit severs is decided
//! by the game: the probability comes from a table of the gun, by hit distance (zero for a rifle), followed by
//! a random roll. A ped can have a table that overrides the one of its gun, and permission to sever whole arms
//! and legs, not only hands and feet: missions give the player both, through two natives. One table,
//! "dismemberment_bullet_high", is not used by any gun. It is assigned to the player while the boost is at its
//! maximum, with the values of the gun in the player's hand plus an increase that depends on the type of the
//! gun; afterwards everything is restored. No game code is changed, and no other character's hits are affected.
//!
//! The tables and their locations were found by BotzillaX (Better Gore, GPL-3.0), the natives by rage.tools.

use std::collections::HashSet;

use crate::mem::{Memory, pointer, u32_in, u64_in};
use crate::title;

/// From the start of the game's image: the lists of all weapons and of all tables, and what the numbers in them
/// are counted from.
const WEAPONS: u64 = 0xA92_2FC0;
const TABLES: u64 = 0x856_82A8;
const FROM: u64 = 0xAB8_3EC0;
/// What such a list says that it is a list of.
const OF_WEAPONS: u32 = 0xE3F5_F1A0;
const OF_TABLES: u32 = 0xA2D9_91F8;
/// The tables that no gun has: "dismemberment_bullet_high", "..._default" and "..._low".
const SPARE: [u32; 3] = [0x2971_702F, 0x3C59_95EC, 0xC2D1_A864];
/// Damage type of an explosion: what it severs is unrelated to the gun in the player's hand.
const EXPLODES: u32 = 7;

/// The player's ped component with the rules for the player only: a record, created by the game when first
/// needed. It holds the owner, the table name (0: the gun's applies), and whether whole limbs are severed.
const PART: u64 = 0x20;
const RECORD: u64 = 0x110;
const WHOSE: u64 = 0x38;
const NAME: u64 = 0x44;
const WHOLE: u64 = 0x1C8;

/// How likely it is, up to so far away (m).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub to: f32,
    pub chance: f32,
}
/// Farther than any hit.
const FAR: f32 = 1e9;

#[derive(Clone, Debug, PartialEq)]
struct Table {
    name: u32,
    /// Where its steps are: two `f32` and an `i32` each (how much of what a limb can take a hit takes).
    at: u64,
    steps: Vec<Step>,
}
const STEP: u64 = 12;

fn list(m: &impl Memory, base: u64, at: u64, of: u32) -> Option<Vec<u64>> {
    let there = |at: u64| m.u64(base + at).filter(|&p| pointer(p));
    let (list, from) = (m.exact::<0x20>(there(at)?)?, there(FROM)?);
    let n = u32_in(&list, 0x14).filter(|n| (1..=20_000).contains(n))?;
    let all = u64_in(&list, 0x18).filter(|&p| pointer(p))?;
    if u32_in(&list, 8)? != of {
        return None;
    }
    Some(m.bytes(all, n as usize * 4).chunks_exact(4).filter_map(|c| u32_in(c, 0)).filter(|&n| n != 0).map(|n| from + u64::from(n)).collect())
}

fn table(m: &impl Memory, data: u64) -> Option<Table> {
    let b = m.exact::<0x28>(data)?;
    let n = u32_in(&b, 0x1C).filter(|&n| n <= 16)? as usize;
    let at = u64_in(&b, 0x20)?;
    let all = if n > 0 { m.bytes(Some(at).filter(|&p| pointer(p))?, n * STEP as usize) } else { Vec::new() };
    let f = |b: &[u8], at: usize| u32_in(b, at).map(f32::from_bits);
    let steps: Vec<Step> = all.chunks_exact(STEP as usize).filter_map(|c| Some(Step { to: f(c, 0)?, chance: f(c, 4)? })).collect();
    let sound = steps.iter().all(|s| (0.0..=2e9).contains(&s.to) && (0.0..=1000.0).contains(&s.chance)) && steps.windows(2).all(|w| w[0].to <= w[1].to);
    (steps.len() == n && sound).then_some(Table { name: u32_in(&b, 8)?, at, steps })
}

/// The kinds of a weapon: the first is the usual one, the others are for other rounds.
fn kinds(m: &impl Memory, weapon: u64) -> Vec<u64> {
    let all = m.u64(weapon + 0x28).filter(|&p| pointer(p)).and_then(|w| {
        let n = m.u16(w + 0x118).filter(|&n| n <= 64)?;
        Some(m.bytes(m.u64(w + 0x110).filter(|&p| pointer(p))?, usize::from(n) * 8))
    });
    all.unwrap_or_default().chunks_exact(8).filter_map(|c| u64_in(c, 0)).filter(|&p| pointer(p)).collect()
}
/// Where the table of a kind is.
fn data(m: &impl Memory, kind: u64) -> Option<u64> {
    m.u64(kind + 0x68).filter(|&p| pointer(p)).and_then(|t| m.u64(t + 0x10)).filter(|&p| pointer(p))
}

/// What the gun has itself; nothing for one without a table. Or why it is not to be done with this one.
fn of_gun(m: &impl Memory, weapons: &[u64], gun: u32) -> Result<Vec<Step>, &'static str> {
    let weapon = *weapons.iter().find(|&&w| m.u32(w + 0x20) == Some(gun)).ok_or("the game does not list it")?;
    let kind = *kinds(m, weapon).first().ok_or("the game says nothing of it")?;
    let harm = m.u64(kind + 0x10).filter(|&p| pointer(p)).and_then(|h| m.u32(h + 0x1C)).ok_or("what harm it does is not known")?;
    if harm == EXPLODES {
        return Err("it explodes");
    }
    data(m, kind).map_or(Ok(Vec::new()), |d| table(m, d).map(|t| t.steps).ok_or("its table is not as expected"))
}

/// The table that no gun has.
fn spare(m: &impl Memory, tables: &[u64], weapons: &[u64]) -> Option<Table> {
    let used: HashSet<u64> = weapons.iter().flat_map(|&w| kinds(m, w)).filter_map(|k| data(m, k)).collect();
    let all: Vec<(u32, u64)> = tables.iter().filter_map(|&t| m.u64(t + 0x10).filter(|&d| pointer(d))).filter_map(|d| Some((m.u32(d + 8)?, d))).collect();
    SPARE.iter().find_map(|&name| {
        let at = all.iter().find(|t| t.0 == name)?.1;
        table(m, at).filter(|t| !used.contains(&at) && !t.steps.is_empty())
    })
}

/// The gun's own numbers with so much more, in so many steps; farther than they go, only what comes to them.
fn with(own: &[Step], more: f32, room: usize) -> Vec<Step> {
    let mut new: Vec<Step> = own.iter().map(|s| Step { to: s.to, chance: (s.chance + more).min(1.0) }).collect();
    new.push(Step { to: FAR, chance: more.min(1.0) });
    new.dedup_by(|next, before| {
        let same = next.chance == before.chance;
        if same {
            before.to = next.to;
        }
        same
    });
    // Too many: the farthest go by what is a little nearer.
    if new.len() > room {
        new.truncate(room);
        if let Some(last) = new.last_mut() {
            last.to = FAR;
        }
    }
    let last = *new.last().unwrap_or(&Step { to: FAR, chance: 0.0 });
    new.resize(room, last);
    new
}

fn said(steps: &[Step]) -> String {
    let last = steps.iter().position(|s| s.to >= 1e6).map_or(steps.len(), |n| n + 1);
    let all: Vec<String> = steps[..last].iter().map(|s| format!("{:.0}% to {}", s.chance.min(1.0) * 100.0, if s.to < 1e6 { format!("{} m", s.to) } else { "any distance".into() })).collect();
    if all.is_empty() { "never".into() } else { all.join(", ") }
}

fn record(m: &impl Memory, base: u64, id: u32) -> Option<u64> {
    title::part(m, base, id, PART).and_then(|p| m.u64(p + RECORD)).filter(|&r| pointer(r))
}

#[cfg(windows)]
pub use live::*;

#[cfg(windows)]
mod live {
    use std::sync::{Mutex, MutexGuard, PoisonError};

    use super::*;
    use crate::mem::{Live, write};
    use crate::vh::Api;
    use crate::{guns, say};

    const PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;
    /// (ped, name of the ped's table; 0: that of its gun), (ped, whether whole limbs are severed).
    const SET_TABLE: u64 = 0x84A3_4B66_F4F0_4D1E;
    const SET_WHOLE: u64 = 0x88C1_96C6_7D49_FB05;
    /// When it did not go, it is tried again after so long; and so often it is looked whether it still holds (ms).
    const AGAIN: f64 = 3000.0;
    const LOOK: f64 = 500.0;

    /// What is changed, to be put back.
    struct On {
        gun: u32,
        more: f32,
        ped: u64,
        id: u32,
        name: u32,
        /// Where, what was there, and what is there now.
        numbers: Vec<(u64, u32, u32)>,
    }
    /// Not in the script: a reload takes the script away, and this is put back then too.
    static ON: Mutex<Option<On>> = Mutex::new(None);

    fn on() -> MutexGuard<'static, Option<On>> {
        ON.lock().unwrap_or_else(PoisonError::into_inner)
    }

    impl On {
        /// Whether the player's record still contains the values that were set.
        fn holds(&self, base: u64) -> Option<u64> {
            record(&Live, base, self.id).filter(|&r| Live.u64(r + WHOSE) == Some(self.ped) && Live.u32(r + NAME) == Some(self.name))
        }
        /// Everything as it was, as far as it is still what the mod made of it.
        fn undo(&self, base: u64) {
            if let Some(r) = self.holds(base) {
                write(r + NAME, &0u32.to_le_bytes());
                write(r + WHOLE, &[0]);
            }
            for &(at, was, now) in &self.numbers {
                if Live.u32(at) == Some(now) {
                    write(at, &was.to_le_bytes());
                }
            }
        }
    }

    /// The mod goes: nothing of it stays behind.
    pub fn close(base: u64) {
        if let Some(on) = on().take() {
            on.undo(base);
        }
    }

    #[derive(Default)]
    pub struct Gore {
        again: f64,
        looked: f64,
        /// Told once each.
        told: Vec<String>,
    }

    impl Gore {
        /// Whether it is so now.
        pub fn is_on(&self) -> bool {
            on().is_some()
        }

        fn tell(&mut self, text: String) {
            if self.told.len() < 60 && !self.told.contains(&text) {
                say!("{text}");
                self.told.push(text);
            }
        }

        /// Called every frame: the gun in the player's hand, and by how much the probability is raised (0: inactive).
        pub fn frame(&mut self, api: &Api, base: u64, at: f64, gun: Option<u32>, more: f32) {
            let gun = gun.filter(|_| more > 0.0);
            let mut on = on();
            if gun.is_none() && on.is_none() {
                return;
            }
            let him = title::player(&Live, base);
            if let Some(now) = &*on {
                let same = gun == Some(now.gun) && more == now.more && him == Some((now.ped, now.id));
                if same && (at - self.looked < LOOK || now.holds(base).is_some()) {
                    if at - self.looked >= LOOK {
                        self.looked = at;
                    }
                    return;
                }
                now.undo(base);
                *on = None;
                if cfg!(feature = "frames") {
                    say!("dismemberment as it was{}", if same { ": somebody else has changed it" } else { "" });
                }
                if same {
                    self.again = at + AGAIN;
                }
            }
            let (Some(gun), Some(him)) = (gun, him) else { return };
            if at < self.again {
                return;
            }
            match self.begin(api, base, him, gun, more) {
                Ok(new) => (*on, self.looked) = (Some(new), at),
                Err(why) => {
                    self.again = at + AGAIN;
                    self.tell(format!("no more dismemberment with {}: {why}", guns::name_of(gun)));
                }
            }
        }

        fn begin(&mut self, api: &Api, base: u64, (ped, id): (u64, u32), gun: u32, more: f32) -> Result<On, &'static str> {
            if !api.has(SET_TABLE) || !api.has(SET_WHOLE) {
                return Err("the game does not have what it takes");
            }
            let m = &Live;
            let weapons = list(m, base, WEAPONS, OF_WEAPONS).ok_or("no list of the weapons")?;
            let tables = list(m, base, TABLES, OF_TABLES).ok_or("no list of the tables")?;
            if cfg!(feature = "frames") {
                for t in &tables {
                    if let Some(t) = m.u64(t + 0x10).filter(|&d| pointer(d)).and_then(|d| table(m, d)) {
                        self.tell(format!("table {:08X}: {}", t.name, said(&t.steps)));
                    }
                }
            }
            // A mission has set its own rule for the player: it must not be modified.
            if record(m, base, id).is_some_and(|r| m.u32(r + NAME) != Some(0) || m.exact::<1>(r + WHOLE) != Some([0])) {
                return Err("the game has a rule of its own for him now");
            }
            let own = of_gun(m, &weapons, gun)?;
            let spare = spare(m, &tables, &weapons).ok_or("there is no table to spare")?;
            let new = with(&own, more, spare.steps.len());
            let numbers = spare.steps.iter().zip(&new).enumerate().flat_map(|(i, (was, now))| {
                let at = spare.at + i as u64 * STEP;
                [(at, was.to.to_bits(), now.to.to_bits()), (at + 4, was.chance.to_bits(), now.chance.to_bits())]
            });
            let new_one = On { gun, more, ped, id, name: spare.name, numbers: numbers.filter(|n| n.1 != n.2).collect() };
            let wrote = new_one.numbers.iter().all(|&(at, _, now)| write(at, &now.to_le_bytes()));
            let me = api.ask(PLAYER_PED_ID, &[]);
            if wrote && me != [0; 2] {
                api.ask(SET_TABLE, &[me[0], me[1], u64::from(spare.name)]);
                api.ask(SET_WHOLE, &[me[0], me[1], 1]);
                if new_one.holds(base).is_some_and(|r| m.exact::<1>(r + WHOLE).is_some_and(|b| b != [0])) {
                    self.tell(format!("at the most of the boost {} tears off +{:.0}%: {} (its own: {})", guns::name_of(gun), more * 100.0, said(&new), said(&own)));
                    return Ok(new_one);
                }
                api.ask(SET_TABLE, &[me[0], me[1], 0]);
                api.ask(SET_WHOLE, &[me[0], me[1], 0]);
            }
            new_one.undo(base);
            Err(if wrote { "the game did not take it" } else { "its table cannot be written to" })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct Blocks(BTreeMap<u64, Vec<u8>>);
    impl Memory for Blocks {
        fn copy(&self, at: u64, to: &mut [u8]) -> usize {
            let Some((start, b)) = self.0.range(..=at).next_back() else { return 0 };
            let b = b.get((at - start) as usize..).unwrap_or(&[]);
            let n = b.len().min(to.len());
            to[..n].copy_from_slice(&b[..n]);
            n
        }
    }
    impl Blocks {
        fn put(&mut self, at: u64, bytes: &[u8]) {
            let (start, b) = self.0.range_mut(..=at).next_back().expect("a block");
            let from = (at - start) as usize;
            b[from..from + bytes.len()].copy_from_slice(bytes);
        }
    }

    const BASE: u64 = 0x1_4000_0000;
    const HEAP: u64 = 0x2_0000_0000;
    const RIFLE: u32 = 0x298D_4E30;
    const LAUNCHER: u32 = 0x11;
    const BAT: u32 = 0x22;

    fn step(to: f32, chance: f32) -> Step {
        Step { to, chance }
    }

    /// Three weapons and three tables, laid out as in the game.
    fn game() -> Blocks {
        let mut m = Blocks::default();
        for at in [WEAPONS, TABLES, FROM] {
            m.0.insert(BASE + at, vec![0; 8]);
        }
        m.0.insert(HEAP, vec![0; 0x10000]);
        m.put(BASE + FROM, &HEAP.to_le_bytes());
        // The tables: the list at +0x1000, its entries from +0x2000 on, what is in them from +0x3000 on.
        let tables: [(u32, &[Step]); 3] =
            [(0x23D2_0805, &[Step { to: 5.0, chance: 0.0 }, Step { to: 15.0, chance: 0.0 }, Step { to: 35.0, chance: 0.0 }]), (0x4EE3_3BD6, &[Step { to: 5.0, chance: 1.0 }]), (SPARE[0], &[Step { to: 10.0, chance: 0.7 }, Step { to: 30.0, chance: 0.2 }])];
        m.put(BASE + TABLES, &(HEAP + 0x1000).to_le_bytes());
        m.put(HEAP + 0x1008, &OF_TABLES.to_le_bytes());
        m.put(HEAP + 0x1014, &4u32.to_le_bytes());
        m.put(HEAP + 0x1018, &(HEAP + 0x1100).to_le_bytes());
        for (i, (name, steps)) in tables.into_iter().enumerate() {
            let i = i as u64;
            let (entry, data, at) = (HEAP + 0x2000 + i * 0x100, HEAP + 0x3000 + i * 0x100, HEAP + 0x3080 + i * 0x100);
            // One place in the list is empty.
            m.put(HEAP + 0x1100 + (i + u64::from(i > 0)) * 4, &((entry - HEAP) as u32).to_le_bytes());
            m.put(entry + 0x10, &data.to_le_bytes());
            m.put(data + 8, &name.to_le_bytes());
            m.put(data + 0x1C, &(steps.len() as u32).to_le_bytes());
            m.put(data + 0x20, &at.to_le_bytes());
            for (k, s) in steps.iter().enumerate() {
                m.put(at + k as u64 * STEP, &[s.to.to_le_bytes(), s.chance.to_le_bytes(), 20i32.to_le_bytes()].concat());
            }
        }
        // The weapons: the list at +0x5000.
        m.put(BASE + WEAPONS, &(HEAP + 0x5000).to_le_bytes());
        m.put(HEAP + 0x5008, &OF_WEAPONS.to_le_bytes());
        m.put(HEAP + 0x5014, &3u32.to_le_bytes());
        m.put(HEAP + 0x5018, &(HEAP + 0x5100).to_le_bytes());
        for (i, (hash, harm, table)) in [(RIFLE, 4u32, Some(0u64)), (LAUNCHER, EXPLODES, Some(1)), (BAT, 2, None)].into_iter().enumerate() {
            let at = HEAP + 0x6000 + i as u64 * 0x1000;
            m.put(HEAP + 0x5100 + i as u64 * 4, &((at - HEAP) as u32).to_le_bytes());
            m.put(at + 0x20, &hash.to_le_bytes());
            m.put(at + 0x28, &(at + 0x100).to_le_bytes());
            m.put(at + 0x210, &(at + 0x300).to_le_bytes());
            m.put(at + 0x218, &1u16.to_le_bytes());
            m.put(at + 0x300, &(at + 0x400).to_le_bytes());
            m.put(at + 0x410, &(at + 0x500).to_le_bytes());
            m.put(at + 0x51C, &harm.to_le_bytes());
            if let Some(t) = table {
                m.put(at + 0x468, &(HEAP + 0x2000 + t * 0x100).to_le_bytes());
            }
        }
        m
    }

    #[test]
    fn what_a_gun_has() {
        let m = game();
        let weapons = list(&m, BASE, WEAPONS, OF_WEAPONS).unwrap();
        let tables = list(&m, BASE, TABLES, OF_TABLES).unwrap();
        assert_eq!((weapons.len(), tables.len()), (3, 3));
        assert_eq!(of_gun(&m, &weapons, RIFLE), Ok(vec![step(5.0, 0.0), step(15.0, 0.0), step(35.0, 0.0)]));
        assert_eq!(of_gun(&m, &weapons, LAUNCHER), Err("it explodes"));
        assert_eq!(of_gun(&m, &weapons, BAT), Ok(vec![]));
        assert_eq!(of_gun(&m, &weapons, 0x33), Err("the game does not list it"));
        // One list is not the other.
        assert!(list(&m, BASE, WEAPONS, OF_TABLES).is_none() && list(&Blocks::default(), BASE, WEAPONS, OF_WEAPONS).is_none());
    }

    #[test]
    fn a_table_to_spare() {
        let mut m = game();
        let lists = |m: &Blocks| (list(m, BASE, TABLES, OF_TABLES).unwrap(), list(m, BASE, WEAPONS, OF_WEAPONS).unwrap());
        let (tables, weapons) = lists(&m);
        let found = spare(&m, &tables, &weapons).unwrap();
        assert_eq!((found.name, found.at, &found.steps[..]), (SPARE[0], HEAP + 0x3280, &[step(10.0, 0.7), step(30.0, 0.2)][..]));
        // Numbers that cannot be right.
        m.put(HEAP + 0x3280, &f32::NAN.to_le_bytes());
        assert_eq!(spare(&m, &tables, &weapons), None);
        // A gun has it after all.
        let mut m = game();
        m.put(HEAP + 0x6468, &(HEAP + 0x2200).to_le_bytes());
        assert_eq!(spare(&m, &tables, &weapons), None);
    }

    #[test]
    fn so_much_more() {
        let rifle = [step(5.0, 0.0), step(15.0, 0.0), step(35.0, 0.0)];
        assert_eq!(with(&rifle, 0.5, 3), [step(FAR, 0.5); 3]);
        assert_eq!(with(&[], 0.5, 1), [step(FAR, 0.5)]);
        let revolver = [step(5.0, 0.2), step(15.0, 0.0), step(25.0, 0.0)];
        assert_eq!(with(&revolver, 0.5, 3), [step(5.0, 0.7), step(FAR, 0.5), step(FAR, 0.5)]);
        // What is sure stays so; one table of the game has 50 for that.
        let mg = [step(5.0, 1.0), step(30.0, 0.3), step(70.0, 0.1)];
        assert_eq!(with(&mg, 0.5, 4), [step(5.0, 1.0), step(30.0, 0.8), step(70.0, 0.6), step(FAR, 0.5)]);
        assert_eq!(with(&mg, 0.5, 2), [step(5.0, 1.0), step(FAR, 0.8)]);
        assert_eq!(with(&[step(5.0, 50.0), step(15.0, 25.0)], 1.0, 2), [step(FAR, 1.0); 2]);
        for s in [with(&mg, 0.5, 4), with(&revolver, 0.25, 3), with(&rifle, 1.0, 2)] {
            assert!(s.windows(2).all(|w| w[0].to <= w[1].to) && s.iter().all(|s| s.chance <= 1.0) && s.last().unwrap().to == FAR);
        }
        assert_eq!(said(&with(&mg, 0.5, 3)), "100% to 5 m, 80% to 30 m, 60% to any distance");
        assert_eq!((said(&with(&rifle, 0.5, 3)), said(&[])), ("50% to any distance".into(), "never".into()));
    }
}
