//! The guns of GTA VI: the hash of each, its name (from Kerosene's list, MIT), and how it fires, where
//! that was measured in the game. What is not known here shows with its first shots.

use crate::drive::Kind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fires {
    /// As long as the trigger is held.
    Auto,
    /// Once per pull.
    Single,
    /// Once per pull, then the stroke of the pump. It keeps a pull that comes too early.
    Pump,
    Unknown,
}
use Fires::*;

#[rustfmt::skip]
const GUNS: [(u32, &str, Fires); 54] = [
    // Pistols
    (0x6370_1876, "Duke 1922", Unknown),
    (0x29EB_8AE0, "Fairview Kalinga .50", Unknown),
    (0x362C_337E, "Girardi ES9", Single),
    (0xB46F_4EFE, "Girardi ES18", Unknown),
    (0x5875_B5DC, "Klose K17", Single),
    (0x58A6_DAA2, "Klose K17 MCD", Auto),
    (0x9FCA_D864, "Schlamm DRX", Unknown),
    (0xA0F6_D6A7, "Scorpio Nipper .38", Unknown),
    // Revolvers
    (0x6390_0E61, "Duke Mustang .357", Unknown),
    (0xB094_2FB7, "Hawk & Little .38", Unknown),
    (0x796A_1F2A, "Hawk & Little Morgan", Single),
    (0xA96D_4140, "Scorpio Akulus", Unknown),
    (0x40C2_BFB8, "Wortham WCR1", Unknown),
    // SMGs
    (0x78F7_8BAD, "AdB PD-90", Auto),
    (0x5EA6_E528, "BZI Vatra", Auto),
    (0x3B20_9582, "Deever Tech DSG", Unknown),
    (0x42A2_194A, "Schlamm DW-9", Auto),
    (0x9B87_7501, "Vom Feuer VF5", Auto),
    (0xEDDA_1BF8, "Vom Feuer VF5C", Auto),
    (0x241C_85A2, "Wortham W-10", Auto),
    (0x817F_229B, "Zhang Wu Type 9", Auto),
    // Assault Rifles
    (0xD20C_3144, "AdB FRA", Auto),
    (0x298D_4E30, "Duke 556", Auto),
    (0x1CDD_313E, "Hillinger Heathen", Unknown),
    (0x01B4_2DD9, "Kozlov Hind", Auto),
    (0x5DD5_E66D, "Kozlov KZ-59", Auto),
    (0xB371_B958, "Vom Feuer VF-G1", Auto),
    // Rifles
    (0xE685_E32F, "Hawk & Little Mediator", Unknown),
    (0xACBF_3E81, "Hillinger M306", Unknown),
    (0xCF33_9C0D, "Hillinger M306 TMR", Unknown),
    (0x7708_0F3E, "Wortham W-14", Unknown),
    (0x5694_B416, "Wortham W-22", Single),
    // Shotguns
    (0x73C0_E6BD, "Fortune & Son Gorse 425", Unknown),
    (0xF238_661C, "Fortune & Son Moreland 850", Pump),
    (0x2E40_179C, "Girardi AZ1200", Unknown),
    (0xA4C5_1AAE, "Girardi Super400", Unknown),
    (0x218C_BD7D, "Girardi Verro", Unknown),
    (0x8A47_693C, "Goodwin Comshot 12", Unknown),
    (0x6231_5124, "Kozlov KVGA-12", Auto),
    (0x6EE1_85AC, "Mason & Keen Longshot", Unknown),
    (0xDD26_FA33, "Mason & Keen Shortstraw", Unknown),
    (0x3A7F_4DE1, "Shrewsbury Drifter", Unknown),
    (0xF6A4_9C8C, "Shrewsbury Hobo", Unknown),
    // Sniper Rifles
    (0xF6F0_83A9, "Fairview FF-50", Unknown),
    (0x2F82_4957, "Fairview FF-SR", Unknown),
    (0x13A8_DC79, "Fortune & Son Laird 350", Unknown),
    (0x3DB0_3763, "Shrewsbury SM-69", Unknown),
    (0xC4E9_D4ED, "Shrewsbury SMS-01", Unknown),
    // Machine Guns
    (0xD188_2243, "AdB M350", Auto),
    (0xF2FB_85F4, "Goodwin LMG 6", Auto),
    // Launchers
    (0x7115_D13A, "Deever Tech GLR40", Unknown),
    (0x1FEF_3CBD, "Hauners H-AT", Unknown),
    (0x9A60_5B86, "Hillinger Boomer", Unknown),
    // In no list of the game's
    (0xA13B_CF8E, "Story rifle", Auto),
];

/// The types of guns, in the order of [`GUNS`]: what the ini calls each, how many there are, and how much more
/// likely a hit with one is to tear something off at the most of the boost: the faster it fires, the less.
pub const TYPES: [(&str, usize, f32); 8] = [
    ("Pistols", 8, 0.25),
    ("Revolvers", 5, 0.4),
    ("SMGs", 8, 0.08),
    ("AssaultRifles", 6, 0.12),
    ("Rifles", 5, 0.3),
    ("Shotguns", 11, 0.1),
    ("SniperRifles", 5, 0.5),
    ("MachineGuns", 2, 0.05),
];
const SMGS: usize = 2;
const ASSAULT_RIFLES: usize = 3;

/// Which of [`TYPES`]. A pistol that fires as long as the trigger is held is as good as an SMG.
pub fn type_of(hash: u32) -> usize {
    let Some(n) = GUNS.iter().position(|g| g.0 == hash) else { return ASSAULT_RIFLES };
    let mut end = 0;
    let of = TYPES.iter().position(|t| {
        end += t.1;
        n < end
    });
    if of == Some(0) && GUNS[n].2 == Auto { SMGS } else { of.unwrap_or(ASSAULT_RIFLES) }
}

fn find(hash: u32) -> Option<&'static (u32, &'static str, Fires)> {
    GUNS.iter().find(|g| g.0 == hash)
}

pub fn known(hash: u32) -> bool {
    find(hash).is_some()
}

/// A launcher: what it fires blows up.
pub fn blows_up(hash: u32) -> bool {
    GUNS.iter().position(|g| g.0 == hash).is_some_and(|n| (50..53).contains(&n))
}

/// All that are in the game's own list, in its order.
pub fn names() -> impl Iterator<Item = &'static str> {
    GUNS[..GUNS.len() - 1].iter().map(|g| g.1)
}

pub fn name_of(hash: u32) -> String {
    find(hash).map_or_else(|| format!("{hash:#010x}"), |g| g.1.to_owned())
}

/// The gun of that name, or with that hash (`0x5EA6E528`).
pub fn by_name(name: &str) -> Option<u32> {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let name = name.trim();
    match name.strip_prefix("0x").or(name.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => GUNS.iter().find(|g| plain(g.1) == plain(name)).map(|g| g.0),
    }
}

/// How long the stroke after the wait takes (s).
pub fn stroke(hash: u32) -> f32 {
    if find(hash).is_some_and(|g| g.2 == Pump) { 0.3 } else { 0.0 }
}

/// How it fires, as far as that is known before its first shots.
pub fn kind(hash: u32) -> Kind {
    match find(hash).map_or(Unknown, |g| g.2) {
        Auto => Kind::AUTOMATIC,
        Single => Kind::SINGLE,
        Pump | Unknown => Kind::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_blows_up() {
        let all: Vec<_> = GUNS.iter().filter(|g| blows_up(g.0)).map(|g| g.1).collect();
        assert_eq!(all, ["Deever Tech GLR40", "Hauners H-AT", "Hillinger Boomer"]);
        // A grenade is no gun at all.
        assert!(!known(0xC24E_18BF));
    }

    #[test]
    fn their_types() {
        let of = |name: &str| TYPES[type_of(by_name(name).unwrap())].0;
        let first_and_last = [
            ("Duke 1922", "Scorpio Nipper .38", "Pistols"),
            ("Duke Mustang .357", "Wortham WCR1", "Revolvers"),
            ("AdB PD-90", "Zhang Wu Type 9", "SMGs"),
            ("AdB FRA", "Vom Feuer VF-G1", "AssaultRifles"),
            ("Hawk & Little Mediator", "Wortham W-22", "Rifles"),
            ("Fortune & Son Gorse 425", "Shrewsbury Hobo", "Shotguns"),
            ("Fairview FF-50", "Shrewsbury SMS-01", "SniperRifles"),
            ("AdB M350", "Goodwin LMG 6", "MachineGuns"),
        ];
        for (a, b, name) in first_and_last {
            assert_eq!((of(a), of(b)), (name, name));
        }
        assert_eq!((of("Klose K17 MCD"), of("Story rifle"), TYPES[type_of(1)].0), ("SMGs", "AssaultRifles", "AssaultRifles"));
    }

    #[test]
    fn they_are_found() {
        assert_eq!((name_of(0x01B4_2DD9), name_of(0x1234)), ("Kozlov Hind".into(), "0x00001234".into()));
        assert_eq!((by_name(" bzi vatra"), by_name("0x5EA6E528"), by_name("Hawk & Little .38"), by_name("Fist")), (Some(0x5EA6_E528), Some(0x5EA6_E528), Some(0xB094_2FB7), None));
        for (i, g) in GUNS.iter().enumerate() {
            assert!(by_name(g.1) == Some(g.0) && GUNS[..i].iter().all(|o| o.0 != g.0) && !g.1.contains(['=', ';']), "{g:?}");
        }
        assert!(kind(0x362C_337E).single() && kind(0x5EA6_E528).automatic() && kind(0xF238_661C) == Kind::default() && stroke(0xF238_661C) > 0.0);
    }
}
