// A Fusion module as machine code, on the inputs `words.mjs` gives node: the same module
// through wasm2c and this machine's C compiler with the export's flags, every entry, 480
// runs each, and one line an entry that the test compares with node's.
//
// Built by `harness.rs` beside wasm2c's `game.c` with `entries.h`, which it writes: NENT,
// NAMES and `call_entry`. Linked with nothing of wasm2c's runtime, as the door is.
#include <math.h>
#include <setjmp.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "wasm-rt.h"
#include "game.h"
struct w2c_env { wasm_rt_memory_t memory; };
static struct w2c_env env;
static jmp_buf stop;
wasm_rt_memory_t* w2c_env_memory(struct w2c_env* e) { return &e->memory; }
void wasm_rt_trap(wasm_rt_trap_t code) { (void)code; longjmp(stop, 1); }
#include "entries.h"
// A module whose loops are cut into chunks (`harness.rs` then defines this): here they run
// on as many threads as the third argument says (1 to 8), each taking the next chunk.
#ifdef FROST_FUSION_CHUNKS
#include <pthread.h>
#include <stdatomic.h>
static w2c_game* chunked;
static int threads = 1;
struct chunks { u32 which, count; atomic_uint next, workers; };
static void* taking(void* job) {
  struct chunks* chunks = job;
  u32 worker = atomic_fetch_add(&chunks->workers, 1);
  for (;;) {
    u32 k = atomic_fetch_add(&chunks->next, 1);
    if (k >= chunks->count) return NULL;
    w2c_game_frost_chunk(chunked, chunks->which, k, worker);
  }
}
void w2c_env_chunks(struct w2c_env* e, u32 which, u32 count) {
  (void)e;
  struct chunks chunks = {which, count, 0, 0};
  pthread_t helpers[8];
  for (int t = 0; t + 1 < threads; t++) pthread_create(&helpers[t], NULL, taking, &chunks);
  taking(&chunks);
  for (int t = 0; t + 1 < threads; t++) pthread_join(helpers[t], NULL);
}
#endif

// Above the step's arena (64 KiB on, 8 MiB long), which a module whose step allocates declares.
#define PAGES 176
#define X (9u << 20)
#define GAME (10u << 20)
#define MOST 4099
static const double awkward[] = {0, -0.0, 1, -1, 0.5, 319.99, 320, 320.01, -0.001, 1e-38, 1e-45, -1e-45, 3.4e38, -3.4e38, INFINITY, -INFINITY, NAN,
  999999, 1000000, 1000001, -999999, -1000000, 1e9, 3.141592653589793, -3.141592653589793, 3.141592653589793 / 2, 1e-7, 16777216, 2147483648.0, -2147483649.0, 4294967296.0};
#define NAWK 31
static uint32_t seed = 12345;
static double rnd(void) { seed = seed * 1664525u + 1013904223u; return seed / 4294967296.0; }
// The one quiet not-a-number on the way in, as the world lends it.
static float single_of(double d) { if (d != d) { uint32_t q = 0x7fc00000; float f; memcpy(&f, &q, 4); return f; } return (float)d; }
static void fill(int round) {
  float* x = (float*)(env.memory.data + X); float* vx = x + MOST;
  for (int i = 0; i < MOST; i++) {
    int pick = (i * 7 + round * 13) % (NAWK * 3);
    x[i] = pick < NAWK ? single_of(awkward[pick]) : (float)((rnd() - 0.5) * ldexp(1.0, (i + round) % 40 - 10));
    int other = (i * 11 + round * 5) % (NAWK * 3);
    vx[i] = other < NAWK ? single_of(awkward[other]) : (float)((rnd() - 0.5) * ldexp(1.0, (i * 3 + round) % 30 - 8));
  }
  memset(env.memory.data + GAME, 0, 64);
}
static uint32_t h1, h2;
static void word(uint32_t w) { h1 = (h1 ^ w) * 16777619u; h2 = (h2 ^ w) * 2246822519u + 374761393u; }
static uint32_t at32(uint32_t at) { uint32_t w; memcpy(&w, env.memory.data + at, 4); return w; }
static const int ROWS[] = {0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 15, 16, 17, 63, 1001, MOST};
static const double DTS[] = {1.0 / 60, 0, -1, 1e30, 2};

int main(int argc, char** argv) {
  // "kept": the words of the kept struct that are floats, as a mask of its 16 words; the
  // rule of one not-a-number is the world's, and the harness is the world here.
  uint32_t floats = argc > 1 ? (uint32_t)strtoul(argv[1], NULL, 16) : 0;
  uint32_t doubles = argc > 2 ? (uint32_t)strtoul(argv[2], NULL, 16) : 0;
  env.memory.data = calloc(PAGES, 65536);
  env.memory.size = (uint64_t)PAGES * 65536;
  env.memory.data_end = env.memory.data + env.memory.size;
  env.memory.pages = PAGES; env.memory.max_pages = 65536; env.memory.page_size = 65536; env.memory.is64 = 0;
  w2c_game game;
  wasm2c_game_instantiate(&game, &env);
#ifdef FROST_FUSION_CHUNKS
  chunked = &game;
  threads = argc > 3 ? atoi(argv[3]) : 1;
  if (threads < 1 || threads > 8) threads = 1;
#endif
  for (int e = 0; e < NENT; e++) {
    h1 = 2166136261u; h2 = 0;
    int stops = 0; uint32_t lines = 0;
    for (int r = 0; r < 16; r++) for (int round = 0; round < 6; round++) for (int d = 0; d < 5; d++) {
      fill(round);
      float dt = d == 0 ? (float)(1.0 / 60) : (float)DTS[d];
      volatile int stopped = 0;
      if (setjmp(stop) == 0) { for (int step = 0; step < 3; step++) call_entry(e, &game, dt, GAME, X, X + 4 * MOST, ROWS[r]); }
      else { stopped = 1; lines = lines * 31 + w2c_game_frost_stopped(&game); }
      if (stopped) stops++;
      // Every word the step could write. A float that is not a number is the one quiet
      // not-a-number, as the player leaves it in the world after a step (`lent.rs`).
      for (uint32_t at = X; at < X + 8 * MOST; at += 4) { uint32_t w = at32(at); word((w & 0x7f800000) == 0x7f800000 && (w & 0x007fffff) ? 0x7fc00000 : w); }
      for (uint32_t i = 0; i < 16; i++) {
        uint32_t w = at32(GAME + 4 * i);
        if ((floats >> i & 1) && (w & 0x7f800000) == 0x7f800000 && (w & 0x007fffff)) w = 0x7fc00000;
        if (doubles >> i & 1) { double t; memcpy(&t, env.memory.data + GAME + 4 * i, 8); if (t != t) { word(0); word(0x7ff80000); i++; continue; } }
        word(w);
      }
      word(stopped);
    }
    printf("%s: %08x%08x stops=%d lines=%08x\n", NAMES[e], h1, h2, stops, lines);
  }
  return 0;
}
