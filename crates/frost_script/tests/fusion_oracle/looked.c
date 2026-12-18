// `looked.cs`'s module as machine code (wasm2c, this machine's C compiler, the export's own
// flags), on the worlds `looked.mjs` gives node, one line an entry: the test holds the two
// equal. Built by `looked.rs` beside wasm2c's `game.c` with `entries.h`, which it writes.
#include <setjmp.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "wasm-rt.h"
#include "game.h"
struct w2c_env { wasm_rt_memory_t memory; };
static struct w2c_env env;
static jmp_buf stop;
static w2c_game game;
// A loop cut into chunks of rows (`Parallel`'s and the counted loops'), with FROST_CHUNKS where
// the module asks: run one after another, worker 0, as node's harness does.
#ifdef FROST_CHUNKS
void w2c_env_chunks(struct w2c_env* e, u32 which, u32 count) { (void)e; for (u32 k = 0; k < count; k++) w2c_game_frost_chunk(&game, which, k, 0); }
#endif
wasm_rt_memory_t* w2c_env_memory(struct w2c_env* e) { return &e->memory; }
void wasm_rt_trap(wasm_rt_trap_t code) { (void)code; longjmp(stop, 1); }
#define PAGES 176
#define BASE (9u << 20)
#define BLOCK 4096u
#define A(block) (BASE + 4u * BLOCK * (block))
#include "entries.h"
static const uint32_t AWKWARD[] = {0x7fc00000, 0x80000000, 0, 0x41800000, 0x446c0000, 0x44030000, 0x7f7fffff, 0xff7fffff,
  0x7f800000, 0xff800000, 0x00000001, 0x80000001, 0x3f800000, 0xbf800000, 0x4f000000, 0xcf000001};
static const int COUNTS[] = {0, 1, 3, 4, 5, 7, 8, 9, 17, 64, 1001};
static uint32_t* m[12];
static uint32_t number(int i, int which, int world) {
  int pick = (i * 7 + which * 13 + world * 5) % 48;
  if (pick < 16) return AWKWARD[pick];
  uint32_t h = (uint32_t)i * 2654435761u + (uint32_t)which * 40503u + (uint32_t)world * 977u;
  float f = (float)((int)(h >> 20) % 2000 - 500) * 0.5f;
  uint32_t w; memcpy(&w, &f, 4); return w;
}
static int at_of(int r, int count) { int most = count - 1 > 0 ? count - 1 : 0; return r < most ? r : most; }
static void make(int count, int world, int* rows_out, int* slots_out) {
  int slots = 2 * count + 7;
  while (slots % 3 == 0 || slots % 5 == 0) slots++;
#define SLOT(r) (((r) * 5 + 3) % slots)
  int missing = world >= 1 && world <= 4 ? SLOT(at_of(4 + world - 1, count)) : world == 5 ? SLOT(at_of(count - 1, count)) : world == 13 ? SLOT(at_of(6, count)) : -1;
  if (count == 0) missing = -1;
  for (int b = 0; b < 12; b++) memset(m[b], 0, 4 * BLOCK);
  for (int s = 0; s < slots; s++) { m[4][s] = 0xffffffff; m[10][s] = 0xffffffff; m[5][s] = s % 3 + 1; m[11][s] = s % 3 + 1; }
  for (int r = 0; r < count; r++) { m[3][r] = SLOT(r); m[4][SLOT(r)] = r; }
  int rows = 0;
#define PLACE(s) do { int s_ = (s); if (s_ != missing && m[10][s_] == 0xffffffff) { m[9][rows] = s_; m[10][s_] = rows; rows++; } } while (0)
  static const int LEAD[] = {0, 3, 1, 2, 0};
  int lead = world >= 11 ? LEAD[world - 11] : -1;
  if (lead >= 0) {
    for (int t = 0, n = 0; t < slots; t++) { int s = (t * 3 + 1) % slots; if (n < lead && m[4][s] == 0xffffffff) { PLACE(s); n++; } }
    for (int r = 0; r < count; r++) PLACE(SLOT(r));
  }
  for (int t = 0; t < slots; t++) PLACE((t * 3 + 1) % slots);
  if (count > 0 && world == 6) m[3][at_of(5, count)] = slots + 5;
  if (count > 0 && world == 7) m[10][SLOT(at_of(6, count))] = rows + 2;
  if (count > 1 && world == 8) m[3][at_of(6, count)] = SLOT(at_of(5, count));
  if (count > 0 && world == 9) m[11][SLOT(at_of(7, count))] += 1;
  if (count > 0 && world == 14) m[11][SLOT(at_of(5, count))] += 1;
  if (count > 1 && world == 15) m[3][at_of(6, count)] = SLOT(at_of(5, count));
  if (count > 5 && world == 10) { uint32_t swap = m[4][SLOT(4)]; m[4][SLOT(4)] = m[4][SLOT(5)]; m[4][SLOT(5)] = swap; }
  for (int i = 0; i < count; i++) { m[0][i] = number(i, 0, world); m[1][i] = number(i, 1, world); m[2][i] = (uint32_t)(i * 3 - 7); }
  for (int i = 0; i < rows; i++) { m[6][i] = number(i, 2, world); m[7][i] = number(i, 3, world); m[8][i] = (uint32_t)(i * 5 - 11); }
  *rows_out = rows; *slots_out = slots;
}
static uint32_t h1, h2;
static void word(uint32_t w) { h1 = (h1 ^ w) * 16777619u; h2 = (h2 ^ w) * 2246822519u + 374761393u; }
// With RAW, every bit of a float as it is: to hold the C with the hold of `csharp/constants.rs`
// to the same C without it, not-a-numbers' payloads too.
#ifdef RAW
static void single(uint32_t w) { word(w); }
#else
static void single(uint32_t w) { word((w & 0x7f800000) == 0x7f800000 && (w & 0x007fffff) ? 0x7fc00000 : w); }
#endif

int main(void) {
  env.memory.data = calloc(PAGES, 65536);
  env.memory.size = (uint64_t)PAGES * 65536;
  env.memory.data_end = env.memory.data + env.memory.size;
  env.memory.pages = PAGES; env.memory.max_pages = 65536; env.memory.page_size = 65536; env.memory.is64 = 0;
  for (int b = 0; b < 12; b++) m[b] = (uint32_t*)(env.memory.data + A(b));
  wasm2c_game_instantiate(&game, &env);
  for (int e = 0; e < NENT; e++) {
    h1 = 2166136261u; h2 = 0;
    int stops = 0; uint32_t lines = 0;
    for (int c = 0; c < 11; c++) for (int world = 0; world < 16; world++) {
      int count = COUNTS[c], rows, slots;
      make(count, world, &rows, &slots);
      volatile int stopped = 0;
      if (setjmp(stop) == 0) { for (int step = 0; step < 2; step++) call_entry(e, &game, 1.0f / 60.0f, count, rows, slots); }
      else { stopped = 1; lines = lines * 31 + w2c_game_frost_stopped(&game); }
      if (stopped) stops++;
      for (int i = 0; i < count; i++) { single(m[0][i]); single(m[1][i]); word(m[2][i]); }
      for (int i = 0; i < rows; i++) { single(m[6][i]); single(m[7][i]); word(m[8][i]); }
      word(stopped);
    }
    printf("%s: %08x%08x stops=%d lines=%08x\n", NAMES[e], h1, h2, stops, lines);
  }
  return 0;
}
