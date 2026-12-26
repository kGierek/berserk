#!/bin/sh
# Builds the made-up game and runs the mod in it: run.sh <Berserk.dll> [scene] [FPS]
# The mod: sh build.sh --features local,frames --target-dir target/local (it takes the key without a window in front).
# Scenes: vatra (all fire rates), nokeep (the same, but the game keeps no time below nothing),
# unknown (a rifle that is not in the list), singles (a pistol and a pump shotgun), leave (something else
# in the middle of a long wait), ini, kills (who counts), boost, hold (at its most, and somebody down; the bubbles, in picture-*.raw), meter (the boost in the place of the compass), nocompass (that is not as the mod knows it), nuts (a shot in the balls), nopicture (they cannot be shown), limbs (what a hit tears off), swipe and options (Enhanced Triggers' side), build (another build of the
# game), rival (with RIVAL=<FireRateFix.dll>). OLD=<the test build of before>: that is there too.
set -e
here=$(cd "$(dirname "$0")" && pwd)
out=$(mktemp -d)
x86_64-w64-mingw32-gcc -O1 -Wall -shared -o "$out/ViceHook.dll" "$here/game.c"
x86_64-w64-mingw32-gcc -O1 -Wall -o "$out/mock.exe" "$here/mock.c"
cp "$1" "$out/Berserk.asi"
plugins=Berserk.asi
[ -z "$RIVAL" ] || { cp "$RIVAL" "$out/FireRateFix.asi"; plugins=Berserk.asi,FireRateFix.asi; printf '[FireRateFix]\r\nUpdates = 0\r\n' > "$out/FireRateFix.ini"; }
[ -z "$OLD" ] || { cp "$OLD" "$out/FireModeTest.asi"; plugins=FireModeTest.asi,Berserk.asi; }
# SELECTOR=<shots in a burst>: a mod of that name is there, which does nothing itself.
[ -z "$SELECTOR" ] || { echo 'int DllMain(void *m, unsigned r, void *x) { (void)m, (void)r, (void)x; return 1; }' | x86_64-w64-mingw32-gcc -shared -x c -o "$out/Selector.asi" -; mkdir "$out/Selector"; printf '; burst: 2 to 5\r\nburst = %s\r\n' "$SELECTOR" > "$out/Selector/selector.ini"; plugins=$plugins,Selector.asi; }
cd "$out"
${WINE:-wine} mock.exe $plugins "${2:-vatra}" "${3:-60}" || echo "exit code $?"
grep -v '  F ' Berserk.log | cut -c12-
echo "$out: $(grep -c '  F ' Berserk.log) frames written down, $(wc -c < Berserk.log) bytes"
