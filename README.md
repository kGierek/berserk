# Berserk

Every kill makes your guns fire faster in GTA VI, up to twice as fast. Keep killing and it stays; stop,
and it falls. A plugin (`.asi`) for **VISE** (recommended), also made for **ViceHook**.

## Two modes

Each one switches the other off. Both keys can be changed in `Berserk.ini`.

- **Berserk (`B`):** your kills make your guns faster.
- **Fire rate (`N`):** your guns are always slower or faster: Slow (x0.75), Normal (x1), Fast (x1.5),
  Chaos (x3) or Custom, also for each gun on its own. The key takes the next one.

A message like a text on the in-game phone tells you what you switched.

With **Enhanced Triggers** 0.3.0 or newer (https://github.com/kGierek/enhanced-triggers) you can also take the next fire
rate with a swipe on the DualSense's touchpad, and change Berserk's settings in its menu, on a page of their own.

## Berserk

- **A kill** gives +10%, up to +100%: twice as fast
- **A headshot** gives +5% more
- **A nutshot** gives +5%, whether he dies or not, but not again soon for the same man: from the front, or from
  behind and below between the legs
- **A chain:** each kill within 5 seconds of the last one gives 3% more than that one did, up to 12%
- **Automatic guns:** headshots and nutshots soon after one another give only a fifth of that
- **Enemies who are down but alive** (the yellow mark) give nothing, but the boost does not fall for a moment
- **It falls** 5 seconds after your last kill, faster the higher it is, and rests at 75, 50 and 25%. Not while you
  reload, and in slow motion it falls slower too
- **At its most** it stays there 5 seconds longer, and your hits tear off more, by the type of your gun
  (dismemberment has to be on in the game's settings)
- **The meter** takes the place of the compass at the top while berserk is on. It can be switched off
- **Hard mode:** harder to get and sooner lost, but chains give more

Only bullets make headshots and nutshots. Explosions and cars give a plain kill.

**Fire Rate Fix is built in:** Normal fires at the gun's real speed, whatever your FPS. If you have the Fire Rate Fix
mod too, remove it or set `Enabled = 0` in its ini: until then Berserk waits and tells you so.

A gun can fire once per frame at most, so at low FPS a fast gun may not get as fast as the meter says.

## Install

1. You need **VISE** 0.9.9 or newer (recommended, https://github.com/letilav0/VISE) or **ViceHook**
   (https://github.com/0x000NULL/vicehook). With an older VISE the messages and the meter's sign cannot be seen;
   set `Messages = Line` in `Berserk.ini` to get them as plain text.
2. Close the game and copy `Berserk.asi` to:
   - **VISE:** the `plugins` folder
   - **ViceHook:** the `mods` folder, next to `ViceHook.dll`

   Put it in only one of them.
3. Start the game. Berserk is on from the start.

To remove it, delete `Berserk.asi`, `Berserk.ini` and the `Berserk` logs. It does not write to your saves.

## Settings

`Berserk.ini` appears next to the mod (with ViceHook next to `ViceHook.dll`), with every option explained: what each
kill, headshot, nutshot and chain gives, when and how fast the boost falls, how much is torn off with which gun, the
keys, the messages and the meter. Nearly all of it can be switched off. Changes work within two seconds, also in the game (`Log` from its next start).

## What has been tested

- In game, with VISE 0.9.10: both modes, the meter, the messages, chains, nutshots, dismemberment, and the
  settings page and swipes of Enhanced Triggers.
- Not yet: Hard mode, ViceHook without VISE, and SELECTOR next to the newest version. Reports are welcome.

## Reporting bugs

Open an issue and attach `Berserk.log`, which is next to `Berserk.ini`. The log of the game before is kept as `Berserk.old.log`.

## Build

`sh build.sh` on Linux with Rust (and its `rust-src`) and mingw-w64 makes `Berserk.dll`: rename it to `Berserk.asi`.
`cargo test --release` runs the tests, and `test/run.sh` tries the mod
in a made-up game under Wine (how is written at its top).

## Credits

- **lagman** (kGierek): idea, testing, this mod
- **BotzillaX** (Better Gore): how the game decides what a hit tears off
- **Kerosene:** the guns, people nearby, and who counts as dead
- **nModMenu:** the head's bone
- **q8j-dev:** where the game asks whether the compass is on
- **rage.tools:** names of the game's functions
- **VISE** and **VIper:** where the game keeps the weapon in your hand
- **ViceHook** (Ethan Aldrich): the plugin loader

GPL-3.0-or-later, see `LICENSE`. The licences of Kerosene and nModMenu are in `THIRD-PARTY.md`.
