// The made-up game's tables of what a hit tears off, laid out as in build 1.0.2.1, and the two natives with which
// its missions give a person another one (game.c includes this before `make`).
//   make:         gore_make();
//   nativeCall:   if (gore_native(native_id, cells, result)) return result;
//   nativeExists: gore_there(id) && ...
//   after the scripts of a frame: gore_check();
//   the scenes:   else if (!strcmp(scene, "limbs")) gore_scene();
enum { GORE_SIZE = 0x20000, GORE_TABLES = 9, GORE_WEAPONS = 6 };
static uint8_t *gore, *gore_was, *gore_part, *gore_record;
static int gore_missing, gore_bad, gore_refuses;
static struct { uint32_t name; int n; float steps[4][2]; } gore_tables[GORE_TABLES] = {
    { 0xC136448C, 3, { { 5, 0 }, { 15, 0 }, { 25, 0 } } },            // SMGs
    { 0x23D20805, 3, { { 5, 0 }, { 15, 0 }, { 35, 0 } } },            // rifles
    { 0xA6601DDB, 3, { { 5, .2f }, { 15, 0 }, { 25, 0 } } },          // revolvers
    { 0x355266B5, 2, { { 4, .1f }, { 50, 0 } } },                     // shotguns
    { 0x4EE33BD6, 2, { { 5, 1 }, { 15, .1f } } },                     // what explodes
    { 0xBC77FF03, 0 },                                                // clubs
    { 0x3C5995EC, 1, { { 40, .3f } } }, { 0x2971702F, 3, { { 10, 1 }, { 30, .6f }, { 60, .25f } } }, { 0xC2D1A864, 1, { { 5, .05f } } }, // no gun has them
};
static struct { uint32_t hash; int table, harm; } gore_weapons[GORE_WEAPONS] = {
    { 0x5EA6E528, 0, 4 }, { 0x01B42DD9, 1, 4 }, { 0x362C337E, 2, 4 }, { 0xF238661C, 3, 4 }, { 0x27F25C0E, 4, 7 }, { 0xA00FC1E4, -1, 2 },
};
static uint8_t *gore_data(int t) { return gore + 0x4000 + t * 0x100; }
static void gore_make(void)
{
    // Not write-protected as the rest is, and looked at by gore_check: two of the places are there to be written to.
    gore = VirtualAlloc(NULL, GORE_SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE), gore_was = VirtualAlloc(NULL, GORE_SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    uint8_t *list = gore + 0x1000, *weapons = gore + 0x8000;
    block(image + 0x8568000, 0x1000);
    w64(image + 0xAB83EC0, (uint64_t)gore), w64(image + 0x85682A8, (uint64_t)list), w64(image + 0xA922FC0, (uint64_t)weapons);
    w32(list + 8, 0xA2D991F8), w32(list + 0x14, GORE_TABLES + 1), w64(list + 0x18, (uint64_t)(list + 0x100));
    for (int t = 0; t < GORE_TABLES; t++) {
        uint8_t *entry = gore + 0x2000 + t * 0x100, *data = gore_data(t), *steps = data + 0x80;
        w32(list + 0x100 + (t + (t > 2)) * 4, (uint32_t)(entry - gore)); // the fourth place is empty
        w64(entry + 0x10, (uint64_t)data), w32(data + 8, gore_tables[t].name), wf(data + 0x10, -1), w32(data + 0x1C, gore_tables[t].n);
        if (gore_tables[t].n) w64(data + 0x20, (uint64_t)steps);
        for (int i = 0; i < gore_tables[t].n; i++) wf(steps + i * 12, gore_tables[t].steps[i][0]), wf(steps + i * 12 + 4, gore_tables[t].steps[i][1]), w32(steps + i * 12 + 8, 20);
    }
    w32(weapons + 8, 0xE3F5F1A0), w32(weapons + 0x14, GORE_WEAPONS), w64(weapons + 0x18, (uint64_t)(weapons + 0x100));
    for (int w = 0; w < GORE_WEAPONS; w++) {
        uint8_t *entry = weapons + 0x1000 + w * 0x1000, *its = entry + 0x100, *kind = entry + 0x400, *harm = entry + 0x500;
        w32(weapons + 0x100 + w * 4, (uint32_t)(entry - gore)), w32(entry + 0x20, gore_weapons[w].hash), w64(entry + 0x28, (uint64_t)its);
        w64(its + 0x110, (uint64_t)(entry + 0x300)), *(uint16_t *)(its + 0x118) = 1, w64(entry + 0x300, (uint64_t)kind);
        w64(kind + 0x10, (uint64_t)harm), w32(harm + 0x1C, gore_weapons[w].harm);
        if (gore_weapons[w].table >= 0) w64(kind + 0x68, (uint64_t)(gore + 0x2000 + gore_weapons[w].table * 0x100));
    }
    // The player's part; the record in it comes when it is first asked for.
    gore_part = gore + 0x10000;
    component(peds, ped_pools, 3, 0x20, gore_part, 0x340);
    memcpy(gore_was, gore, GORE_SIZE);
}
static uint8_t *gore_rules(void)
{
    if (!gore_record) {
        gore_record = gore + 0x11000, w64(gore_record + 0x38, (uint64_t)ped), w64(gore_part + 0x110, (uint64_t)gore_record);
        memcpy(gore_was + 0x10000, gore + 0x10000, 0x2000);
    }
    return gore_record;
}
static int gore_there(uint64_t id) { return !gore_missing || (id != 0x84A34B66F4F04D1E && id != 0x88C196C67D49FB05); }
static int gore_native(uint64_t id, uint64_t *c, uint64_t *out)
{
    if (id != 0x84A34B66F4F04D1E && id != 0x88C196C67D49FB05) return 0;
    if (gore_missing || cell_count != 3 || c[0] != 0x1234567812345678 || c[1] != 7) { printf("wrong call: whose table\n"); exit(4); }
    uint8_t *r = gore_rules();
    if (gore_refuses) return 1;
    if (id == 0x84A34B66F4F04D1E) w32(r + 0x44, (uint32_t)c[2]); else r[0x1C8] = c[2] != 0;
    out[0] = 0;
    return 1;
}
/// As looked up by the game: chance that a hit with the held gun severs a body part at distance `away` (m).
static float gore_chance(float away)
{
    int t = -1;
    uint32_t his = gore_record ? *(uint32_t *)(gore_record + 0x44) : 0;
    for (int i = 0; his && i < GORE_TABLES; i++) if (*(uint32_t *)(gore_data(i) + 8) == his) t = i;
    for (int w = 0; t < 0 && held >= 0 && w < GORE_WEAPONS; w++) if (gore_weapons[w].hash == guns[held].hash) t = gore_weapons[w].table;
    if (t < 0) return 0;
    for (int i = 0; i < gore_tables[t].n; i++) if (*(float *)(gore_data(t) + 0x80 + i * 12) > away) return *(float *)(gore_data(t) + 0x84 + i * 12);
    return 0;
}
static void gore_tell(const char *when)
{
    printf("%s, %s:", when, held < 0 ? "nothing in hand" : guns[held].name);
    for (int i = 0; i < 4; i++) { static const float away[] = { 2, 12, 28, 200 }; printf(" %.0f%% at %.0f m%s", gore_chance(away[i]) * 100, away[i], i < 3 ? "," : ""); }
    printf("; whole limbs %s\n", gore_record && gore_record[0x1C8] ? "yes" : "no");
}
/// Only the values of the table no gun uses and the two in the player's record; returns how many have changed.
static int gore_check(void)
{
    int changed = 0;
    for (int i = 0; i < GORE_SIZE; i++) {
        if (gore[i] == gore_was[i]) continue;
        uint8_t *steps = gore_data(7) + 0x80; ptrdiff_t s = gore + i - steps, r = gore_record ? gore + i - gore_record : -1;
        changed++;
        if ((s >= 0 && s < 3 * 12 && s % 12 < 8) || (r >= 0x44 && r < 0x48) || r == 0x1C8) continue;
        if (gore_bad++ < 5) printf("STRAY WRITE among the tables: +0x%x\n", i);
    }
    return changed;
}
static void gore_same(const char *what) { int n = gore_check(); printf("%s: %s\n", what, n ? "NOT AS BEFORE" : "all as before"), gore_bad += n != 0; }

static int run(double ms, int down);
static void ini(const char *text);
static void take(int n);
static void load(const char *plugin);
static void unload(int n);
static void gore_kill(int n) { people_aimed = n, run(200, 1), dead(n, 1, 1, HIM), run(250, 0), people_aimed = -1; }
static void gore_scene(const char *plugin)
{
    for (int i = 0; i < 64; i++) person(i, UP, 0, 0, NOBODY);
    // Two kills are the most there is.
    ini("KillBoost = 50%\nHeadshotBoost = off\nMaxBoost = x2\nHoldAtMax = off\nFallAfter = 3\nFallPerSecond = 50%\nResetAfter = off\n"), take(0), run(5500, 0);
    gore_tell("at first"), gore_kill(0), gore_tell("one killed"), gore_same("not at the most"), gore_kill(1), gore_tell("two killed");
    take(1), run(300, 0), gore_tell("another gun"), take(2), run(300, 0), gore_tell("a third"), take(3), run(300, 0), gore_tell("a pump");
    take(4), run(300, 0), gore_tell("one the game does not list"), gore_same("and that"), gore_kill(2), take(-1), run(700, 0), gore_same("nothing in his hand"), take(0), run(300, 0), gore_tell("the first again");
    run(4500, 0), gore_same("it falls"), gore_kill(3), gore_kill(4), gore_tell("two more");
    ini("KillBoost = 50%\nDismemberSMGs = 25%\nFallAfter = 30\n"), run(2300, 0), gore_tell("+25%"), ini("KillBoost = 50%\nDismemberAtMax = off\nFallAfter = 30\n"), run(2300, 0), gore_same("off");
    ini("KillBoost = 50%\nFallAfter = 30\n"), run(2300, 0), gore_tell("+8%"), unload(0), gore_same("unloaded in the midst of it");
    load(plugin), run(5500, 0), gore_kill(5), gore_kill(6), gore_tell("loaded again");
    // A mission comes along, and later goes.
    w32(gore_record + 0x44, 0xC2D1A864), memcpy(gore_was + 0x11000, gore + 0x11000, 0x1000), run(900, 0), gore_tell("a mission's own"), gore_same("the mission's stays"), run(3500, 0), gore_same("and stays");
    w32(gore_record + 0x44, 0), memcpy(gore_was + 0x11000, gore + 0x11000, 0x1000), run(3500, 0), gore_tell("the mission is over");
    people_loading = 1, run(300, 0), people_loading = 0, run(300, 0);
    ini("KillBoost = off\nHeadshotBoost = off\n"), run(2300, 0), gore_same("no boost");
    gore_refuses = 1, ini("KillBoost = 50%\nFallAfter = 30\n"), run(2300, 0), gore_kill(7), gore_kill(8), gore_tell("the game does not take it"), gore_same("it does not"), gore_refuses = 0;
    gore_missing = 1, run(3500, 0), gore_same("no such natives"), gore_missing = 0;
}
