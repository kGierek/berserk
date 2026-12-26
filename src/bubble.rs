//! A message that looks like the game's own ones from the phone: a light bubble at the bottom right, with a round
//! picture, who writes, and what. The mod draws it itself, so it is in no history, nothing opens it, and the
//! game knows nothing of it. Its measures are taken from two pictures of the game (2576 x 1078): in 1078ths
//! of the screen's height, as the game's grows with that and keeps to the right edge.

/// The height of the screen in which everything here is measured.
const HIGH: f32 = 1078.0;
/// Its right edge and its bottom, from those of the screen.
const RIGHT: f32 = 36.0;
const BOTTOM: f32 = 28.0;
/// The corners; and the tail: it sticks out so far on the left, and begins so high up.
const ROUND: f32 = 8.0;
const TAIL: (f32, f32) = (8.5, 15.0);
/// From the left edge to the picture's middle, to the name and to the text; and to the right of the text.
const PICTURE: f32 = 32.0;
const NAME: f32 = 65.0;
const TEXT: f32 = 17.5;
const AFTER: f32 = 20.5;
/// From the top: the middle of the picture, where the name stands, the first line, and from there to the next;
/// from the last line to the bottom.
const MIDDLE: f32 = 32.2;
const NAME_AT: f32 = 39.5;
const LINE_AT: f32 = 79.0;
const NEXT: f32 = 29.0;
const BELOW: f32 = 19.75;
const RADIUS: f32 = 16.3;
/// The letters, and what is between those of the text besides.
const LETTERS: f32 = 21.0;
const APART: f32 = 0.64;
/// No line is longer than that; then there is another one.
const LONGEST: f32 = 333.0;

/// 0xRRGGBB, and how much of the game is not to be seen through it.
const LIGHT: u32 = 0xCC_C8C5;
const SOLID: f32 = 0.92;
const DARK: u32 = 0x20_1D24;

/// What the round picture has as its ground.
pub const RED: u32 = 0xC4_2B2B;
pub const BLUE: u32 = 0x2F_6FB5;
pub const GREY: u32 = 0x6E_6A72;

/// The sign on it: berserk's axe, or two arrows for the fire rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Axe,
    Arrows,
}

impl Sign {
    /// In a circle of 1 around 0: how far (x, y) is from it; below nothing on it.
    pub fn far(self, x: f32, y: f32) -> f32 {
        match self {
            Self::Axe => from_axe(x, y),
            Self::Arrows => from_arrows(x, y),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub name: String,
    pub line: String,
    pub ground: u32,
    pub sign: Sign,
}

/// How letters get in: how wide a text is, and the text itself, as 0 to 255 for each pixel, from its left edge
/// and standing at `y`.
pub trait Letters {
    fn wide(&mut self, text: &str, high: f32, bold: bool, apart: f32) -> f32;
    fn put(&mut self, to: &mut Picture, text: &str, x: f32, y: f32, high: f32, bold: bool, apart: f32, colour: u32);
}

/// Premultiplied, 0xAARRGGBB; and where it belongs on the screen, in its pixels.
#[derive(Default)]
pub struct Picture {
    pub wide: usize,
    pub high: usize,
    pub pixels: Vec<u32>,
    pub x: f32,
    pub y: f32,
}

impl Picture {
    /// Over what is there: `much` 0 to 1.
    pub fn over(&mut self, x: usize, y: usize, colour: u32, much: f32) {
        if x >= self.wide || y >= self.high || much <= 0.0 {
            return;
        }
        let to = &mut self.pixels[y * self.wide + x];
        let was = to.to_be_bytes().map(f32::from);
        let [_, r, g, b] = colour.to_be_bytes().map(f32::from);
        let of = |new: f32, was: f32| (new * much + was * (1.0 - much) + 0.5) as u8;
        *to = u32::from_be_bytes([of(255.0, was[0]), of(r, was[1]), of(g, was[2]), of(b, was[3])]);
    }
}

/// Into lines, between words.
fn lines(text: &str, mut wide: impl FnMut(&str) -> f32) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match all.last_mut() {
            Some(last) if wide(&format!("{last} {word}")) <= LONGEST => *last = format!("{last} {word}"),
            _ => all.push(word.to_owned()),
        }
    }
    all
}

/// How far (x, y) is from a rounded box around 0: below nothing inside.
fn from_box(x: f32, y: f32, half: (f32, f32), round: f32) -> f32 {
    let (a, b) = (x.abs() - half.0 + round, y.abs() - half.1 + round);
    a.max(0.0).hypot(b.max(0.0)) + a.max(b).min(0.0) - round
}
/// How far from a line between two points.
fn from_line(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - a.0 - t * dx).hypot(y - a.1 - t * dy)
}

/// The mod's sign, an axe with two blades, in a circle of 1 around 0: how far (x, y) is from it.
fn from_axe(x: f32, y: f32) -> f32 {
    // It leans to the right.
    let (sin, cos) = (0.5f32).sin_cos();
    let (x, y) = (x * cos + y * sin, y * cos - x * sin);
    let handle = from_line(x, y, (0.0, -0.62), (0.0, 0.72)) - 0.065;
    // A blade: a disc, without what two others above and below take out of it.
    let side = x.abs();
    let disc = (side - 0.13).hypot(y + 0.22) - 0.46;
    let cut = |at: f32| 0.36 - (side - 0.13).hypot(y + 0.22 - at);
    let blade = disc.max(cut(-0.52)).max(cut(0.52));
    handle.min(blade)
}

/// Two arrow heads to the right, in the same circle.
fn from_arrows(x: f32, y: f32) -> f32 {
    let head = |at: f32| from_line(x, y.abs(), (at, 0.0), (at - 0.36, 0.40)) - 0.095;
    head(0.08).min(head(0.52))
}

/// The bubble on a screen of that size (in pixels).
pub fn draw(text: &Text, screen: (u32, u32), letters: &mut impl Letters) -> Picture {
    let s = screen.1 as f32 / HIGH;
    let (high, apart) = (LETTERS * s, APART * s);
    let all = lines(&text.line, |t| letters.wide(t, high, false, apart) / s);
    let longest = all.iter().map(|t| letters.wide(t, high, false, apart) / s).fold(0.0, f32::max);
    let wide = (TEXT + longest + AFTER).max(NAME + letters.wide(&text.name, high, true, 0.0) / s + AFTER);
    let tall = LINE_AT + NEXT * all.len().saturating_sub(1) as f32 + BELOW;

    // The bubble stands on whole pixels, with some room around it.
    let room = 2.0;
    let (w, h) = ((wide * s).round(), (tall * s).round());
    let left = (TAIL.0 * s).ceil() + room;
    let mut p = Picture { wide: (left + w + room) as usize, high: (h + 2.0 * room) as usize, ..Picture::default() };
    p.pixels = vec![0; p.wide * p.high];
    p.x = (screen.0 as f32 - RIGHT * s - w).round() - left;
    p.y = (screen.1 as f32 - BOTTOM * s - h).round() - room;
    let round = ROUND * s;
    let tail = (TAIL.0 * s, TAIL.1 * s);
    let ball = (left + PICTURE * s, room + MIDDLE * s, RADIUS * s);
    for y in 0..p.high {
        for x in 0..p.wide {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let (bx, by) = (fx - left, fy - room);
            let mut far = from_box(bx - w / 2.0, by - h / 2.0, (w / 2.0, h / 2.0), round);
            if bx < round && by > h - round {
                // No round corner where the tail is.
                far = (-bx).max(by - h);
            }
            if by > h - tail.1 && bx < round {
                // To the right of the tail's long side, and above the bottom.
                let side = (-(bx * tail.1 + tail.0 * (by - (h - tail.1)))) / tail.0.hypot(tail.1);
                far = far.min(side.max(by - h));
            }
            p.over(x, y, LIGHT, (0.5 - far).clamp(0.0, 1.0) * SOLID);
            let (cx, cy) = (fx - ball.0, fy - ball.1);
            p.over(x, y, text.ground, (0.5 - (cx.hypot(cy) - ball.2)).clamp(0.0, 1.0));
            if cx.hypot(cy) < ball.2 {
                p.over(x, y, 0xFF_FFFF, (0.5 - text.sign.far(cx / ball.2, cy / ball.2) * ball.2).clamp(0.0, 1.0));
            }
        }
    }
    letters.put(&mut p, &text.name, left + NAME * s, room + NAME_AT * s, high, true, 0.0, DARK);
    for (n, line) in all.iter().enumerate() {
        letters.put(&mut p, line, left + TEXT * s, room + (LINE_AT + NEXT * n as f32) * s, high, false, apart, DARK);
    }
    p
}

/// When it comes and goes: so much of it is to be seen, and so far (in 1078ths) below its place it is.
pub fn shown(since: f64, left: f64) -> (f32, f32) {
    let come = (since / COMES).clamp(0.0, 1.0) as f32;
    let come = 1.0 - (1.0 - come) * (1.0 - come);
    (come * (left / GOES).clamp(0.0, 1.0) as f32, (1.0 - come) * 14.0)
}
const COMES: f64 = 160.0;
const GOES: f64 = 250.0;

/// Windows' own letters, drawn four times as large and made small again.
#[cfg(windows)]
pub struct Windows;

#[cfg(windows)]
mod gdi {
    use super::{Letters, Picture, Windows};
    use windows_sys::Win32::Foundation::SIZE;
    use windows_sys::Win32::Graphics::Gdi::*;

    const TIMES: i32 = 4;
    /// Up to whole pixels of the small picture.
    fn whole(n: i32) -> i32 {
        (n + TIMES - 1) / TIMES * TIMES
    }

    /// A place to write, with that font; given back at the end.
    struct Page {
        dc: HDC,
        font: HFONT,
        was: HGDIOBJ,
    }
    impl Page {
        fn new(high: f32, bold: bool, apart: f32) -> Option<Self> {
            // SAFETY: plain GDI calls; what they make is let go in `drop`.
            unsafe {
                let dc = CreateCompatibleDC(std::ptr::null_mut());
                if dc.is_null() {
                    return None;
                }
                let weight = if bold { FW_BOLD } else { FW_NORMAL };
                let font = CreateFontW(
                    -(high * TIMES as f32).round() as i32, 0, 0, 0, weight as i32, 0, 0, 0, u32::from(DEFAULT_CHARSET), u32::from(OUT_TT_PRECIS), u32::from(CLIP_DEFAULT_PRECIS),
                    u32::from(ANTIALIASED_QUALITY), u32::from(FF_SWISS | VARIABLE_PITCH), windows_sys::w!("Arial"),
                );
                let was = SelectObject(dc, font);
                SetTextCharacterExtra(dc, (apart * TIMES as f32).round() as i32);
                Some(Self { dc, font, was })
            }
        }
        fn size(&self, text: &[u16]) -> (i32, i32) {
            let mut size = SIZE { cx: 0, cy: 0 };
            // SAFETY: a text with its length.
            unsafe { GetTextExtentPoint32W(self.dc, text.as_ptr(), text.len() as i32, &mut size) };
            (size.cx, size.cy)
        }
    }
    impl Drop for Page {
        fn drop(&mut self) {
            // SAFETY: made in `new`.
            unsafe {
                SelectObject(self.dc, self.was);
                DeleteObject(self.font);
                DeleteDC(self.dc);
            }
        }
    }
    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    impl Letters for Windows {
        fn wide(&mut self, text: &str, high: f32, bold: bool, apart: f32) -> f32 {
            Page::new(high, bold, apart).map_or(0.0, |p| p.size(&wide(text)).0 as f32 / TIMES as f32)
        }

        fn put(&mut self, to: &mut Picture, text: &str, x: f32, y: f32, high: f32, bold: bool, apart: f32, colour: u32) {
            let Some(page) = Page::new(high, bold, apart) else { return };
            let text = wide(text);
            // Some room to the left and to the right: a letter may stick out.
            let edge = (high as i32 / 4 + 1) * TIMES;
            let (w, h) = page.size(&text);
            let (w, h) = (whole(w + 2 * edge), whole(h + TIMES));
            if text.is_empty() || w > 16_384 || h > 4096 {
                return;
            }
            // SAFETY: a picture of w x h, read after GDI is done with it, and let go; the DC is ours.
            unsafe {
                let mut info: BITMAPINFO = std::mem::zeroed();
                info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
                let mut bits = std::ptr::null_mut();
                let bitmap = CreateDIBSection(page.dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
                if bitmap.is_null() || bits.is_null() {
                    return;
                }
                let was = SelectObject(page.dc, bitmap);
                SetBkMode(page.dc, TRANSPARENT as i32);
                SetTextColor(page.dc, 0xFF_FFFF);
                SetTextAlign(page.dc, TA_BASELINE | TA_LEFT);
                let mut about: TEXTMETRICW = std::mem::zeroed();
                GetTextMetricsW(page.dc, &mut about);
                // Where it stands in the small picture, to a quarter of a pixel.
                let at = |v: f32| ((v * TIMES as f32).round() as i32).div_euclid(TIMES);
                let part = |v: f32| ((v * TIMES as f32).round() as i32).rem_euclid(TIMES);
                let up = whole(about.tmAscent);
                TextOutW(page.dc, edge + part(x), up + part(y), text.as_ptr(), text.len() as i32);
                GdiFlush();
                let pixels = std::slice::from_raw_parts(bits.cast::<u32>(), (w * h) as usize);
                for sy in 0..h / TIMES {
                    for sx in 0..w / TIMES {
                        let mut sum = 0;
                        for row in 0..TIMES {
                            let from = ((sy * TIMES + row) * w + sx * TIMES) as usize;
                            sum += pixels[from..from + TIMES as usize].iter().map(|p| p >> 8 & 0xFF).sum::<u32>();
                        }
                        let (px, py) = (at(x) + sx - edge / TIMES, at(y) + sy - up / TIMES);
                        if sum > 0 && px >= 0 && py >= 0 {
                            to.over(px as usize, py as usize, colour, sum as f32 / (255 * TIMES * TIMES) as f32);
                        }
                    }
                }
                SelectObject(page.dc, was);
                DeleteObject(bitmap);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Letters of half their height, as blocks.
    struct Blocks;
    impl Letters for Blocks {
        fn wide(&mut self, text: &str, high: f32, _: bool, _: f32) -> f32 {
            text.chars().count() as f32 * high / 2.0
        }
        fn put(&mut self, to: &mut Picture, text: &str, x: f32, y: f32, high: f32, bold: bool, apart: f32, colour: u32) {
            let end = x + self.wide(text, high, bold, apart);
            for py in (y - high * 0.7) as usize..y as usize {
                (x as usize..end as usize).for_each(|px| to.over(px, py, colour, 1.0));
            }
        }
    }
    fn text(line: &str) -> Text {
        Text { name: "Berserk".into(), line: line.into(), ground: RED, sign: Sign::Axe }
    }
    fn seen(p: &Picture, x: f32, y: f32) -> u8 {
        (p.pixels[y as usize * p.wide + x as usize] >> 24) as u8
    }

    #[test]
    fn where_it_is() {
        // As in the reference screenshot: one line, from y = 951 to 1050, with the right edge at x = 2540.
        let p = draw(&text("Sounds like a party"), (2576, 1078), &mut Blocks);
        assert_eq!((p.y + 2.0, p.y + p.high as f32 - 2.0, p.x + p.wide as f32 - 2.0), (951.0, 1050.0, 2540.0));
        // Twice as large, twice the size; and on another shape of screen as far from the right edge.
        let q = draw(&text("Sounds like a party"), (3840, 2156), &mut Blocks);
        assert!((q.x + q.wide as f32 - 2.0 - (3840.0 - 72.0)).abs() <= 1.0 && q.high.abs_diff(p.high * 2) <= 5);
    }

    #[test]
    fn its_shape() {
        let p = draw(&text("Sounds like a party"), (2576, 1078), &mut Blocks);
        let (right, bottom) = (p.wide as f32 - 3.0, p.high as f32 - 3.0);
        // Solid in the middle; round at three corners; the tail at the fourth one.
        assert_eq!(seen(&p, right - 30.0, 20.0), 235);
        assert_eq!([(11.0, 2.0), (right, 2.0), (right, bottom)].map(|(x, y)| seen(&p, x, y)), [0; 3]);
        assert!(seen(&p, 5.0, bottom) > 100 && seen(&p, 5.0, bottom - 10.0) == 0 && seen(&p, 12.0, bottom) > 200);
        assert!(p.pixels[..p.wide].iter().all(|&c| c == 0), "room above it");
        // Premultiplied: no colour is more than there is of it.
        assert!(p.pixels.iter().all(|c| c.to_be_bytes()[1..].iter().all(|&v| v <= c.to_be_bytes()[0].saturating_add(1))));
        // The round picture has its ground and the axe.
        let ball: Vec<u32> = (0..30).map(|x| p.pixels[34 * p.wide + 28 + x] & 0xFF_FFFF).collect();
        assert!(ball.contains(&RED) && ball.contains(&0xFF_FFFF), "{ball:x?}");
        let arrows = draw(&Text { sign: Sign::Arrows, ..text("Sounds like a party") }, (2576, 1078), &mut Blocks);
        assert!((arrows.wide, arrows.high) == (p.wide, p.high) && arrows.pixels != p.pixels);
    }

    #[test]
    fn a_long_one_has_more_lines() {
        let one = draw(&text("Fire rate x1.3"), (1920, 1080), &mut Blocks);
        let two = draw(&text("Headshot! Fire rate x2.0, dismemberment +8%"), (1920, 1080), &mut Blocks);
        assert_eq!(two.high - one.high, 29);
        assert!(two.wide < 390);
        // A word that is too long has a line of its own, and nothing at all is no line.
        assert_eq!(lines("a bbbbbbbb c", |t| t.len() as f32 * 60.0), ["a", "bbbbbbbb", "c"]);
        assert!(draw(&text(""), (1920, 1080), &mut Blocks).high > 90);
        // A window that is hardly there.
        draw(&text("x"), (1, 1), &mut Blocks);
    }

    #[test]
    fn it_comes_and_goes() {
        assert_eq!((shown(0.0, 4000.0), shown(1000.0, 3000.0), shown(4000.0, 0.0).0), ((0.0, 14.0), (1.0, 0.0), 0.0));
        assert!((0.1..0.9).contains(&shown(50.0, 3950.0).0) && (0.1..0.9).contains(&shown(3900.0, 100.0).0));
    }
}
