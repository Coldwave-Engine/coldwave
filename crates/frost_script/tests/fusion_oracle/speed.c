// Test only, for a person: one of `speed.cs`'s methods called over and over as machine
// code, the module through wasm2c and this machine's C compiler with the export's flags.
// `speed NAME N REPS CALLS` prints the sum of what the calls gave, as `speed.mjs` does.
// Built by `speed.rs` beside wasm2c's `game.c` with `methods.h`, which it writes: `call`.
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
#include "methods.h"
// A module whose loops are cut into chunks (`speed.rs` then defines this): here in order
// on the one thread, as on a page; what threads add is measured through the door.
#ifdef FROST_FUSION_CHUNKS
static w2c_game* chunked;
void w2c_env_chunks(struct w2c_env* e, u32 which, u32 count) {
  (void)e;
  for (u32 k = 0; k < count; k++) w2c_game_frost_chunk(chunked, which, k, 0);
}
#endif
#define PAGES 96

int main(int argc, char** argv) {
  if (argc < 5) return 2;
  env.memory.data = calloc(PAGES, 65536);
  env.memory.size = (uint64_t)PAGES * 65536;
  env.memory.data_end = env.memory.data + env.memory.size;
  env.memory.pages = PAGES; env.memory.max_pages = 65536; env.memory.page_size = 65536; env.memory.is64 = 0;
  w2c_game game;
  wasm2c_game_instantiate(&game, &env);
#ifdef FROST_FUSION_CHUNKS
  chunked = &game;
#endif
  int n = atoi(argv[2]), reps = atoi(argv[3]), calls = atoi(argv[4]);
  uint32_t sum = 0;
  if (setjmp(stop)) { printf("stop %u\n", w2c_game_frost_stopped(&game)); return 1; }
  for (int at = 0; at < calls; at++) sum += call(argv[1], &game, n, reps);
  printf("%d\n", (int32_t)sum);
  return 0;
}
