//! Provides the options of Berserk.ini to another mod's menu: Enhanced Triggers displays them on a page. It
//! finds two functions in shared memory (see `share`), reads all options from the first as text, and passes the
//! selection to the second. New options here need no change there. The ini is updated as with a manual edit.

use std::sync::Mutex;

use crate::guns;
use crate::settings::{self, HARD, RATES, USUAL, parse, with};

/// Of the numbers that a line can have, `on` is the mod's own; what the others are.
enum Kind {
    OnOff,
    /// Percent: `off` if so, then these.
    Percent(f32, bool, &'static [u32]),
    Seconds(f32, bool, &'static [u32]),
    /// The value, and how it is shown.
    These(&'static [(&'static str, &'static str)]),
}
use Kind::*;

struct Choice {
    name: String,
    title: String,
    kind: Kind,
    help: &'static str,
}

fn all(hard: bool) -> Vec<(&'static str, Vec<Choice>)> {
    let l = if hard { HARD } else { USUAL };
    let o = |name: &str, title: &str, kind: Kind, help: &'static str| Choice { name: name.into(), title: title.into(), kind, help };
    let mut limbs = vec![o("DismemberAtMax", "More dismemberment", OnOff, "At full boost your hits tear off more. Dismemberment has to be on in the game's settings.")];
    limbs.extend(guns::TYPES.iter().map(|t| {
        let title: String = t.0.chars().enumerate().flat_map(|(n, c)| [(n > 0 && c.is_uppercase() && t.0 != "SMGs").then_some(' '), Some(c.to_ascii_lowercase()).filter(|_| n > 0 && t.0 != "SMGs").or(Some(c))]).flatten().collect();
        o(&format!("Dismember{}", t.0), &title, Percent(t.2, true, &[5, 10, 15, 25, 50, 75, 100]), "How much more likely every hit tears something off at full boost.")
    }));
    vec![
        ("Mode", vec![
            o("Enabled", "Mod", OnOff, "Off: every gun fires as the game has it."),
            o("Berserk", "Berserk", OnOff, "Kills make your guns faster. Switches the fire rate back to normal."),
            o("FireRate", "Fire rate", These(&[("Slow", "Slow (x0.75)"), ("Normal", "Normal (x1)"), ("Fast", "Fast (x1.5)"), ("Chaos", "Chaos (x3)"), ("Custom", "Custom")]), "Your guns are always slower or faster. Anything but normal switches Berserk off."),
            o("Custom", "Custom fire rate", These(&[("0.25", "x0.25"), ("0.5", "x0.5"), ("0.75", "x0.75"), ("1.25", "x1.25"), ("1.5", "x1.5"), ("2", "x2"), ("2.5", "x2.5"), ("3", "x3"), ("4", "x4"), ("5", "x5")]), "How fast Custom is. Single guns can have their own in Berserk.ini."),
            o("HardMode", "Hard mode", OnOff, "The boost is harder to get and sooner lost, but chains give more."),
        ]),
        ("Boost", vec![
            o("KillBoost", "Kill", Percent(l.kill, true, &[5, 15, 20, 25, 50]), "Every kill makes your guns so much faster."),
            o("HeadshotBoost", "Headshot", Percent(settings::HEAD, true, &[10, 15, 25, 50]), "A kill by a headshot gives so much more."),
            o("NutshotBoost", "Nutshot", Percent(settings::NUTS, true, &[10, 15, 25, 50]), "A shot in the balls gives so much, whether he dies or not."),
            o("AutomaticRepeats", "Repeats with automatics", Percent(settings::AGAIN, true, &[10, 50, 100]), "With an automatic gun, headshots and nutshots soon after one another give only so much of that."),
            o("ChainBoost", "Chain", Percent(l.chain, true, &[1, 2, 5, 10]), "Each kill soon after the last one gives so much more than that one did."),
            o("ChainMax", "Chain, at most", Percent(l.chain_most, false, &[6, 20, 30, 50]), "A chain never gives more than that for one kill."),
            o("ChainTime", "Chain time", These(&[("3", "3 s"), ("5", "5 s"), ("8", "8 s"), ("10", "10 s"), ("15", "15 s")]), "How soon the next kill has to come."),
            o("MaxBoost", "Full boost", These(&[("x1.25", "x1.25"), ("x1.5", "x1.5"), ("x1.75", "x1.75"), ("x2", "x2"), ("x2.5", "x2.5"), ("x3", "x3"), ("x4", "x4"), ("x5", "x5")]), "At most your guns are so many times as fast."),
        ]),
        ("Fall", vec![
            o("FallAfter", "Starts after", Seconds(l.fall_after, false, &[2, 3, 8, 10, 15, 30]), "So long after your last kill the boost begins to fall."),
            o("FallPerSecond", "Speed", These(if hard { &[("5%", "5% a second"), ("on", "5% to 18% (default)"), ("10%", "10% a second"), ("20%", "20% a second"), ("30%", "30% a second"), ("50%", "50% a second")] } else { &[("5%", "5% a second"), ("on", "5% to 15% (default)"), ("10%", "10% a second"), ("20%", "20% a second"), ("30%", "30% a second"), ("50%", "50% a second")] }), "How much of the boost is lost every second."),
            o("Steps", "Rests on the way", These(&[("off", "Off"), ("on", "75, 50, 25%")]), "On its way down the boost stays at these for a moment."),
            o("StepHold", "Rest", Seconds(l.step_hold, false, &[1, 3, 5]), "How long it stays there."),
            o("HoldAtMax", "Hold at full boost", Seconds(settings::HOLD, true, &[3, 8, 10]), "At full boost it stays there so much longer."),
            o("HoldOnDowned", "Hold on downed", Seconds(settings::DOWN, true, &[1, 5, 10]), "An enemy who is down but alive stops the fall for so long."),
            o("HoldOnReload", "Hold on reload", OnOff, "The boost does not fall while you reload."),
            o("ResetAfter", "Gone after", These(&[("off", "Off"), ("10", "10 s"), ("15", "15 s"), ("20", "20 s"), ("30", "30 s"), ("60", "60 s")]), "So long after your last kill the boost is gone, whatever is left."),
        ]),
        ("Dismemberment at full boost", limbs),
        ("Display", vec![
            o("CompassMeter", "Meter instead of compass", OnOff, "While Berserk is on, its meter is where the compass is."),
            o("HitText", "Headshot and nutshot text", OnOff, "HEADSHOT! and NUT SHOT! RESPECT under the meter."),
            o("Messages", "Messages", These(&[("Phone", "Phone"), ("Line", "Line"), ("off", "Off")]), "What you switched, like a text on the phone, or as a line at the bottom left."),
            o("Log", "Log", OnOff, "Writes Berserk.log. From the next start of the game."),
        ]),
    ]
}

impl Kind {
    /// The values for the ini, and how each is shown.
    fn values(&self) -> Vec<(String, String)> {
        let numbers = |made: f32, off: bool, others: &[u32], as_text: &dyn Fn(f32) -> (String, String)| {
            let mut n: Vec<f32> = others.iter().map(|&x| x as f32).filter(|x| (x - made).abs() > 0.01).chain([made]).collect();
            n.sort_by(f32::total_cmp);
            let of = n.into_iter().map(|x| if x == made { ("on".into(), as_text(x).1 + " (default)") } else { as_text(x) });
            off.then(|| ("off".into(), "Off".into())).into_iter().chain(of).collect()
        };
        match self {
            OnOff => vec![("off".into(), "Off".into()), ("on".into(), "On".into())],
            These(all) => all.iter().map(|&(v, t)| (v.into(), t.into())).collect(),
            &Percent(made, off, others) => numbers((made * 100.0).round(), off, others, &|x| (format!("{x}%"), format!("{x}%"))),
            &Seconds(made, off, others) => numbers(made, off, others, &|x| (format!("{x}"), format!("{x} s"))),
        }
    }
}

/// What the line says, the last one that says something, as it is read.
fn says(text: &str, name: &str) -> Option<String> {
    let before_guns = text.lines().take_while(|l| !l.trim().to_lowercase().starts_with("[guns"));
    before_guns.filter_map(|l| l.split(';').next()?.split_once('=')).filter(|(n, v)| n.trim().eq_ignore_ascii_case(name) && !v.trim().is_empty()).last().map(|(_, v)| v.trim().to_owned())
}

/// One line each, its parts with tabs between: `#`, the heading; or the name, the title, the value now, all values as
/// `value=shown` with `|` between, and what it does.
fn list(text: &str) -> String {
    let now = parse(text, &mut vec![]);
    let mut out = String::new();
    for (heading, options) in all(now.hard) {
        out += &format!("#\t{heading}\n");
        for o in options {
            let mut values = o.kind.values();
            let said = says(text, &o.name);
            let same = |v: &str| parse(&with(text, &o.name, v), &mut vec![]) == now;
            // The mode is what counts, not what the two lines say.
            let value = match o.name.as_str() {
                "Berserk" => Some(if now.berserk { "on" } else { "off" }.to_owned()),
                "FireRate" => Some(RATES[now.rate].0.to_owned()),
                _ => values.iter().find(|v| said.as_ref().is_some_and(|s| s.eq_ignore_ascii_case(&v.0))).or_else(|| values.iter().find(|v| same(&v.0))).map(|v| v.0.clone()),
            };
            // Custom number.
            let value = value.unwrap_or_else(|| {
                let own: String = said.unwrap_or_default().chars().filter(|c| !"\t|=".contains(*c)).collect();
                values.insert(0, (own.clone(), own.clone()));
                own
            });
            let values: Vec<String> = values.into_iter().map(|(v, t)| format!("{v}={t}")).collect();
            out += &format!("{}\t{}\t{value}\t{}\t{}\n", o.name, o.title, values.join("|"), o.help);
        }
    }
    out
}

/// The ini as it is, with what was chosen and is not in the file yet; and the list made of it.
struct State {
    text: String,
    list: Option<String>,
    asked: Vec<(String, String)>,
}
static STATE: Mutex<State> = Mutex::new(State { text: String::new(), list: None, asked: vec![] });
fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The ini was read, or it says something else in a moment.
pub fn is(text: impl FnOnce(&str) -> String) {
    let mut s = state();
    let text = text(&s.text);
    if text != s.text {
        (s.text, s.list) = (text, None);
    }
}
/// The lines to change in the file, once.
pub fn asked() -> Vec<(String, String)> {
    std::mem::take(&mut state().asked)
}

fn choose(name: &str, value: &str) -> bool {
    let mut s = state();
    let value = value.trim();
    let hard = parse(&s.text, &mut vec![]).hard;
    let Some(name) = all(hard).into_iter().flat_map(|(_, o)| o).map(|o| o.name).find(|n| n.eq_ignore_ascii_case(name)) else { return false };
    if value.is_empty() || value.len() > 40 || value.chars().any(|c| c.is_control() || ";=[]".contains(c)) {
        return false;
    }
    let mut wrong = vec![];
    parse(&format!("{name} = {value}"), &mut wrong);
    if !wrong.is_empty() {
        return false;
    }
    let mut lines = vec![(name.clone(), value.to_owned())];
    // One mode switches the other off.
    if name == "Berserk" && parse(&format!("Berserk = {value}"), &mut vec![]).berserk {
        lines.push(("FireRate".into(), RATES[settings::NORMAL].0.into()));
    } else if name == "FireRate" && !value.eq_ignore_ascii_case(RATES[settings::NORMAL].0) {
        lines.push(("Berserk".into(), "off".into()));
    }
    for (name, value) in &lines {
        s.text = with(&s.text, name, value);
    }
    s.list = None;
    s.asked.extend(lines);
    true
}

/// For the other mod, from a script of its own: writes the list (UTF-8, no 0 at the end) if `size` bytes are enough
/// for it, and says how many it takes. 0: nothing to choose now.
pub unsafe extern "C" fn options(to: *mut u8, size: u32) -> u32 {
    std::panic::catch_unwind(|| {
        let mut s = state();
        if s.text.is_empty() {
            return 0;
        }
        if s.list.is_none() {
            s.list = Some(list(&s.text));
        }
        let list = s.list.as_deref().unwrap_or("");
        if !to.is_null() && list.len() <= size as usize {
            // SAFETY: the caller's memory, as large as it says.
            unsafe { std::ptr::copy_nonoverlapping(list.as_ptr(), to, list.len()) };
        }
        list.len() as u32
    })
    .unwrap_or(0)
}
/// The same: another value for one of them, both UTF-8. 1: it is taken, and in the list at once.
pub unsafe extern "C" fn choose_option(name: *const u8, name_size: u32, value: *const u8, value_size: u32) -> u32 {
    if name.is_null() || value.is_null() || name_size > 100 || value_size > 100 {
        return 0;
    }
    // SAFETY: the caller's memory, as large as it says.
    let [name, value] = unsafe { [std::slice::from_raw_parts(name, name_size as usize), std::slice::from_raw_parts(value, value_size as usize)] };
    std::panic::catch_unwind(|| matches!((str::from_utf8(name), str::from_utf8(value)), (Ok(n), Ok(v)) if choose(n, v))).unwrap_or(false).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, name: &str) -> Vec<String> {
        list(text).lines().map(|l| l.split('\t').map(str::to_owned).collect::<Vec<_>>()).find(|l| l[0] == name).unwrap()
    }

    #[test]
    fn everything_in_it_is_understood() {
        for text in [settings::TEXT.to_owned(), with(settings::TEXT, "HardMode", "on")] {
            let mut names = 0;
            for l in list(&text).lines() {
                let l: Vec<&str> = l.split('\t').collect();
                if l[0] == "#" {
                    assert_eq!(l.len(), 2);
                    continue;
                }
                names += 1;
                assert!(l.len() == 5 && l.iter().all(|p| !p.is_empty()), "{l:?}");
                let values: Vec<&str> = l[3].split('|').map(|v| v.split_once('=').unwrap().0).collect();
                assert_eq!(values.iter().filter(|v| **v == l[2]).count(), 1, "{l:?}");
                for v in values {
                    let mut wrong = vec![];
                    parse(&with(&text, l[0], v), &mut wrong);
                    assert!(wrong.is_empty(), "{wrong:?}");
                }
            }
            // All of the ini but the two keys.
            let mine = settings::TEXT.split("[Guns]").next().unwrap().lines().filter(|l| !l.starts_with(';') && l.contains('=')).count();
            assert_eq!(names, mine - 2);
        }
    }

    #[test]
    fn what_a_line_looks_like() {
        assert_eq!(line(settings::TEXT, "KillBoost")[..4], ["KillBoost", "Kill", "on", "off=Off|5%=5%|on=10% (default)|15%=15%|20%=20%|25%=25%|50%=50%"]);
        assert_eq!(line(&with(settings::TEXT, "HardMode", "on"), "KillBoost")[3], "off=Off|5%=5%|on=8% (default)|15%=15%|20%=20%|25%=25%|50%=50%");
        assert_eq!(line(settings::TEXT, "DismemberAssaultRifles")[1..4], ["Assault rifles", "on", "off=Off|5%=5%|10%=10%|on=12% (default)|15%=15%|25%=25%|50%=50%|75%=75%|100%=100%"]);
        assert_eq!(line(settings::TEXT, "DismemberSMGs")[1], "SMGs");
        // Alternative notation, and a custom number.
        assert_eq!(line(&with(settings::TEXT, "KillBoost", "0.25"), "KillBoost")[2], "25%");
        let own = line(&with(settings::TEXT, "KillBoost", "33%"), "KillBoost");
        assert!(own[2] == "33%" && own[3].starts_with("33%=33%|off=Off|"), "{own:?}");
    }

    #[test]
    fn one_is_chosen() {
        let path = std::env::temp_dir().join(format!("Berserk-options-{}.ini", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut ini = settings::Ini::open(Some(path.clone()));
        let now = |name: &str| {
            let mut buf = vec![0u8; 20000];
            // SAFETY: the buffer and its size.
            let n = unsafe { options(buf.as_mut_ptr(), buf.len() as u32) } as usize;
            assert!(n > 1000 && n == unsafe { options(std::ptr::null_mut(), 0) } as usize);
            String::from_utf8(buf[..n].to_vec()).unwrap().lines().find(|l| l.starts_with(&format!("{name}\t"))).unwrap().split('\t').nth(2).unwrap().to_owned()
        };
        let set = |name: &str, value: &str| unsafe { choose_option(name.as_ptr(), name.len() as u32, value.as_ptr(), value.len() as u32) };
        let file = || std::fs::read_to_string(&path).unwrap();
        assert_eq!((set("KillBoost", "25%"), now("KillBoost").as_str()), (1, "25%"));
        assert!(file().contains("KillBoost = on\r\n") && ini.look() && ini.now.kill == 0.25 && file().contains("KillBoost = 25%\r\n"));
        assert!(!ini.look() && now("KillBoost") == "25%");
        // Of the two modes only one.
        assert_eq!(set("FireRate", "Chaos"), 1);
        assert!(now("Berserk") == "off" && now("FireRate") == "Chaos" && ini.look() && !ini.now.berserk && ini.now.rate == 3);
        assert_eq!(set("Berserk", "on"), 1);
        assert!(now("FireRate") == "Normal" && ini.look() && ini.now.berserk && ini.now.rate == settings::NORMAL);
        // By the key: here at once, in the file later; and what is chosen meanwhile does not undo it.
        ini.choose(1);
        assert!(now("FireRate") == "Fast" && now("Berserk") == "off" && file().contains("\r\nBerserk = on\r\n"));
        assert_eq!(set("HitText", "off"), 1);
        assert!(ini.look() && !ini.now.hit_text && ini.now.rate == 2 && !ini.now.berserk && file().contains("FireRate = Fast\r\n") && now("FireRate") == "Fast");
        // What cannot be.
        for (name, value) in [("KillBoost", "much"), ("KillBoost", ""), ("Nothing", "on"), ("BerserkKey", "C"), ("Log", "on\r\nEnabled = off"), ("Log", "on ; no")] {
            assert_eq!(set(name, value), 0, "{name} {value}");
        }
        assert!(!ini.look());
        let _ = std::fs::remove_file(&path);
    }
}
