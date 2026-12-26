//! Berserk's meter, in the place of the game's compass at the top of the screen and as large: it fills from the
//! middle to both sides, with the mod's sign where the compass has its arrow, and under it how fast the guns
//! fire. Its measures are taken from a picture of the game (3440 x 1440), in pixels of that; as the game's it
//! grows with the height of the screen and stays in the middle.

use crate::bubble::{Picture, Sign};

const HIGH: f32 = 1440.0;
/// The compass, with its dark edge: how wide it is, from where to where down the screen, and the edge.
const WIDE: f32 = 767.0;
const TOP: f32 = 39.0;
const BOTTOM: f32 = 55.5;
const EDGE: f32 = 2.0;
/// The sign's disc: a little more than the compass' arrow has (13.4), so that nothing of that is seen.
const DISC: f32 = 17.0;
/// The text: its top, and how large it is.
const TEXT: f32 = 66.0;
pub const LETTERS: f32 = 21.0 / HIGH;
pub const SMALL: f32 = 17.0 / HIGH;

/// 0xRRGGBBAA. Nothing shines through: the compass may be behind it.
const FRAME: u32 = 0x1E1D_27FF;
const GROUND: u32 = 0x1212_17FF;
const ENDS: u32 = 0xFFD5_CEFF;
const NOTCH: u32 = 0x5C2A_2EFF;
/// For a hit between the legs, as the Saints have it.
pub const PURPLE: u32 = 0xB45C_FFFF;
/// For a headshot.
pub const SCARLET: u32 = 0xFF5A_50FF;
/// 0xRRGGBB. Blood: dark at first, brighter the fuller it is, and at its most it beats between two reds.
const EMPTY: u32 = 0x2B_1518;
const DARK: u32 = 0x7D_0E14;
const BRIGHT: u32 = 0xD8_1B22;
const HOT: u32 = 0xFF_1C26;
const DEEP: u32 = 0xA8_0C10;

fn between(a: u32, b: u32, t: f32) -> u32 {
    let (a, b) = (a.to_be_bytes(), b.to_be_bytes());
    u32::from_be_bytes(std::array::from_fn(|n| (f32::from(a[n]) + (f32::from(b[n]) - f32::from(a[n])) * t + 0.5) as u8))
}
pub fn is_most(full: f32) -> bool {
    full > 0.995
}
/// What it fills with; `at`: the time (ms).
pub fn colour(full: f32, at: f64) -> u32 {
    if is_most(full) { between(DEEP, HOT, (0.5 + 0.5 * (at / BEAT * std::f64::consts::TAU).cos()) as f32) } else { between(DARK, BRIGHT, full.clamp(0.0, 1.0)) }
}
const BEAT: f64 = 900.0;
/// The ground of the sign.
pub fn ground(full: f32) -> u32 {
    if is_most(full) { HOT } else if full > 0.0 { BRIGHT } else { EMPTY }
}

/// Left, top, width and height in parts of the screen, and the colour.
pub type Part = ([f32; 4], u32);

/// What a kill just gave: from where (0 to 1), and how bright that still is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gain {
    pub from: f32,
    pub bright: f32,
    /// It was a hit between the legs.
    pub nuts: bool,
}
/// All that the bar shows.
#[derive(Clone, Debug, Default)]
pub struct Shown<'a> {
    pub full: f32,
    /// It does not fall now, which light ends say.
    pub held: bool,
    pub gain: Gain,
    /// 1, or less while it blinks as it is about to fall.
    pub blink: f32,
    /// Where it stays on its way down (0 to 1).
    pub steps: &'a [f32],
    /// The time (ms).
    pub at: f64,
}

/// How bright what a kill gave is, so long after it (ms).
pub fn bright(since: f64, headshot: bool) -> f32 {
    let (much, long) = if headshot { (1.0, 650.0) } else { (0.65, 400.0) };
    let left = (1.0 - since / long).clamp(0.0, 1.0) as f32;
    much * left * left
}
/// In the last second before it falls.
pub fn blink(falls_in: Option<f64>) -> f32 {
    falls_in.filter(|&left| left < 1000.0).map_or(1.0, |left| 0.72 + 0.28 * (left / 1000.0 * 3.0 * std::f64::consts::TAU).cos() as f32)
}

/// The bar as boxes, one over the other.
pub fn bar(shown: &Shown, screen: (u32, u32)) -> Vec<Part> {
    let (w, h) = (screen.0 as f32, screen.1 as f32);
    let s = h / HIGH;
    // Whole pixels, or the edges are blurred.
    let left = (w / 2.0 - WIDE / 2.0 * s).round();
    let right = w - left;
    let (top, bottom, edge) = ((TOP * s).round(), (BOTTOM * s).round(), (EDGE * s).round().max(1.0));
    let part = |x: f32, y: f32, to_x: f32, to_y: f32, colour| ([x / w, y / h, (to_x - x) / w, (to_y - y) / h], colour);
    let mut all = vec![part(left, top, right, bottom, FRAME), part(left + edge, top + edge, right - edge, bottom - edge, GROUND)];
    let (up, down) = (top + edge, bottom - edge);
    let half = |full: f32| ((right - left) / 2.0 - edge) * full.clamp(0.0, 1.0);
    // The same on both sides: from so far to so far from the middle.
    let mut both = |from: f32, to: f32, rgba: u32| {
        if to > from {
            all.push(part(w / 2.0 - to, up, w / 2.0 - from, down, rgba));
            all.push(part(w / 2.0 + from, up, w / 2.0 + to, down, rgba));
        }
    };
    let full = half(shown.full);
    let ink = between(GROUND >> 8, colour(shown.full, shown.at), shown.blink.clamp(0.0, 1.0));
    both(0.0, full, ink << 8 | 0xFF);
    if shown.gain.bright > 0.01 {
        both(half(shown.gain.from), full, between(ink, if shown.gain.nuts { PURPLE } else { ENDS } >> 8, shown.gain.bright.min(1.0)) << 8 | 0xFF);
    }
    let thin = (2.0 * s).round().max(1.0);
    for &step in shown.steps {
        let x = half(step).round();
        // Behind the sign nobody sees it.
        if x > DISC * s {
            both(x - thin, x, if x <= full { 0x0000_0078 } else { NOTCH });
        }
    }
    let end = (3.0 * s).max(1.0);
    if shown.held && full > DISC * s + end {
        both(full - end, full, ENDS);
    }
    all
}

/// The sign in its disc, for the middle of the bar; where it belongs is in it.
pub fn sign(ground: u32, screen: (u32, u32)) -> Picture {
    let s = screen.1 as f32 / HIGH;
    let r = DISC * s;
    let half = r.ceil() + 1.0;
    let n = (2.0 * half) as usize;
    let (cx, cy) = (screen.0 as f32 / 2.0, (TOP + BOTTOM) / 2.0 * s);
    let mut p = Picture { wide: n, high: n, pixels: vec![0; n * n], x: (cx - half).round(), y: (cy - half).round() };
    let (cx, cy) = (cx - p.x, cy - p.y);
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let far = dx.hypot(dy);
            p.over(x, y, 0x00_0000, (0.5 - (far - r)).clamp(0.0, 1.0));
            p.over(x, y, ground, (0.5 - (far - r + 2.0 * s)).clamp(0.0, 1.0));
            let of = r - 2.0 * s;
            if far < of {
                p.over(x, y, 0xFF_FFFF, (0.5 - Sign::Axe.far(dx / of, dy / of) * of).clamp(0.0, 1.0));
            }
        }
    }
    p
}

/// Where a text is (its middle and its top, in parts of the screen), once for its dark edge all around and at last
/// for itself: how fast the guns fire, in the middle (0), the chain, to the right of that (1), or what is
/// said of a kill, in the row below (0, 1).
pub fn text(screen: (u32, u32), side: f32, row: f32) -> [(f32, f32, bool); 5] {
    let (w, h) = (screen.0 as f32, screen.1 as f32);
    let s = h / HIGH;
    let one = (1.3 * s).max(0.8);
    let (x, y) = (w / 2.0 + side * ASIDE * s, (TEXT + row * ROW) * s);
    [(-one, -one), (one, -one), (-one, one), (one, one), (0.0, 0.0)].map(|(dx, dy)| ((x + dx) / w, (y + dy) / h, dx != 0.0))
}
const ASIDE: f32 = 118.0;
const ROW: f32 = 25.0;

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (u32, u32) = (3440, 1440);
    fn plain(full: f32) -> Shown<'static> {
        Shown { full, blink: 1.0, ..Shown::default() }
    }
    fn pixels(p: &Part, (w, h): (u32, u32)) -> [f32; 4] {
        let [x, y, wide, high] = p.0;
        [x * w as f32, y * h as f32, (x + wide) * w as f32, (y + high) * h as f32].map(f32::round)
    }

    #[test]
    fn it_is_where_the_compass_is() {
        for full in [0.0, 0.4, 1.0] {
            let all = bar(&plain(full), SCREEN);
            // What a picture of the game shows: 1337 to 2103, 39 to 55.
            let [l, t, r, b] = pixels(&all[0], SCREEN);
            assert!((l - 1337.0).abs() <= 1.0 && (r - 2103.0).abs() <= 1.0 && t == 39.0 && (55.0..=56.0).contains(&b), "{l} {t} {r} {b}");
            assert!(all.iter().take(2).all(|p| p.1 & 0xFF == 0xFF));
        }
        // Other screens: as high a part of it, in the middle.
        for screen in [(1920, 1080), (3840, 2160), (2576, 1078), (1280, 720)] {
            let [l, t, r, b] = pixels(&bar(&plain(0.0), screen)[0], screen);
            let s = screen.1 as f32 / 1440.0;
            assert!((l + r - screen.0 as f32).abs() <= 1.0 && ((r - l) - 767.0 * s).abs() <= 2.0 && (t - 39.0 * s).abs() <= 1.0 && b > t + 5.0);
        }
    }

    #[test]
    fn it_fills_to_both_sides() {
        assert_eq!(bar(&plain(0.0), SCREEN).len(), 2);
        for (full, wide) in [(0.5, 381.0), (1.0, 762.0), (7.0, 762.0)] {
            let all = bar(&plain(full), SCREEN);
            let (l, r, ground) = (pixels(&all[2], SCREEN), pixels(&all[3], SCREEN), pixels(&all[1], SCREEN));
            assert!((l[2] - 1720.0).abs() <= 1.0 && (r[0] - 1720.0).abs() <= 1.0 && ((r[2] - l[0]) - wide).abs() <= 2.0, "{l:?} {r:?}");
            // Never out of its frame.
            assert!(l[0] >= ground[0] && r[2] <= ground[2] && l[1] == ground[1] && l[3] == ground[3]);
        }
        assert_eq!(bar(&plain(1.0), SCREEN)[2].1, HOT << 8 | 0xFF);
        assert_eq!(bar(&Shown { held: true, ..plain(0.5) }, SCREEN).len(), 6);
    }

    #[test]
    fn what_a_kill_gave_flashes() {
        let gain = Gain { from: 0.3, bright: 1.0, nuts: false };
        let all = bar(&Shown { gain, ..plain(0.5) }, SCREEN);
        assert_eq!((all.len(), all[4].1), (6, ENDS));
        let [l, _, r, _] = pixels(&all[5], SCREEN);
        assert!((l - (1720.0 + 381.0 * 0.3)).abs() <= 1.5 && (r - (1720.0 + 381.0 * 0.5)).abs() <= 1.5, "{l} {r}");
        assert_eq!(bar(&Shown { gain: Gain { nuts: true, ..gain }, ..plain(0.5) }, SCREEN)[4].1, PURPLE);
        // It fades, a headshot is brighter, and nothing is left of it later.
        assert!(bright(0.0, true) == 1.0 && bright(0.0, false) < bright(0.0, true) && bright(200.0, false) < bright(100.0, false));
        assert_eq!([bright(400.0, false), bright(650.0, true), bright(1e9, true)], [0.0; 3]);
        assert_eq!(bar(&Shown { gain: Gain { from: 0.3, bright: 0.0, nuts: false }, ..plain(0.5) }, SCREEN).len(), 4);
        // Fallen below where that began: nothing is drawn the wrong way round.
        assert!(bar(&Shown { gain, ..plain(0.2) }, SCREEN).iter().all(|p| p.0[2] > 0.0 && p.0[3] > 0.0));
    }

    #[test]
    fn it_blinks_before_it_falls() {
        assert_eq!([blink(None), blink(Some(1000.0)), blink(Some(5000.0))], [1.0; 3]);
        assert!((0..1000).map(|n| blink(Some(f64::from(n)))).all(|b| (0.43..=1.0).contains(&b)));
        assert!((0..1000).any(|n| blink(Some(f64::from(n))) < 0.5));
    }

    #[test]
    fn the_steps_are_marked() {
        let all = bar(&Shown { steps: &[0.75, 0.5, 0.25, 0.01], ..plain(0.6) }, SCREEN);
        // Three of them on both sides; the one behind the sign is not drawn.
        assert_eq!(all.len(), 4 + 6);
        assert_eq!(all[4..].iter().step_by(2).map(|p| p.1 == NOTCH).collect::<Vec<_>>(), [true, false, false]);
    }

    #[test]
    fn it_is_red_and_never_yellow() {
        for n in 0..=100 {
            for at in [0.0, 200.0, 450.0, 777.0] {
                let [_, r, g, b] = colour(n as f32 / 100.0, at).to_be_bytes().map(u32::from);
                assert!(r > 100 && r > 4 * g && r > 4 * b, "{n} {at}: {r} {g} {b}");
            }
        }
        assert_eq!([0.0, BEAT / 2.0, BEAT].map(|at| colour(1.0, at)), [HOT, DEEP, HOT]);
    }

    #[test]
    fn the_sign_hides_the_arrow() {
        for screen in [SCREEN, (1920, 1080), (1366, 768)] {
            let p = sign(BRIGHT, screen);
            let s = screen.1 as f32 / 1440.0;
            let (mx, my) = (p.x + p.wide as f32 / 2.0, p.y + p.high as f32 / 2.0);
            assert!((mx - screen.0 as f32 / 2.0).abs() <= 1.0 && (my - 47.3 * s).abs() <= 1.0);
            for a in 0..64 {
                let (sin, cos) = (a as f32 / 64.0 * std::f32::consts::TAU).sin_cos();
                let at = |r: f32| p.pixels[(my - p.y + sin * r * s) as usize * p.wide + (mx - p.x + cos * r * s) as usize] >> 24;
                assert_eq!(at(14.0), 0xFF);
            }
            assert!(p.pixels.iter().any(|&p| p == 0xFFFF_FFFF));
            assert_eq!(p.pixels[0], 0);
        }
    }
}
