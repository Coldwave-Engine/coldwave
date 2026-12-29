// The random loops as machine code: the module node was given (`heap.mjs`), through wasm2c
// and this machine's C compiler with the export's flags, called with each line of a file,
// `NAME,A,B`, and what it says of each: the number, or the line a stop named.
//
// Built by `loops.rs` beside wasm2c's `game.c` with `entries.h`, which it writes: an
// `ENTRY(name)` for each method.
#include <setjmp.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "wasm-rt.h"
#include "game.h"
struct w2c_env { wasm_rt_memory_t memory; };
static struct w2c_env env;
static w2c_game game;
static jmp_buf stop;
wasm_rt_memory_t* w2c_env_memory(struct w2c_env* e) { return &e->memory; }
void wasm_rt_trap(wasm_rt_trap_t code) { (void)code; longjmp(stop, 1); }
#ifdef FROST_CHUNKS
void w2c_env_chunks(struct w2c_env* e, u32 which, u32 count) {
  (void)e;
  for (u32 k = 0; k < count; k++) w2c_game_frost_chunk(&game, which, k, 0);
}
#endif
static const struct { const char* name; u32 (*call)(w2c_game*, u32, u32); } ENTRIES[] = {
#define ENTRY(name) {#name, w2c_game_##name},
#include "entries.h"
};
#define NENT (sizeof ENTRIES / sizeof *ENTRIES)
// The module's own 64 KiB and the step's arena, and a page more, as `heap.mjs` gives it.
#define PAGES 130

int main(int argc, char** argv) {
  FILE* calls = argc > 1 ? fopen(argv[1], "r") : NULL;
  if (!calls) return 2;
  env.memory.data = calloc(PAGES, 65536);
  env.memory.size = (uint64_t)PAGES * 65536;
  env.memory.data_end = env.memory.data + env.memory.size;
  env.memory.pages = PAGES; env.memory.max_pages = 65536; env.memory.page_size = 65536; env.memory.is64 = 0;
  wasm2c_game_instantiate(&game, &env);
  char name[128];
  int a, b;
  static size_t at;
  while (fscanf(calls, "%127[^,],%d,%d\n", name, &a, &b) == 3) {
    for (at = 0; at < NENT && strcmp(ENTRIES[at].name, name); at++) {}
    if (at == NENT) return 3;
    if (setjmp(stop) == 0) printf("%s,%d,%d = %d\n", name, a, b, (int)ENTRIES[at].call(&game, (u32)a, (u32)b));
    else printf("%s,%d,%d stop %u\n", name, a, b, w2c_game_frost_stopped(&game));
  }
  return 0;
}
