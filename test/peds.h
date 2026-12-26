// Mock people for the mock game (game.c includes this after `cell_count`): who the player aims at, who is
// nearby, the state of each, and what the game reports about a dead one. Also a scene covering all cases.
//   nativeCall:   if (people_native(native_id, cells, result)) return result;   before anything else
//   nativeExists: return people_there(id);
//   the scenes:   else if (!strcmp(scene, "kills")) people_scene();
enum { UP, DOWN, DEAD, GONE };
enum { NOBODY, HIM, HIS_CAR, ANOTHER };
typedef struct { int is, human, hurt, last, by; uint32_t cause; int head, weak; } Person; // head: 1 by a headshot, 2 only the bone says so; weak: a little health is left
static Person people[64];
static int people_loading, people_aimed = -1, people_in_car, people_near, people_missing, people_statistic;
static long people_calls;
static uint64_t people_new = 1; // in every handle: nobody new has the one of somebody before
#define ME_A 0x1234567812345678ull
#define ME_B 7ull
#define CAR_A 0xCA0000000000CA00ull
static uint64_t person_a(int n) { return 0xABC0000000000000ull + (uint64_t)n * 0x100; }

static const uint64_t PEOPLE[] = {
    0xF47CF152597E83EE, 0x6637598F5199C222, 0xD1F0E9882BD42914, 0xD225B15A307E896E, 0xA03313B33C26950B, 0x8F49AC9944BF22DD, 0x8173B594DC070A03, 0x18AFB44582A4E077,
    0x2BFDD4D201674F42, 0xEEBC537984918413, 0x00536222C13D725E, 0x147B8D736C3749B2, 0x4D2D23A6E9001BD5, 0xCA87839BF9056B37, 0x42615B6328A69F09, 0x158C3F087DC97878, 0x92E8F3C3EA28A89F, 0x566D8862467FF9E2, 0xE5D157829F6B52FE, 0x6C660BB25792A0F9, 0x37FD10C1898043D5, 0x6F9A64F38E2B40A7, 0xF467A691A6ACDFDF, 0xA7D6A859FDAD2D4A, 0xBF1794B1E83F8039, 0x8B7745B99260A055,
};
static int people_women;
/// The people stand with their backs to the player.
static int people_back;
static float people_height; // height of the player's shots at them, from 10 m south of them; 0: aimed elsewhere
static int people_there(uint64_t id)
{
    for (size_t i = 0; people_missing && i < sizeof PEOPLE / sizeof *PEOPLE; i++) if (PEOPLE[i] == id) return 0;
    return 1;
}
static void wrong(const char *what) { printf("wrong call: %s (%d cells)\n", what, cell_count); exit(4); }

/// Whether it is one of the natives here; with its answer.
static int people_native(uint64_t id, uint64_t *c, uint64_t *out)
{
    static uint64_t list[5 + 2 * 64];
    size_t known = 0;
    while (known < sizeof PEOPLE / sizeof *PEOPLE && PEOPLE[known] != id) known++;
    if (known == sizeof PEOPLE / sizeof *PEOPLE) return 0;
    if (people_missing) wrong("a native that is not there");
    people_calls++;
    out[0] = out[1] = 0;
    if (id == 0xF47CF152597E83EE || id == 0x6637598F5199C222) {
        if (cell_count != 2 || c[0] || !c[1] || c[1] & 15) wrong("aimed at");
        if (people_aimed < 0 || id != 0xF47CF152597E83EE) return 1;
        uint64_t *to = (uint64_t *)c[1];
        to[0] = people_in_car ? CAR_A + 1 : person_a(people_aimed), to[1] = people_in_car ? 1 : people_new, out[0] = 0xAB01;
        return 1;
    }
    if (id == 0x6F9A64F38E2B40A7) { if (cell_count != 1 || c[0]) wrong("loading"); out[0] = 0xAB00 | people_loading; return 1; }
    if (people_loading) wrong("a question while a save is loaded");
    if (id == 0x37FD10C1898043D5) {
        if (cell_count != 2 || !c[0] || !c[1]) wrong("the statistic");
        const uint32_t *stat = (const uint32_t *)c[0];
        // Only one of the three is there.
        if (stat[0] != 0x9752184E || stat[1] || stat[2] != 0xB3634B85) return 1;
        *(int32_t *)c[1] = people_statistic, out[0] = 0xAB01;
        return 1;
    }
    int me = c[0] == ME_A && c[1] == ME_B;
    if (id == 0x8173B594DC070A03) {
        if (cell_count != 4 || !me || !c[2] || (int32_t)c[3] != -1) wrong("who is near");
        list[2] = people_near;
        for (int i = 0; i < people_near; i++) list[5 + 2 * i] = person_a(i), list[6 + 2 * i] = people_new;
        *(uint64_t *)c[2] = (uint64_t)list;
        return 1;
    }
    if (id == 0xE5D157829F6B52FE) { if (cell_count != 3 || !me) wrong("his car"); out[0] = CAR_A, out[1] = 1; return 1; }
    float at[4] = { 100, 200, 30, 0 };
    if (id == 0x6C660BB25792A0F9 && cell_count != 3) wrong("where");
    if (id == 0x6C660BB25792A0F9 && me) { memcpy(out, at, 16); return 1; }
    if (id == 0xF467A691A6ACDFDF || id == 0xA7D6A859FDAD2D4A) {
        if (cell_count != (id == 0xF467A691A6ACDFDF ? 0 : 1) || cell_count && c[0] != 2) wrong("the camera");
        float from[4] = { 103, 194, 31.6f, 0 }, turned[4] = { people_height ? atanf((people_height - 31.6f) / 10) : .5f, 0, 0, 0 };
        memcpy(out, id == 0xF467A691A6ACDFDF ? from : turned, 16);
        return 1;
    }
    int car = c[0] == CAR_A + 1 && c[1] == 1;
    if (id == 0x8F49AC9944BF22DD) { if (cell_count != 3 || !car) wrong("who sits there"); if ((int32_t)c[2] == -1) out[0] = person_a(people_aimed), out[1] = people_new; return 1; }
    int n = (int)((c[0] - person_a(0)) / 0x100);
    if (!car && (n < 0 || n >= 64 || c[1] != people_new)) wrong("of whom");
    int both = id == 0xEEBC537984918413 || id == 0x00536222C13D725E;
    if (id == 0xBF1794B1E83F8039 && (c[3] || c[4])) wrong("which bone");
    if (cell_count != (both ? 6 : id == 0xBF1794B1E83F8039 ? 5 : id == 0x6C660BB25792A0F9 || id == 0x42615B6328A69F09 || id == 0x92E8F3C3EA28A89F ? 3 : 2)) wrong("cells");
    if (both && (c[2] != ME_A || c[3] != ME_B || c[4] != 1 || c[5])) wrong("by whom");
    Person *p = people + (car ? 63 : n);
    int gone = !car && p->is == GONE;
    switch (id) {
    case 0xD1F0E9882BD42914: out[0] = 0xAB00 | !gone; break;
    case 0xD225B15A307E896E: out[0] = 0xAB00 | (!car && !gone); break;
    case 0xA03313B33C26950B: out[0] = 0xAB00 | car; break;
    // Who is gone is called dead too.
    case 0x18AFB44582A4E077: out[0] = 0xAB00 | (p->is >= DEAD && !p->weak); break;
    case 0x158C3F087DC97878: out[0] = p->weak ? 8 : p->is >= DEAD ? 0 : p->human ? 150 : 15; break;
    case 0x92E8F3C3EA28A89F: out[0] = p->human ? 200 : 15; break;
    case 0xCA87839BF9056B37: out[0] = 0xAB00 | (p->head == 1); break;
    case 0x42615B6328A69F09: if (p->head) *(uint32_t *)c[2] = 0x34C53E77; out[0] = 0xAB01; break;
    case 0x2BFDD4D201674F42: out[0] = 0xAB00 | (p->is == DOWN); break;
    case 0xEEBC537984918413: out[0] = 0xAB00 | p->hurt; break;
    case 0x00536222C13D725E: out[0] = 0xAB00 | p->last; break;
    case 0x147B8D736C3749B2: if (p->by == HIM) out[0] = ME_A, out[1] = ME_B; else if (p->by == HIS_CAR) out[0] = CAR_A, out[1] = 1; else if (p->by == ANOTHER) out[0] = person_a(62), out[1] = 1; break;
    case 0x4D2D23A6E9001BD5: out[0] = p->cause; break;
    case 0x8B7745B99260A055: out[0] = 0xAB00 | !people_women; break;
    case 0x566D8862467FF9E2: out[0] = 0xAB00 | p->human; break;
    case 0xBF1794B1E83F8039:
        at[0] += 3, at[1] += 4;
        if (c[2] == 0x2B3FA955) at[2] += .24f; else if (c[2] == 0x3314F242) at[0] += people_back ? -.11f : .11f, at[2] -= .04f; else if (c[2] == 0x364E7F26) at[0] -= people_back ? -.11f : .11f, at[2] -= .04f; else if (c[2] == 0x34C53E77) at[2] += .56f; else wrong("which bone");
        memcpy(out, at, 16); break;
    case 0x6C660BB25792A0F9: at[0] += 3, at[1] += 4, memcpy(out, at, 16); break;
    }
    return 1;
}

// ---- the scene ----
static int run(double ms, int down);
static void take(int n);
static void refill(void);
static void person(int n, int is, int hurt, int last, int by) { people[n] = (Person) { is, 1, hurt, last, by, by == HIM ? 0x5EA6E528 : 0 }; }
/// Killed by the player, and counted by the game.
static void dead(int n, int hurt, int last, int by) { person(n, DEAD, hurt, last, by), people_statistic++; }
/// So many the mod gave something for.
static double people_given(void)
{
    static char l[4096]; double n = 0; char *at; int k;
    FILE *f = fopen("Berserk.log", "r");
    while (f && fgets(l, sizeof l, f)) if ((at = strstr(l, "  berserk +")) && (at = strstr(at, "%: ")) && sscanf(at + 3, "%d killed", &k) == 1) n += k;
    if (f) fclose(f);
    return n;
}
static int people_wrong;
static void people_check(const char *what, int expected)
{
    static int before; run(300, 0); int now = (int)people_given();
    printf("%s: %d killed%s\n", what, now - before, now - before == expected ? "" : " WRONG"), people_wrong += now - before != expected, before = now;
    // Everybody is new for the next one.
    people_aimed = -1, people_near = 0, people_in_car = 0, run(100, 0);
    for (int i = 0; i < 64; i++) people[i] = (Person) { GONE, 1 };
    run(300, 0), refill(), run(11000, 0), people_new++;
    for (int i = 0; i < 64; i++) person(i, UP, 0, 0, NOBODY);
}
static void people_scene(void)
{
    for (int i = 0; i < 64; i++) person(i, UP, 0, 0, NOBODY);
    take(0), run(5500, 0), people_check("nobody", 0);
    people_aimed = 0, run(200, 1), dead(0, 1, 1, HIM), run(300, 1), people_check("aimed at and shot", 1);
    people_near = 3, run(300, 1), dead(2, 1, 1, HIM), run(300, 0), people_check("only near", 1);
    people_aimed = 0, run(200, 1), person(0, DEAD, 1, 0, ANOTHER), run(300, 0), people_check("finished by another", 0);
    people_near = 3, run(200, 1), person(1, DEAD, 0, 0, ANOTHER), run(300, 0), people_check("killed by another", 0);
    people_aimed = 0, run(200, 1), dead(0, 1, 1, HIM), people[0].head = 1, run(300, 0), people_check("a headshot", 1);
    people_aimed = 0, run(200, 1), dead(0, 1, 1, HIM), people[0].head = 2, run(300, 0), people_check("a headshot by the bone", 1);
    people_aimed = 0, run(200, 1), dead(0, 1, 1, HIM), people[0].weak = 1, people_statistic--, run(3000, 0), people_check("a little health left", 0);
    people_aimed = 0, run(200, 1), person(0, DOWN, 1, 1, NOBODY), run(4000, 0), people_check("down, and lives", 0);
    people_aimed = 0, run(200, 1), people_statistic++, run(400, 0), people_check("counted by the game, and not seen", 1);
    people_loading = 1, run(500, 0), people_loading = 0, people_aimed = 0, run(2000, 1), dead(0, 1, 1, HIM), run(300, 0), people_check("right after a save is loaded", 0), run(4000, 0);
    in_car = 1, run(6500, 0), people_near = 4, run(300, 0), dead(3, 0, 0, HIS_CAR), run(300, 0), in_car = 0, people_check("run over", 1);
    people_near = 6, run(200, 1), dead(0, 1, 1, NOBODY), dead(4, 1, 0, NOBODY), dead(5, 0, 1, NOBODY), run(300, 0), people_check("an explosion", 3);
    people_aimed = 0, run(200, 1), dead(0, 1, 1, HIM), people[0].human = 0, run(300, 0), people_check("an animal", 0);
    people_aimed = 0, run(200, 1), person(0, GONE, 1, 1, HIM), run(300, 0), people_check("gone", 0);
    people_aimed = 0, run(200, 1), person(0, DOWN, 1, 1, NOBODY), run(300, 0), people_aimed = -1, run(4000, 0), dead(0, 1, 1, HIM), run(300, 0), people_check("down, and dead 4 s later", 1);
    person(0, DEAD, 1, 1, HIM), people_aimed = 0, people_near = 1, run(400, 1), people_check("a body that lay there", 0);
    people_in_car = 1, people_aimed = 5, run(200, 1), dead(5, 1, 1, HIM), run(300, 0), people_check("the driver of a car", 1);
    people_near = 30, people_aimed = 29, run(300, 1);
    long calls = people_calls; double from = now_ms;
    run(2000, 1), printf("30 people: %.0f calls a second\n", (people_calls - calls) * 1000 / (now_ms - from));
    for (int i = 0; i < 30; i++) dead(i, 1, 1, HIM);
    run(300, 0), people_check("30 at once (the nearest 24, and whom he aims at)", 30);
    run(1200, 0);
    people_missing = 1, people_aimed = 0, people_near = 3, run(500, 1), dead(0, 1, 1, HIM), run(500, 1), people_check("no such natives", 0);
    printf("%d wrong\n", people_wrong), bad += people_wrong;
}
