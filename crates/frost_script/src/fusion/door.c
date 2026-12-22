// The native door of a game's Fusion module: what `web/fusion.js` is on a page.
//
// `frost export` compiles this file with the C that wasm2c made of the game's module
// (`game.c`, `game.h`) into the game's own library, and the player calls the one function
// at the end of it (`frost_script/src/fusion_native.rs`). No other C is linked: nothing of
// wasm2c's runtime, nothing of the C library but `sigsetjmp`, `siglongjmp` (`setjmp` and
// `longjmp` on Windows) and `memcpy` (and, where the compiler emulates thread-locals, as for Android below API 29, what that
// emulation calls: pthread's keys and `malloc`, once a thread).
//
// The ABI, version 9 (1 until the step's arena came, above which the loan may now sit; 2
// until the game's code could ask the engine, which is what `host` answers; 3 until the
// module counted its own calls, where wasm2c's count had an answer of its own here; 4 until a
// loop's rows could be cut into chunks, which `host` may run on several threads; 5 until a
// call's first word carried its site's number above the call's own, which a host that
// knows no sites would take for a call it does not know; 6 until the statics area said
// its own size and had a room the loan names, where its heap was of a fixed size; 7 until a
// `World.Get`'s site was read by the field key its host lent, `fusion::ENGINE_READ`, where a
// host that knows no such call would lend a key a set of the module writes with; 8 until a
// `World.Find` and an `Input.Get` or `Held` of names written in the code were read from the
// answers the host lent with the ring, `fusion::ENGINE_STEADY`, which a host that knows no
// such mark would take for a call it does not know).
// `frost_fusion_door(base, size, at, host)`:
//   base, size  the memory the module's 32-bit addresses are offsets into. The player owns
//               it; nothing here keeps `base` after the call returns.
//   at          where the loan's eight 32-bit words are in it:
//               0 script, 1 columns, 2 counts, 3 kept, 4 dt, 5 slots (the module's own six),
//               6 the operation: 0 count, 1 fresh, 2 step, 3 this ABI's version,
//               7 the answer, written here: 0 for done (the count, the version, for those);
//                 minus the script's line for a stop (calls nested too deep are one, with
//                 the module's mark: `fusion/emit/depth.rs`); or FROST_FUSION_OUT.
//               then, for a module with the step's arena, 8 and 9: where it starts and
//               ends, which the module reads itself; and 10, where the ring is that a
//               step writes its sets down in (0 for none), which a module that writes
//               sets down reads itself (`emit/written.rs`); and 11 and 12, for a module
//               with static fields, where the room of its statics area starts and ends
//               (`emit/statics.rs`).
//   host        who answers what the game's code asks of the engine while a step runs, or
//               null when the player answers nothing: `asked(context, words)` is the
//               module's import `engine.call` (its eight words in order: which call, where
//               its sixteen numbers are, its texts, their lengths, how many, where text
//               comes back, how much, the script's line; every address an offset into
//               `base`), answering 0 or more, or below 0 to refuse, which stops the step;
//               `maths(which, x, y)` is `engine.math`. Both are called on this thread,
//               inside this call, and nothing of `host` is kept after it. A module that
//               asks nothing never looks at it. `chunks(context, run, job, count)` runs
//               `run(job, k, worker)` once for each k below `count`, on this thread and up
//               to seven others, in any order, and returns when all have run; `worker` is
//               which of them (0 this one, below 8), and no two run with the same one at
//               once. With no host, or none there, this thread runs them in order.
//   returns     0 when it answered, 1 when `at` is not eight words inside the memory (then
//               nothing was read or written).
//
// Every load and store of the module is checked against `size` (the build sets
// WASM_RT_MEMCHECK_BOUNDS_CHECK), so the module cannot read or write outside the memory it
// was handed; and the module counts how deep its own calls are nested and stops the step
// past the deepest, so it never runs off the stack (the build sets
// WASM_RT_NONCONFORMING_UNCHECKED_STACK_EXHAUSTION: wasm2c's own count is a thread-local,
// looked up on entering and leaving every function). Nothing is kept between calls but the
// thread's own trap state:
// the memory and the module's instance are on this call's stack, so two threads, or two
// games in one process, do not meet.
#if !defined(__STDC_VERSION__) || __STDC_VERSION__ < 201112L
#error "the door is C11: it needs _Thread_local for the thread's trap state"
#endif
// A trap leaves by `siglongjmp` to where `sigsetjmp` was told to keep no signal mask: the
// door changes none, and keeping it is a system call on every `setjmp` of Apple's and the
// BSDs' C libraries, once for every chunk of rows (where Windows has no `sigsetjmp`, its
// `setjmp` keeps none either).
#if !defined(_WIN32) && !defined(__APPLE__) && !defined(_POSIX_C_SOURCE)
#define _POSIX_C_SOURCE 200809L
#endif
#include <setjmp.h>
#if defined(_WIN32)
typedef jmp_buf frost_jmp;
#define FROST_SETJMP(at) setjmp(at)
#define FROST_LONGJMP(at) longjmp(at, 1)
#else
typedef sigjmp_buf frost_jmp;
#define FROST_SETJMP(at) sigsetjmp(at, 0)
#define FROST_LONGJMP(at) siglongjmp(at, 1)
#endif
#include <stdint.h>
#include <string.h>
#include "wasm-rt.h"
#include "game.h"

#define FROST_FUSION_ABI 9
// An address outside the memory: never met unless the module or the loan is wrong.
#define FROST_FUSION_OUT (-2147418114) /* -0x7FFF0002 */

struct frost_fusion_host {
  int32_t (*asked)(void* context, const int32_t* words);
  double (*maths)(int32_t which, double x, double y);
  void* context;
  void (*chunks)(void* context, void (*run)(void* job, uint32_t k, uint32_t worker), void* job, uint32_t count);
};

struct w2c_env {
  wasm_rt_memory_t memory;
#ifdef FROST_FUSION_CHUNKS
  w2c_game* game;
  const struct frost_fusion_host* host;
#endif
};

// A module that asks the engine (wasm2c then declares these two, and the build defines
// FROST_FUSION_ENGINE): each import hands what it was given to the host. With no host
// the call is refused, which stops the step, and the maths are nothing; a player that
// loads such a module always gives one.
#ifdef FROST_FUSION_ENGINE
struct w2c_engine {
  const struct frost_fusion_host* host;
};

u32 w2c_engine_call(struct w2c_engine* engine, u32 op, u32 numbers, u32 texts, u32 lengths, u32 many,
                    u32 back, u32 room, u32 line) {
  int32_t words[8] = {(int32_t)op,   (int32_t)numbers, (int32_t)texts, (int32_t)lengths,
                      (int32_t)many, (int32_t)back,    (int32_t)room,  (int32_t)line};
  if (!engine->host || !engine->host->asked) return (u32)-1;
  return (u32)engine->host->asked(engine->host->context, words);
}

f64 w2c_engine_math(struct w2c_engine* engine, u32 which, f64 x, f64 y) {
  if (!engine->host || !engine->host->maths) return 0.0;
  return engine->host->maths((int32_t)which, x, y);
}
#endif

static _Thread_local frost_jmp* stop;
static _Thread_local wasm_rt_trap_t caught;

wasm_rt_memory_t* w2c_env_memory(struct w2c_env* env) {
  return &env->memory;
}

// What the generated C calls where WebAssembly traps. It does not return.
void wasm_rt_trap(wasm_rt_trap_t code) {
  caught = code;
  FROST_LONGJMP(*stop);
}

// A module whose loops are cut into chunks (the build defines FROST_FUSION_CHUNKS): its
// `env.chunks(which, count)` has the host run `frost_chunk(which, k, worker)` for each chunk. The
// instance is shared: a chunk touches only the memory, which does not grow meanwhile, and
// no global (it calls nothing and allocates nothing). It cannot stop either, as the loop
// read where every chunk ends before any ran; a trap all the same is kept, not followed
// on that thread, and once every chunk has run it is this thread's (the first kept).
#ifdef FROST_FUSION_CHUNKS
#include <stdatomic.h>

struct chunks {
  w2c_game* game;
  uint32_t which;
  atomic_int trapped;
};

static void chunk(void* job, uint32_t k, uint32_t worker) {
  struct chunks* chunks = job;
  frost_jmp here;
  frost_jmp* outer = stop;
  stop = &here;
  if (FROST_SETJMP(here) == 0) {
    w2c_game_frost_chunk(chunks->game, chunks->which, k, worker);
  } else {
    int none = 0;
    atomic_compare_exchange_strong(&chunks->trapped, &none, (int)caught + 1);
  }
  stop = outer;
}

void w2c_env_chunks(struct w2c_env* env, u32 which, u32 count) {
  struct chunks chunks = {env->game, which, 0};
  if (env->host && env->host->chunks) {
    env->host->chunks(env->host->context, chunk, &chunks, count);
  } else {
    for (u32 k = 0; k < count; k++) chunk(&chunks, k, 0);
  }
  int trapped = atomic_load(&chunks.trapped);
  if (trapped) wasm_rt_trap((wasm_rt_trap_t)(trapped - 1));
}
#endif

#if defined(_WIN32)
__declspec(dllexport)
#else
__attribute__((visibility("default")))
#endif
int32_t frost_fusion_door(uint8_t* base, uint64_t size, uint32_t at, const struct frost_fusion_host* host) {
  if ((at & 3u) != 0 || (uint64_t)at + 32u > size) return 1;
  struct w2c_env env;
  w2c_game game;
  uint32_t word[8];
  int32_t answer = 1;
  env.memory.data = base;
  env.memory.data_end = base + size;
  env.memory.size = size;
  env.memory.pages = size >> 16;
  env.memory.max_pages = 65536;
  env.memory.is64 = 0;
  env.memory.page_size = 65536;
  memcpy(word, base + at, sizeof word);
#ifdef FROST_FUSION_CHUNKS
  env.game = &game;
  env.host = host;
#endif
#ifdef FROST_FUSION_ENGINE
  struct w2c_engine engine;
  engine.host = host;
  wasm2c_game_instantiate(&game, &engine, &env);
#else
  (void)host;
  wasm2c_game_instantiate(&game, &env);
#endif
  frost_jmp here;
  stop = &here;
  if (FROST_SETJMP(here) == 0) {
    if (word[6] == 0) answer = (int32_t)w2c_game_frost_count(&game);
    if (word[6] == 1) answer = (int32_t)w2c_game_frost_fresh(&game, word[0], word[3]);
    if (word[6] == 2) answer = (int32_t)w2c_game_frost_step(&game, at);
    if (word[6] == 3) answer = FROST_FUSION_ABI;
  } else if (caught == WASM_RT_TRAP_OOB) {
    answer = FROST_FUSION_OUT;
  } else {
    // A stop of the script's own: Fusion wrote its line down before it trapped.
    uint32_t line = w2c_game_frost_stopped(&game);
    answer = -(int32_t)(line ? line : 1);
  }
  memcpy(base + at + 28, &answer, sizeof answer);
  return 0;
}
