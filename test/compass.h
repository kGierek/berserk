// The made-up game's compass: the table and the function that the mod goes through (src/compass.rs). Included by
// game.c. compass_make() after make(); in a frame: compass_turn(), which asks as the game's HUD does.
static int compass, compass_seen = 1, compass_missing;
static uint8_t compass_setting(const uint32_t *t) { return t[2] == 0; } // the player has it on
static void compass_make(void)
{
    uint8_t *code = image + 0x1F6A710, *table = image + 0x61A6E20; void *to = compass_setting; DWORD was;
    if (!VirtualAlloc((void *)((uintptr_t)code & ~0xFFFull), 0x1000, MEM_COMMIT, PAGE_EXECUTE_READWRITE)) printf("no memory for code\n"), exit(4);
    code[0] = 0x48, code[1] = 0xB8, memcpy(code + 2, &to, 8), code[10] = 0xFF, code[11] = 0xE0;
    VirtualAlloc((void *)((uintptr_t)table & ~0xFFFull), 0x1000, MEM_COMMIT, PAGE_READWRITE);
    w64(table + 56, (uint64_t)code + compass_missing);
    VirtualProtect((void *)((uintptr_t)table & ~0xFFFull), 0x1000, PAGE_READONLY, &was), compass = 1;
}
static void compass_turn(void)
{
    uint32_t on[4] = { 0, 0, 0, 0 };
    if (compass && !compass_missing) compass_seen = (*(uint8_t (**)(uint32_t *))(image + 0x61A6E58))(on);
}
static int compass_own(void) { return *(uint64_t *)(image + 0x61A6E58) == (uint64_t)image + 0x1F6A710 + compass_missing; }
static void compass_is(const char *when, int seen)
{
    printf("compass, %s: %s%s\n", when, compass_seen ? "seen" : "hidden", compass_seen == seen ? "" : " WRONG"), stray += compass_seen != seen;
}
