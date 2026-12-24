// Plays a tape of a game's Fusion calls (`FROST_FUSION_TAPE`, written by the player:
// `src/fusion_room.rs`) through a library built from the same C, and says whether every
// call leaves every byte the tape says it left. Built for another processor than the one
// the tape was made on, it holds that processor's machine code to this one's.
//   replay LIBRARY TAPE [REPEATS [THREADS]]
// Where the loan's words are is the tape's own, call by call (it moves as the statics area's
// room grows); a tape made before it said so is refused.
// With REPEATS, each step is also counted and timed: called that many times more on the
// tape's bytes for the count, and that many times step after step for the time (the count
// is read outside the clock, as it is for the C of `scripts/fusion-bench`), and the
// median of all of a script's calls is printed, `script N: MEDIAN ns a step (CALLS calls),
// I instructions a step`. It is the step alone, through the door: no world, no lending, no
// copies (`scripts/fusion-bench`). I is the instructions the system says the process
// retired in each call, the least of its repeats (what reading the count and the clock
// costs taken off), summed over the script's calls and divided by its steps: on macOS, and
// 0 elsewhere. Unlike the time it does not move with the machine's load: the same library
// counts within 0.01 %.
#include <dlfcn.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#ifdef __APPLE__
#include <libproc.h>
#include <unistd.h>
// The instructions this process has retired, as the system counts them; 0 elsewhere.
static uint64_t retired(void) {
  struct rusage_info_v4 info;
  return proc_pid_rusage(getpid(), RUSAGE_INFO_V4, (rusage_info_t*)&info) == 0 ? info.ri_instructions : 0;
}
// macOS's CLOCK_MONOTONIC goes on by whole microseconds.
#define FINE_CLOCK CLOCK_UPTIME_RAW
#else
static uint64_t retired(void) { return 0; }
#define FINE_CLOCK CLOCK_MONOTONIC
#endif

static int by_size(const void* a, const void* b) {
  uint64_t x = *(const uint64_t*)a, y = *(const uint64_t*)b;
  return x < y ? -1 : x > y;
}
static uint64_t now(void) {
  struct timespec at;
  clock_gettime(FINE_CLOCK, &at);
  return (uint64_t)at.tv_sec * 1000000000ull + (uint64_t)at.tv_nsec;
}
enum { SCRIPTS = 4096, LINE = 128 };
// How much of the line at `at` is inside a memory of `size` bytes.
static size_t line_at(uint64_t at, uint64_t size) { return size - at < LINE ? (size_t)(size - at) : LINE; }

// The door, ABI 6. The host answers no call the game's code makes of the engine (it is
// refused, so a tape of a step that asks the engine does not replay to the same bytes);
// it runs a loop's chunks of rows on as many threads as the fifth argument says (1 to 8),
// on a pool made once, as a player's is, and never for fewer than 64 chunks, as a player
// (`fusion_native.rs`: one more thread for each 32 chunks).
typedef void (*run_t)(void* job, uint32_t k, uint32_t worker);
struct host {
  void* asked;
  void* maths;
  void* context;
  void (*chunks)(void* context, run_t run, void* job, uint32_t count);
};
typedef int32_t (*door_t)(uint8_t* base, uint64_t size, uint32_t at, const struct host* host);

static int threads = 1, busy, generation;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t woken = PTHREAD_COND_INITIALIZER, idle = PTHREAD_COND_INITIALIZER;
static run_t running;
static void* job;
static uint32_t count;
static atomic_uint next, workers;

static void taking(void) {
  uint32_t worker = atomic_fetch_add(&workers, 1);
  for (;;) {
    uint32_t k = atomic_fetch_add(&next, 1);
    if (k >= count) return;
    running(job, k, worker);
  }
}

static void* worker(void* unused) {
  (void)unused;
  int seen = 0;
  pthread_mutex_lock(&lock);
  for (;;) {
    while (generation == seen) pthread_cond_wait(&woken, &lock);
    seen = generation;
    pthread_mutex_unlock(&lock);
    taking();
    pthread_mutex_lock(&lock);
    if (--busy == 0) pthread_cond_signal(&idle);
  }
  return NULL;
}

static void chunks(void* context, run_t run, void* given, uint32_t chunks) {
  (void)context;
  if (threads < 2 || chunks < 64) {
    for (uint32_t k = 0; k < chunks; k++) run(given, k, 0);
    return;
  }
  pthread_mutex_lock(&lock);
  running = run, job = given, count = chunks, busy = threads - 1, generation++;
  atomic_store(&next, 0);
  atomic_store(&workers, 0);
  pthread_cond_broadcast(&woken);
  pthread_mutex_unlock(&lock);
  taking();
  pthread_mutex_lock(&lock);
  while (busy) pthread_cond_wait(&idle, &lock);
  pthread_mutex_unlock(&lock);
}

int main(int argc, char** argv) {
  if (argc < 3) return 2;
  void* library = dlopen(argv[1], RTLD_NOW);
  door_t door = library ? (door_t)dlsym(library, "frost_fusion_door") : NULL;
  FILE* tape = fopen(argv[2], "rb");
  if (!door || !tape) { fprintf(stderr, "replay: no door in %s, or no tape at %s\n", argv[1], argv[2]); return 2; }
  uint64_t size, calls = 0, steps = 0, wrong = 0, bytes = 0;
  uint32_t taped[2];
  int repeats = argc > 3 ? atoi(argv[3]) : 0;
  threads = argc > 4 ? atoi(argv[4]) : 1;
  if (threads < 1 || threads > 8) threads = 1;
  for (int t = 1; t < threads; t++) {
    pthread_t made;
    pthread_create(&made, NULL, worker, NULL);
  }
  struct host host = {NULL, NULL, NULL, chunks};
  uint64_t* took[SCRIPTS] = {0};
  // A call's instructions: the least of its repeats, less what reading the count and the
  // clock costs.
  uint64_t counted[SCRIPTS] = {0}, counts[SCRIPTS] = {0}, reading = UINT64_MAX;
  for (int k = 0; k < 1000; k++) {
    uint64_t a = retired();
    now(), now();
    uint64_t b = retired();
    if (b - a < reading) reading = b - a;
  }
  size_t timed[SCRIPTS] = {0}, room[SCRIPTS] = {0};
  while (fread(taped, 4, 2, tape) == 2) {
    // "TAP2", then where the loan is (the player's `fusion_room.rs`, `TAPED`).
    if (memcmp(&taped[0], "TAP2", 4) != 0) {
      fprintf(stderr, "replay: %s is a tape that does not say where each call's loan is (made by a `frost` before 16 Dec 2026): make it again with this one\n", argv[2]);
      return 2;
    }
    uint32_t loan = taped[1];
    if (fread(&size, 8, 1, tape) != 1 || loan > size || size - loan < 32) {
      fprintf(stderr, "replay: the tape ends inside call %llu, or its loan is outside its memory\n", (unsigned long long)calls);
      return 2;
    }
    uint8_t* before = malloc(size);
    uint8_t* after = malloc(size);
    if (!before || !after || fread(before, 1, size, tape) != size || fread(after, 1, size, tape) != size) {
      fprintf(stderr, "replay: the tape ends inside call %llu\n", (unsigned long long)calls);
      return 2;
    }
    uint32_t operation;
    memcpy(&operation, before + loan + 24, 4);
    if (operation == 2) steps++;
    uint32_t script;
    memcpy(&script, before + loan, 4);
    if (repeats > 0 && operation == 2 && script < SCRIPTS) {
      uint8_t* again = malloc(size);
      if (!again) return 2;
      uint64_t least = UINT64_MAX;
      // The count: each play from the memory the call was given. Between two plays only the
      // lines it changed are put back.
      memcpy(again, before, size);
      door(again, size, loan, &host);
      size_t lines = 0;
      uint64_t* changed = malloc((size / LINE + 1) * sizeof(uint64_t));
      if (!changed) return 2;
      for (uint64_t at = 0; at < size; at += LINE) {
        if (memcmp(again + at, before + at, line_at(at, size)) != 0) changed[lines++] = at;
      }
      for (int repeat = 0; repeat < repeats; repeat++) {
        for (size_t k = 0; k < lines; k++) memcpy(again + changed[k], before + changed[k], line_at(changed[k], size));
        uint64_t from = retired();
        now();
        door(again, size, loan, &host);
        now();
        uint64_t to = retired();
        if (to - from < least) least = to - from;
      }
      // The time: step after step, each play from the memory the last one left, as a game
      // runs and as the C's kernels are timed. Putting memory back would push the
      // step's own rows out of the cache right before the clock starts. A play that stops (a
      // heap that only a player makes larger is full) is not one: it begins again.
      for (int repeat = 0; repeat < repeats; repeat++) {
        uint64_t began = now();
        int32_t stopped = door(again, size, loan, &host);
        uint64_t ended = now();
        if (stopped) {
          memcpy(again, before, size);
          door(again, size, loan, &host);
          continue;
        }
        if (timed[script] == room[script]) {
          room[script] = room[script] ? room[script] * 2 : 256;
          took[script] = realloc(took[script], room[script] * sizeof(uint64_t));
          if (!took[script]) return 2;
        }
        took[script][timed[script]++] = ended - began;
      }
      counts[script]++;
      free(changed);
      free(again);
      counted[script] += least > reading ? least - reading : 0;
    }
    // The loan's words are at the start of what the player lends.
    int32_t refused = door(before, size, loan, &host);
    if (refused || memcmp(before, after, size) != 0) {
      if (wrong++ < 5) {
        uint64_t at = 0;
        while (at < size && before[at] == after[at]) at++;
        fprintf(stderr, "replay: call %llu (operation %u) differs first at byte %llu\n", (unsigned long long)calls, operation, (unsigned long long)at);
      }
    }
    bytes += size;
    calls++;
    free(before);
    free(after);
  }
  for (int script = 0; script < SCRIPTS; script++) {
    if (!timed[script]) continue;
    qsort(took[script], timed[script], sizeof(uint64_t), by_size);
    printf("script %d: %llu ns a step (%zu calls), %llu instructions a step\n", script, (unsigned long long)took[script][timed[script] / 2], timed[script], (unsigned long long)(counted[script] / counts[script]));
  }
  printf("%llu calls (%llu steps), %llu bytes: %llu calls differ\n", (unsigned long long)calls, (unsigned long long)steps, (unsigned long long)bytes, (unsigned long long)wrong);
  return wrong ? 1 : 0;
}
