// A made-up ViceHook.dll with a made-up game in it, to try the mod under Wine: the
// image with its clock and component tables at the addresses of build 1.0.2.1, a ped with a
// few guns, and their timer as it was recorded in the real game (Fire Rate Fix, 2026-12-25).
// What is not known of the real one is a choice here. While a script runs, everything but the
// timers is write-protected, and after it each timer is looked at: only the wait may have been
// written to, and only in the frame of a shot, in the wait after it, in a pump's stroke, or when it is
// ready: there the game does not look at it.
//
//   mock.exe <plugins, with a comma between> <scene> <FPS>
//
// LET_GO=past: the wait of an automatic gun runs on past its end until the next pull;
// LET_GO=stays: right after a shot the state of the shot runs on until then; otherwise it gets
// ready as a pistol does. SKIPS=1: a frame in a hundred goes by without the scripts. EMPTY=runs:
// with no rounds left the state after the last shot runs on until it is loaded.
#include <windows.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define API __declspec(dllexport)
#define IMAGE 0xB06D000u
#define BUILD 1794606036u
typedef void (*Entry)(void);
typedef void (*KeyHandler)(DWORD, WORD, BYTE, BOOL, BOOL, BOOL, BOOL);

static uint8_t *image;
static struct { uint8_t *at; size_t size; } blocks[64];
static int block_count;
static struct { HMODULE module; Entry entry, unload; void *fiber; } plugins[4];
static int plugin_count, other_build;
static void *main_fiber;
static KeyHandler keys[4];
static int key_count;
static uint64_t native_id, cells[16], result[4];
static int cell_count;
static double now_ms = 5000000.25;
static int bad, in_car;
#include "peds.h"
static char lines[8][512];
static int line_count;

// ---- the game ----
enum { READY, FIRED, WAITING, STROKE1, STROKE2, LOADING, DRAWN };
static const char *const STATES[] = { "ready", "fired", "waiting", "stroke 1", "stroke 2", "loading", "drawn" };
enum { GETS_READY, PAST, STAYS };
static int let_go, skips, draws = 1;
typedef struct {
    uint32_t hash; const char *name; float gap; int size, automatic; float strokes[2];
    uint8_t *weapon, *def, *part; float *timer;
    int state, rounds, was, kept; uint32_t fired_at, before_at;
} Gun;
static Gun guns[] = {
    { 0x5EA6E528, "BZI Vatra", .0632f, 50, 1 },
    { 0x01B42DD9, "Kozlov Hind", .1f, 30, 1 },
    { 0x362C337E, "pistol", .16f, 15, 0 },
    { 0xF238661C, "pump shotgun", .33f, 8, 0, { .2f, .1f } },
    { 0x12345678, "an unknown rifle", .09f, 30, 1 },
};
enum { GUNS = sizeof guns / sizeof *guns };
static int held = -1, trigger, keeps = 1, due, shooting;
static double last_dt = 16.7, fps = 60;
static int runs_on;
static uint8_t *ped, *part19, *record, *pool_items, *peds, *ped_pools, *objects, *object_pools;
static uint32_t rnd = 12345;

static double chance(void) { rnd ^= rnd << 13; rnd ^= rnd >> 17; rnd ^= rnd << 5; return rnd / 4294967296.0; }
static uint8_t *block(uint8_t *at, size_t size)
{
    size = (size + 0xFFF) & ~(size_t)0xFFF;
    uint8_t *p = VirtualAlloc(at, size, at ? MEM_COMMIT : MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    blocks[block_count].at = p, blocks[block_count++].size = size;
    return p;
}
static void lock_game(int on)
{
    DWORD old;
    for (int i = 0; i < block_count; i++)
        if (!VirtualProtect(blocks[i].at, blocks[i].size, on ? PAGE_READONLY : PAGE_READWRITE, &old)) { printf("protect %d failed\n", i); exit(3); }
}
// Writing past the protection works, so everything is compared too: all but most of the image.
static struct { uint8_t *at, *copy; size_t size; } parts[64];
static int part_count, stray;
static void watch(uint8_t *at, size_t size) { parts[part_count].at = at, parts[part_count].size = size, parts[part_count++].copy = VirtualAlloc(NULL, size, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE); }
static void look(int after)
{
    for (int i = 0; i < part_count; i++) {
        if (!after) { memcpy(parts[i].copy, parts[i].at, parts[i].size); continue; }
        if (!memcmp(parts[i].copy, parts[i].at, parts[i].size)) continue;
        for (size_t k = 0; k < parts[i].size; k++) if (parts[i].copy[k] != parts[i].at[k]) { if (stray++ < 5) printf("STRAY WRITE: part %d at +0x%llx\n", i, (unsigned long long)k); break; }
    }
}
static void w32(uint8_t *p, uint32_t v) { memcpy(p, &v, 4); }
static void wf(uint8_t *p, float v) { memcpy(p, &v, 4); }
static void w64(uint8_t *p, uint64_t v) { memcpy(p, &v, 8); }

static void component(uint8_t *table, uint8_t *pools, int slot, int number, uint8_t *at, uint64_t size)
{
    uint16_t place = 1;
    memcpy(table + (slot * 80 + number) * 2, &place, 2);
    w64(pools + number * 16, (uint64_t)at - size), w64(pools + number * 16 + 8, size);
}
static void take(int n)
{
    held = n;
    if (n >= 0) component(objects, object_pools, n + 5, 0x1D, guns[n].part, 0x2100);
    if (n >= 0 && draws) guns[n].state = DRAWN, guns[n].timer[0] = guns[n].timer[1] = 0;
    w32(record + 0x18, n < 0 ? 0x1FFFF : 0x1540000 | (n + 2));
}
#include "gore.h"
#include "compass.h"
static int film; // one is shown, without a HUD
static void make(void)
{
    image = VirtualAlloc(NULL, IMAGE, MEM_RESERVE, PAGE_READWRITE);
    block(image, 0x1000), block(image + 0xA900000, IMAGE - 0xA900000);
    ped = block(0, 0x4000), peds = block(0, 0x4000), ped_pools = block(0, 0x1000), objects = block(0, 0x4000), object_pools = block(0, 0x1000);
    pool_items = block(0, 0x4000), part19 = block(0, 0x1000), record = block(0, 0x1000);
    memset(peds, 0xFF, 0x4000), memset(objects, 0xFF, 0x4000);
    w64(image + 0xAB56E38, (uint64_t)ped), w32(ped + 0x9C, 0x60003);
    w32(image + 0xABBEECC, 80), w64(image + 0xABBEED8, (uint64_t)peds), w64(image + 0xABBEEE8, (uint64_t)ped_pools);
    w32(image + 0xABBE024, 80), w64(image + 0xABBE030, (uint64_t)objects), w64(image + 0xABBE040, (uint64_t)object_pools);
    component(peds, ped_pools, 3, 0x19, part19, 0x900);
    w64(part19 + 0x88, (uint64_t)record);
    uint8_t *pool = block(0, 0x1000);
    w64(image + 0xABBE2E8, (uint64_t)pool), w64(pool, (uint64_t)pool_items), w32(pool + 8, 0x200);
    for (int i = 0; i < GUNS; i++) {
        Gun *g = guns + i;
        uint8_t *all = block(0, 0x8000), *timer = VirtualAlloc(NULL, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
        g->weapon = all, g->def = all + 0x2000, g->part = all + 0x4000, g->timer = (float *)(timer + 0x30);
        w64(g->weapon + 0x28, (uint64_t)g->def), w32(g->def + 0x20, g->hash);
        w64(g->part + 0x1F08, (uint64_t)g->weapon), w64(g->weapon + 0x780, (uint64_t)timer);
        w32(pool_items + (i + 2) * 0x200 + 0x9C, 0x80000 | (i + 5));
        wf(g->weapon + 0x11AC, g->gap), wf(g->weapon + 0x11A8, 1 / g->gap);
        g->rounds = g->size, g->timer[0] = g->timer[1] = 3;
        watch(timer, 0x30), watch(timer + 0x3C, 0x1000 - 0x3C);
    }
    gore_make();
    watch(image + 0xAB56000, 0x1000), watch(image + 0xABBE000, 0x2000), watch(image + 0xA922000, 0x1000), watch(image + 0xAB83000, 0x1000);
    for (int i = 2; i < block_count; i++) watch(blocks[i].at, blocks[i].size);
    take(-1);
}

static void fire(Gun *g, float over) { g->timer[0] = g->timer[1] = over, g->timer[2] = 0, g->state = FIRED, g->rounds--, due = 1; }
// What is in the wait stays there.
static void load_it(Gun *g, float dt) { g->timer[0] = dt, g->timer[1] = 0, g->timer[2] += dt, g->state = LOADING; }

// The gun's turn. The game goes by how long the frame before took.
static void turn(float dt)
{
    Gun *g = guns + held;
    float *t = g->timer;
    int down = trigger, pull = down && !g->was;
    g->was = down;
    int wants = g->automatic ? down : pull;
    if (!keeps && t[2] < 0) t[2] = 0;
    switch (g->state) {
    case DRAWN:
        // The frame in which it gets ready looks as if it fired.
        if ((t[0] += dt) > .5f) t[0] = t[1] = dt, t[2] = 0, g->state = READY;
        return;
    case READY:
        if (wants && g->rounds > 0) fire(g, dt);
        else if (g->rounds == 0 && t[1] > .1f) load_it(g, dt);
        else t[0] += dt, t[1] += dt;
        return;
    case FIRED:
        if (g->automatic && g->rounds == 0 && runs_on) {
            // EMPTY=runs: with no rounds left the state after a shot runs on for a while.
            if (t[0] < .15f) t[0] += dt, t[1] += dt; else load_it(g, dt);
            return;
        }
        if (g->automatic && let_go == STAYS && !down) { t[0] += dt, t[1] += dt; return; }
        t[0] = 0, t[1] = 0, g->state = WAITING, g->kept = 0;
        break;
    case STROKE1: case STROKE2:
        g->kept |= pull; // a pump keeps a pull that begins in its stroke
    }
    t[0] += dt, t[2] += dt;
    for (;;) {
        float over = t[2] - (g->state == LOADING ? 2 : g->state == WAITING ? g->gap : g->strokes[g->state - STROKE1]);
        if (over < 0 || (g->state == WAITING && g->automatic && let_go == PAST && !down && g->rounds > 0)) return;
        if (g->strokes[0] > 0 && g->rounds > 0 && g->state >= WAITING && g->state < STROKE2) { g->state++, t[0] = t[2] = over, t[1] = 0; continue; }
        if (over < 1e-6f) over = 1e-6f;
        if (g->state == LOADING) g->rounds = g->size;
        if ((g->automatic ? down : g->kept) && g->rounds > 0) g->kept = 0, fire(g, over);
        else t[1] = over, t[2] = 0, g->state = READY;
        return;
    }
}
static void timer_turn(float dt)
{
    due = 0;
    if (held >= 0) turn(dt);
}
static void shot_turn(void)
{
    shooting = due;
    if (!due) return;
    Gun *g = guns + held;
    uint32_t now = (uint32_t)now_ms;
    if (g->fired_at) wf(g->weapon + 0x11A8, 1000.f / (now - g->fired_at));
    g->fired_at = now, w32(g->weapon + 0x11A4, now);
}

// ---- ViceHook ----
static Entry waiting; // the unload handler of the plugin that registers its script next
API void scriptRegister(HMODULE m, Entry e) { plugins[plugin_count].module = m, plugins[plugin_count].entry = e, plugins[plugin_count].fiber = 0, plugins[plugin_count++].unload = waiting, waiting = 0; }
API void scriptUnregister(HMODULE m) { for (int i = 0; i < plugin_count; i++) if (plugins[i].module == m) plugins[i].entry = NULL; }
API void unloadHandlerRegister(HMODULE m, Entry e) { (void)m, waiting = e; }
API void keyboardHandlerRegister(KeyHandler h) { keys[key_count++] = h; }
API void keyboardHandlerUnregister(KeyHandler h) { int n = 0; for (int i = 0; i < key_count; i++) if (keys[i] != h) keys[n++] = keys[i]; key_count = n; }
API void scriptWait(DWORD ms) { (void)ms; SwitchToFiber(main_fiber); }
API void drawText(const char *t, float x, float y, float size, uint32_t rgba, int align) { (void)x, (void)size, (void)rgba, (void)align; if (line_count && strstr(lines[line_count - 1], t)) return; if (line_count < 8) snprintf(lines[line_count++], 512, "%.3f %s", y, t); }
API void drawRect(float x, float y, float w, float h, uint32_t rgba) { (void)x, (void)y, (void)w, (void)h, (void)rgba; }
// A picture from memory: each new one goes into a file (picture-<n>.raw: width, height, 0xAARRGGBB).
static int picture_none, picture_shown, picture_count, pictures_made; static float picture_much;
API BOOL setTexturePixels(int id, const uint32_t *p, int w, int h)
{
    char name[64]; int size[2] = { w, h };
    if (id < 7 || id >= 7 + pictures_made || !p || w < 20 || h < 20) { printf("WRONG picture\n"), stray++; return 0; }
    snprintf(name, sizeof name, "picture-%d.raw", ++picture_count);
    FILE *f = fopen(name, "wb"); fwrite(size, 4, 2, f), fwrite(p, 4, (size_t)w * h, f), fclose(f);
    return 1;
}
API int createTextureFromPixels(const uint32_t *p, int w, int h) { if (picture_none) return -1; pictures_made++; return setTexturePixels(6 + pictures_made, p, w, h) ? 6 + pictures_made : -1; }
API void drawImage(int id, float x, float y, float w, float h, float much)
{
    if (id < 7 || id >= 7 + pictures_made || !(x > 0 && y > 0 && x + w < 1 && y + h < 1.02f) || !(much >= 0 && much <= 1)) printf("WRONG drawImage %d %g %g %g %g %g\n", id, x, y, w, h, much), stray++;
    picture_shown++, picture_much = much;
}
API void showNotification(const char *t) { printf("notification: %s\n", t); }
API void logLine(const char *t) { printf("ViceHook.log: %s\n", t); }
API int gameInView(void) { return 1; }
API uint32_t getGameVersion(void) { return other_build ? 5 : BUILD; }
API uint32_t getHookVersion(void) { return 0x001E00; }
API void *getGameBase(void) { return image; }
API void nativeInit(uint64_t id) { native_id = id, cell_count = 0; }
API void nativePush64(uint64_t c) { cells[cell_count++ & 15] = c; }
API BOOL nativeExists(uint64_t id) { return people_there(id) && gore_there(id); }
API uint64_t *nativeCall(void)
{
    if (people_native(native_id, cells, result) || gore_native(native_id, cells, result)) return result;
    result[0] = result[1] = 0;
    float pulled = (float)trigger;
    switch (native_id) {
    case 0x5729033625EDA6F2: case 0x20D007B80AB8D37F: if (cell_count) printf("wrong cells\n"), exit(4); result[0] = 0xAB00 | (film && native_id == 0x5729033625EDA6F2); return result;
    case 0x6471F11FF69D8A77: result[0] = 0x1234567812345678, result[1] = 7; return result;
    case 0x6A8DA5B50C5DE432: case 0xACD84A9C13C36472:
        if (cell_count != 2 || cells[0] || cells[1] != 0x07CE1E61) { printf("wrong control\n"); exit(4); }
        if (native_id == 0x6A8DA5B50C5DE432) result[0] = 0xAB00 | trigger; else memcpy(result, &pulled, 4);
        return result;
    }
    if (cells[0] != 0x1234567812345678 || cells[1] != 7) { printf("not the ped\n"); exit(4); }
    switch (native_id) {
    case 0x32F80E5ECB9E97D7: result[0] = 0xAB00 | shooting; break;
    case 0x739BA6AEDB4EFF39: result[0] = held >= 0 && guns[held].state == LOADING; break;
    case 0xE2DA35F466854298: if (cell_count != 5) printf("wrong cells\n"), exit(4); result[0] = 0xAB00 | in_car; break;
    default: printf("another native: %llx\n", (unsigned long long)native_id); exit(4);
    }
    return result;
}

static void CALLBACK fiber(void *entry) { ((Entry)entry)(); }
static double longest, all_time; static int turns;
static void scripts(void)
{
    static char shown[1024]; char now[1024] = "";
    float before[GUNS][3];
    for (int i = 0; i < GUNS; i++) memcpy(before[i], guns[i].timer, 12);
    line_count = 0;
    LARGE_INTEGER q, a, b; QueryPerformanceFrequency(&q);
    for (int i = 0; i < plugin_count; i++) {
        if (!plugins[i].entry) continue;
        if (!plugins[i].fiber) plugins[i].fiber = CreateFiber(0, fiber, plugins[i].entry);
        look(0), lock_game(1);
        QueryPerformanceCounter(&a); SwitchToFiber(plugins[i].fiber); QueryPerformanceCounter(&b);
        lock_game(0), look(1);
        double us = (b.QuadPart - a.QuadPart) * 1e6 / q.QuadPart; all_time += us, turns++; if (us > longest) longest = us;
    }
    for (int i = 0; i < GUNS; i++) {
        Gun *g = guns + i;
        int may = i == held && (g->state == READY || g->state == FIRED || g->state == WAITING || g->state == STROKE1 || g->state == STROKE2);
        // What was put below nothing at the last shot is taken back when the gun is loaded.
        if (i == held && g->state == LOADING && before[i][2] < 0 && g->timer[2] == g->timer[0]) continue;
        if (memcmp(before[i], g->timer, 8) || (memcmp(before[i] + 2, g->timer + 2, 4) && !may) || !isfinite(g->timer[2]))
            if (bad++ < 10) printf("BAD: %s, %s%s: %g %g %g became %g %g %g\n", g->name, STATES[g->state], i == held ? "" : " (not in his hand)", before[i][0], before[i][1], before[i][2], g->timer[0], g->timer[1], g->timer[2]);
    }
    for (int i = 0; i < line_count; i++) strcat(strcat(now, i ? " / " : ""), lines[i]);
    if (strcmp(now, shown)) printf("screen: %s\n", strcpy(shown, now));
    gore_check();
}

static double pace_ms; // real time between two frames
static double slow = 1; // how fast the game runs: 0.1 in slow motion
static void frame(int down)
{
    // In real time: the mod measures it.
    static LARGE_INTEGER before; LARGE_INTEGER q, b;
    QueryPerformanceFrequency(&q);
    if (!before.QuadPart) QueryPerformanceCounter(&before);
    double want = 1000 / fps + chance() * 3 - 1.5, dt;
    for (;;) { QueryPerformanceCounter(&b); dt = (b.QuadPart - before.QuadPart) * 1000.0 / q.QuadPart; if (dt >= want) break; if (want - dt > 2) Sleep(1); }
    before = b, pace_ms = dt;
    now_ms += dt *= slow, trigger = down;
    w32(image + 0xABBEF40, (uint32_t)now_ms), w32(image + 0xABBEF44, *(uint32_t *)(image + 0xABBEF44) + 1), wf(image + 0xABBEF4C, (float)(last_dt / 1000));
    timer_turn((float)(last_dt / 1000)), last_dt = dt;
    if (!skips || chance() > .01) scripts();
    compass_turn(), shot_turn();
}
/// For so many ms; how many shots.
static int run(double ms, int down)
{
    int shots = 0;
    for (double until = now_ms + ms; now_ms < until;) frame(down), shots += shooting;
    return shots;
}
static void press(int key)
{
    for (int i = 0; i < key_count; i++) keys[i](key, 1, 0x30, 0, 0, 0, 0), keys[i](key, 1, 0x30, 0, 0, 1, 0), keys[i](key, 1, 0x30, 0, 0, 1, 1);
}

static void load(const char *plugin)
{
    int n = plugin_count;
    HMODULE m = LoadLibraryA(plugin);
    if (!m) { printf("%s not loaded: %lu\n", plugin, GetLastError()); exit(2); }
    if (strstr(plugin, "Selector")) return; // it is only there
    Entry on_load = (Entry)(void *)GetProcAddress(m, "ViceHookOnLoad");
    if (!on_load) { printf("no ViceHookOnLoad\n"); exit(2); }
    on_load();
    if (plugin_count != n + 1) { printf("%s: registered %d times\n", plugin, plugin_count - n); exit(2); }
}
static void unload(int n)
{
    HMODULE m = plugins[n].module; char name[MAX_PATH];
    GetModuleFileNameA(m, name, sizeof name);
    if (plugins[n].unload) plugins[n].unload(); else printf("no unload handler\n");
    if (plugins[n].fiber) DeleteFiber(plugins[n].fiber);
    memmove(plugins + n, plugins + n + 1, sizeof *plugins * (plugin_count - n - 1)), plugin_count--;
    FreeLibrary(m);
    for (int i = 0; i < 100 && GetModuleHandleA(name); i++) Sleep(50);
    if (compass) { int own = compass_own(); compass_turn(), printf("the compass' tables: %s\n", own ? "the game's own" : "WRONG: not put back"), stray += !own, compass_is("without the mod", 1); }
    printf("%s; %d key handlers\n", GetModuleHandleA(name) ? "STILL LOADED" : "it went", key_count);
}
static void refill(void) { for (int i = 0; i < GUNS; i++) if (guns[i].state == READY) guns[i].rounds = guns[i].size; }

// Enhanced Triggers' side of the shared memory.
static volatile LONG *memory(void)
{
    char name[64]; snprintf(name, sizeof name, "Local\\FireMode.%lu", GetCurrentProcessId());
    HANDLE h = OpenFileMappingA(FILE_MAP_READ | FILE_MAP_WRITE, FALSE, name);
    volatile LONG *m = h ? MapViewOfFile(h, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, 4096) : NULL;
    if (h) CloseHandle(h); // it may well do so
    return m;
}
static void tell_memory(volatile LONG *m, const char *when)
{
    printf("%s: magic %08lx, version %ld, alive %s, gun %08lx, mode %ld, x%g, burst of %ld\n", when, m[0], m[1], m[4] ? GetTickCount() - m[4] < 200 ? "now" : "OLD" : "0", m[5], m[6], *(volatile float *)(m + 7), m[8]);
}

// The mod's ini, which is next to it.
static void ini(const char *text) { FILE *f = fopen("Berserk.ini", "w"); fputs(text, f), fclose(f); }
static void show_ini(const char *when)
{
    char line[256]; FILE *f = fopen("Berserk.ini", "r"); int n = 0;
    printf("%s:", when);
    while (f && fgets(line, sizeof line, f)) if (n++, (!strncmp(line, "FireRate =", 10) || !strncmp(line, "Berserk =", 9))) line[strcspn(line, "\r\n")] = 0, printf(" %s", line);
    printf(" (%d lines)\n", n);
    if (f) fclose(f);
}

API int start(int argc, char **argv)
{
    setvbuf(stdout, NULL, _IONBF, 0);
    if (argc < 4) return 1;
    const char *scene = argv[2];
    fps = atof(argv[3]);
    main_fiber = ConvertThreadToFiber(NULL);
    other_build = !strcmp(scene, "build"), keeps = strcmp(scene, "nokeep") != 0, draws = strcmp(scene, "leave") != 0;
    const char *how = getenv("LET_GO"); let_go = how && !strcmp(how, "past") ? PAST : how && !strcmp(how, "stays") ? STAYS : GETS_READY;
    skips = getenv("SKIPS") != NULL, runs_on = getenv("EMPTY") != NULL;
    make();
    picture_none = !strcmp(scene, "nopicture");
    for (char *p = strtok(argv[1], ","); p; p = strtok(NULL, ",")) load(p);
    run(300, 0);
    if (!strcmp(scene, "vatra") || !strcmp(scene, "nokeep") || !strcmp(scene, "unknown")) {
        // Normal, and then the key: Fast, Chaos, Custom (x2), Slow, Normal.
        int n = !strcmp(scene, "unknown") ? 4 : 0;
        for (int i = 0; i < 6; i++) {
            take(n), run(800, 0), refill();
            printf("held: %d shots\n", run(guns[n].size * guns[n].gap * 1400 + 300, 1));
            run(1500, 0);
            if (guns[n].state == LOADING) run(1500, 0);
            press('N');
        }
    } else if (!strcmp(scene, "singles")) {
        for (int n = 2; n < 4; n++) for (int i = 0; i < 5; i++) {
            take(n), run(800, 0), refill();
            int shots = 0, clicks = 0; double from = now_ms, first = 0, last = 0, every = 1000. / 9;
            // Nine clicks a second.
            while (guns[n].rounds > 0 && now_ms - from < 9000) { int down = fmod(now_ms - from, every) < every * .55; static int was; clicks += down && !was, was = down; frame(down); if (shooting) shots++, last = now_ms, first = first ? first : now_ms; }
            printf("%s: %d clicks, %d shots, %.2f a second\n", guns[n].name, clicks, shots, (shots - 1) * 1000 / (last - first));
            run(1500, 0);
            if (guns[n].state == LOADING) run(1500, 0);
            press('N');
        }
    } else if (!strcmp(scene, "leave")) {
        // As slow as it gets, and in the wait after a shot he takes another gun, gets into a car, loads, the mod goes.
        ini("FireRate = Custom\nCustom = 0.1\n"), run(2300, 0);
        for (int what = 0; what < 7; what++) {
            take(0), run(900, 0), refill();
            int a = run(100, 1); double t = now_ms;
            switch (what) {
            case 0: printf("another gun: "); take(1), run(200, 0), take(0); break;
            case 1: printf("nothing in hand: "); take(-1), run(300, 1), take(0); break;
            case 2: printf("in a car: "); in_car = 1, run(100, 1), in_car = 0; break;
            case 3: printf("he loads: "); load_it(guns, .001f); while (guns[0].state == LOADING && now_ms - t < 9000) frame(1); printf("%.0f ms, ", now_ms - t); break;
            case 4: printf("switched off: "); ini("Enabled = 0\nFireRate = Custom\nCustom = 0.1\n"), run(2300, 0), printf("%d shots in a second, ", run(1000, 1)), ini("FireRate = Custom\nCustom = 0.1\n"), run(2300, 0); break;
            case 5: printf("a new copy of the mod: "); unload(0), load(argv[1]); break;
            case 6: printf("nothing: "); break;
            }
            printf("%d shot before; ", a);
            run(50, 0);
            t = now_ms; int c = 0; while (!c && now_ms - t < 3000) frame(1), c = shooting;
            printf("the next pull fires after %.0f ms\n", now_ms - t);
            run(700, 0);
        }
    } else if (!strcmp(scene, "ini")) {
        take(0), run(500, 0), show_ini("at the start");
        press('N'), run(500, 0), press('N'), run(300, 0), show_ini("Chaos, not in the file yet"), run(1600, 0), show_ini("Chaos");
        ini("[Berserk]\nFireRate = Custom ; mine\nCustom = 0.5\nFireRateKey = F8\n[Guns]\nBZI Vatra = 1.25\nFist = 2\n"), run(2300, 0);
        refill(), printf("x1.25: %d shots\n", run(2000, 1)), run(3500, 0);
        take(1), run(800, 0), printf("another gun, x0.5: %d shots\n", run(2000, 1)), run(1500, 0);
        press('N'), run(200, 0), printf("N does nothing now\n"), press(0x77), run(2000, 0), show_ini("F8: Slow");
    } else if (!strcmp(scene, "kills")) {
        people_scene();
    } else if (!strcmp(scene, "boost")) {
        // Fast, and four of them one after the other, two by a headshot; it falls, and is gone.
        for (int i = 0; i < 64; i++) person(i, UP, 0, 0, NOBODY);
        ini("KillBoost = 20\nHeadshotBoost = 30%\nMaxBoost = 2.5\nFallAfter = 2\nFallPerSecond = 25%\nResetAfter = 5\n"), take(0), run(5500, 0);
        for (int i = 0; i < 4; i++) people_aimed = i, run(500, 1), dead(i, 1, 1, HIM), people[i].head = i & 1, run(200, 0), run(700, 1), run(100, 0);
        people_aimed = -1, run(6000, 0), refill(), printf("after it: %d shots\n", run(1000, 1)), run(1500, 0);
        people_aimed = 10, run(300, 1), dead(10, 1, 1, HIM), run(300, 0), printf("---- paused for two seconds\n"), Sleep(2000), run(1500, 0);
        ini("KillBoost = off\nHeadshotBoost = off\n"), run(2300, 0);
        people_aimed = 11, run(300, 1), dead(11, 1, 1, HIM), run(500, 0);
        // It falls by the game's time: in slow motion not as fast.
        ini("KillBoost = 40%\nMaxBoost = 3\nHeadshotBoost = off\nFallAfter = 1\nFallPerSecond = 10%\n"), run(2300, 0);
        people_aimed = 12, run(300, 1), dead(12, 1, 1, HIM), run(300, 0), printf("---- slow motion\n"), slow = .2, run(1500, 0), slow = 1, printf("---- and out of it\n"), run(4500, 0);
    } else if (!strcmp(scene, "hold")) {
        // To the most by five, and it stays there; then somebody goes down and lives.
        for (int i = 0; i < 64; i++) person(i, UP, 0, 0, NOBODY);
        ini("KillBoost = 20\nHeadshotBoost = off\nMaxBoost = 2\nFallAfter = 2\nFallPerSecond = 20%\nHoldAtMax = 4\nHoldOnDowned = 3\nMessages = Line\n"), take(0), run(5500, 0);
        for (int i = 0; i < 5; i++) people_aimed = i, run(300, 1), dead(i, 1, 1, HIM), run(300, 0);
        printf("---- [%.0f] at its most\n", now_ms), people_aimed = 6, run(300, 1), run(6700, 0);
        printf("---- [%.0f] down\n", now_ms), person(6, DOWN, 1, 1, NOBODY), run(2900, 0), printf("---- [%.0f] and on\n", now_ms), run(1000, 0);
        printf("---- [%.0f] now he dies\n", now_ms), dead(6, 1, 1, HIM), run(9000, 0);
        printf("---- on the phone\n"), ini("KillBoost = 20\nMaxBoost = 1.6\nFallAfter = 1\nFallPerSecond = 50%\nMessages = Phone\n"), run(2300, 0);
        for (int i = 10; i < 15; i++) people_aimed = i, run(400, 1), dead(i, 1, 1, HIM), people[i].head = i == 11, run(300, 0);
        run(9000, 0), press('N'), run(1000, 0);
        // Berserk off and on by its key; who dies meanwhile does not count later. The fire rate is another matter.
        printf("---- the key for berserk\n"), press('B'), run(300, 0);
        for (int i = 30; i < 33; i++) people_aimed = i, run(400, 1), dead(i, 1, 1, HIM), run(300, 0);
        press('N'), run(500, 0), run(1600, 0), show_ini("off, and another fire rate"), press('B'), run(2300, 0), show_ini("on");
        people_aimed = 33, run(400, 1), dead(33, 1, 1, HIM), run(700, 0);
        printf("---- off in the midst of it\n"), press('B'), run(2500, 0);
        printf("---- off\n"), ini("KillBoost = 20\nMessages = off\nCompassMeter = off\n"), run(2300, 0);
        int before = picture_shown; people_aimed = 20, run(400, 1), dead(20, 1, 1, HIM), run(2000, 0);
        printf("%d pictures, %s\n", picture_count, picture_shown == before ? "none when off" : "WRONG: shown when off"), stray += picture_shown != before;
    } else if (!strcmp(scene, "meter") || !strcmp(scene, "nocompass")) {
        // The boost in the place of the compass: with berserk only, and not when it is off. nocompass: the game is not
        // as the mod knows it, so the compass stays.
        int stays = compass_missing = !strcmp(scene, "nocompass");
        for (int i = 0; i < 64; i++) person(i, UP, 0, 0, NOBODY);
        compass_make(), ini("CompassMeter = off\n"), take(0), run(3000, 0), compass_is("the meter is off", 1);
        ini("KillBoost = 20\nMaxBoost = 1.6\nFallAfter = 1\nFallPerSecond = 20%\nCompassMeter = on\nMessages = off\n"), run(2500, 0);
        run(300, 0), compass_is("on", stays);
        int was = picture_shown; run(500, 0), printf("empty: %s\n", picture_shown > was ? "there" : "WRONG: not there"), stray += picture_shown == was;
        for (int i = 0; i < 4; i++) people_aimed = i, run(400, 1), dead(i, 1, 1, HIM), run(300, 0);
        run(12000, 0), printf("---- a film\n"), film = 1, run(100, 0), was = picture_shown, run(500, 0), film = 0;
        printf("%s\n", picture_shown == was ? "gone" : "WRONG: still there"), stray += picture_shown != was;
        run(300, 0), printf("---- another fire rate\n"), press('N'), run(100, 0), was = picture_shown, run(500, 0);
        printf("%s\n", picture_shown == was ? "gone" : "WRONG: still there"), stray += picture_shown != was, compass_is("another fire rate", 1);
        press('B'), run(300, 0), compass_is("berserk again", stays), ini("CompassMeter = off\nMessages = off\n"), run(2300, 0), was = picture_shown, run(500, 0);
        printf("off: %s, %d pictures\n", picture_shown == was ? "gone" : "WRONG: still there", picture_count), stray += picture_shown != was, compass_is("off", 1);
        ini("CompassMeter = on\nMessages = off\n"), run(2300, 0), compass_is("on again", stays), printf("the tables are %s\n", compass_own() ? "the game's own" : "the mod's");
    } else if (!strcmp(scene, "nuts")) {
        // Into the balls, the belly, and the balls and the head.
        for (int i = 0; i < 64; i++) person(i, UP, 0, 0, NOBODY);
        ini("CompassMeter = on\nMessages = off\n"), take(0), run(5500, 0);
        for (int i = 0; i < 3; i++) {
            people_aimed = i, people_height = i == 1 ? 30.3f : 29.92f;
            run(300, 1), dead(i, 1, 1, HIM), people[i].head = i == 2, run(6000, 0);
        }
        // He lives on; and soon after it another one: with this gun that gives little.
        for (int i = 3; i < 5; i++) people_aimed = i, people_height = 29.92f, run(100, 1), person(i, UP, 1, 1, NOBODY), run(1500, 0);
        run(5000, 0), printf("---- from behind: the backside, then between the legs\n"), people_back = 1;
        for (int i = 6; i < 8; i++) people_aimed = i, people_height = i == 6 ? 29.97f : 29.85f, run(100, 1), person(i, UP, 1, 1, NOBODY), run(4000, 0);
        people_back = 0, people_height = 29.92f, printf("---- a woman\n"), people_women = 1, people_aimed = 5, run(300, 1), dead(5, 1, 1, HIM), run(5000, 0);
    } else if (!strcmp(scene, "nopicture")) {
        for (int i = 0; i < 64; i++) person(i, UP, 0, 0, NOBODY);
        take(0), run(5500, 0), people_aimed = 1, run(300, 1), dead(1, 1, 1, HIM), run(1000, 0);
    } else if (!strcmp(scene, "limbs")) {
        gore_scene(argv[1]);
    } else if (!strcmp(scene, "rival")) {
        // Fire Rate Fix is there too: first on, then switched off in its ini.
        press('N'), take(0), run(2500, 0);
        printf("on: %d shots\n", run(4500, 1)), run(2600, 0);
        FILE *f = fopen("FireRateFix.ini", "w"); fprintf(f, "[FireRateFix]\nEnabled = 0\nUpdates = 0\n"), fclose(f);
        run(4500, 0);
        printf("off: %d shots\n", run(4500, 1)), run(1500, 0);
    } else if (!strcmp(scene, "options")) {
        // Enhanced Triggers' page: asks what there is, and chooses.
        volatile LONG *m = memory();
        if (!m) { printf("NO MEMORY\n"); return 1; }
        static char list[20000]; const char *at;
        #define OPTIONS (*(uint32_t (**)(char *, uint32_t))((char *)m + 0x28))
        #define CHOOSE(n, v) (*(uint32_t (**)(const char *, uint32_t, const char *, uint32_t))((char *)m + 0x30))(n, strlen(n), v, strlen(v))
        #define LIST() (memset(list, 0, sizeof list), OPTIONS(list, sizeof list - 1))
        take(0), run(800, 0), printf("%u bytes\n", LIST()), printf("%s", list);
        printf("chosen: %u %u, not: %u\n", CHOOSE("FireRate", "Chaos"), CHOOSE("KillBoost", "25%"), CHOOSE("KillBoost", "x"));
        LIST(), at = strstr(list, "\nFireRate\t"), printf("%.40s\n", at ? at + 1 : "WRONG"), stray += !at || !strstr(at, "\tChaos\t");
        run(100, 0), tell_memory(m, "chosen in the menu"), printf("%d shots\n", run(2000, 1)), run(800, 0);
        unload(0), printf("%s\n", OPTIONS ? "WRONG: still there" : "gone"), stray += OPTIONS != 0;
        load(argv[1]), run(300, 0), LIST(), at = strstr(list, "\nKillBoost\t"), printf("loaded again: %.40s\n", at ? at + 1 : "WRONG"), stray += !at || !strstr(at, "\t25%\t");
    } else if (!strcmp(scene, "swipe")) {
        volatile LONG *m = memory();
        if (!m) { printf("NO MEMORY\n"); return 1; }
        tell_memory(m, "nothing in hand"), take(0), run(800, 0), tell_memory(m, "Normal");
        InterlockedIncrement(m + 2), run(100, 0), tell_memory(m, "one on");
        InterlockedIncrement(m + 2), InterlockedIncrement(m + 2), run(100, 0), tell_memory(m, "two more");
        press('N'), run(100, 0), tell_memory(m, "by the key");
        InterlockedIncrement(m + 3), run(100, 0), tell_memory(m, "one back");
        take(2), run(800, 0), tell_memory(m, "a pistol"), run(1600, 0);
        unload(0), tell_memory(m, "unloaded");
        InterlockedIncrement(m + 2); // a swipe while there is no mod
        load(argv[1]), run(100, 0), tell_memory(m, "loaded again");
        for (int i = 0; i < 3; i++) InterlockedIncrement(m + 3);
        run(100, 0), tell_memory(m, "three back");
        // The game is paused: no script runs, and VISE hands on the keys of that time all at once.
        Sleep(1000), press('N'), press('N'), press('N'), InterlockedIncrement(m + 2);
        run(100, 0), tell_memory(m, "after a pause: as before");
        press('N'), run(100, 0), tell_memory(m, "one on");
    } else {
        take(0), run(1500, 1);
    }
    while (plugin_count) unload(plugin_count - 1);
    stray += gore_bad, printf("the mod's turn: %.0f us on average, %.0f at most; %d bad writes, %d stray\n", all_time / (turns ? turns : 1), longest, bad, stray);
    return bad || stray;
}
