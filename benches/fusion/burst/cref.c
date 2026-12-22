// The C reference for the Burst comparison: Coldwave's own ceiling (benches/fusion/ceiling.c,
// included as it is) stepped and counted the way Assets/Bench/Bench.cs steps and counts the
// Burst jobs. `cref NAME ROWS STEPS` prints the median step in ns after the first 30, the
// instructions retired a step over steps 100..STEPS (proc_pid_rusage, as
// tests/fusion_oracle/replay.c reads them, a read's own cost taken off), the least step,
// steps 1..11, and an FNV-1a hash of every output array, under the names Bench.cs uses.
// Build: cc -O3 -ffp-contract=off -fno-fast-math -I BENCHES_FUSION cref.c -o cref
#include <libproc.h>
#include <unistd.h>
#include <stddef.h>
#define main ceiling_main
#include "ceiling.c"
#undef main

static uint64_t retired(void) {
    struct rusage_info_v4 info;
    return proc_pid_rusage(getpid(), RUSAGE_INFO_V4, (rusage_info_t *)&info) == 0 ? info.ri_instructions : 0;
}
static uint64_t fnv(const void *at, size_t bytes) {
    uint64_t h = 14695981039346656037ull;
    for (size_t i = 0; i < bytes; i++) h ^= ((const unsigned char *)at)[i], h *= 1099511628211ull;
    return h;
}
static int by(const void *a, const void *b) {
    double x = *(const double *)a, y = *(const double *)b;
    return (x > y) - (x < y);
}
int main(int argc, char **argv) {
    if (argc == 2 && !strcmp(argv[1], "offset")) return printf("%zu\n", offsetof(struct rusage_info_v4, ri_instructions)), 0;
    if (argc != 4) return fprintf(stderr, "cref NAME ROWS STEPS\n"), 2;
    static const struct { const char *name; void (*step)(void); } kernels[] = {
        {"integrate", integrate}, {"bounds", bounds}, {"branchy", branchy}, {"nested", nested},
        {"table", table}, {"text", lines}, {"maths", maths}, {"fill", fill}, {"arrays", arrays},
        {"vectors", bounds}, {"sums", sums},
    };
    void (*step)(void) = NULL;
    for (size_t k = 0; k < sizeof kernels / sizeof kernels[0]; k++)
        if (!strcmp(argv[1], kernels[k].name)) step = kernels[k].step;
    if (!step) return 2;
    rows = atoi(argv[2]);
    int steps = atoi(argv[3]);
    lay_out();
    uint64_t read = ~0ull;
    for (int i = 0; i < 2000; i++) { uint64_t a = retired(), b = retired(); if (b - a < read) read = b - a; }
    double *took = malloc(sizeof(double) * steps), *did = malloc(sizeof(double) * steps);
    for (int s = 0; s < steps; s++) {
        uint64_t i0 = retired();
        uint64_t a = clock_gettime_nsec_np(CLOCK_UPTIME_RAW);
        step();
        KEEP(X); KEEP(HP); KEEP(CELL); KEEP(HEAT);
        took[s] = (double)(clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - a);
        did[s] = (double)(retired() - i0) - (double)read;
    }
    double mean = 0, first = 0, least = 1e300;
    for (int s = 100; s < steps; s++) { mean += did[s]; if (did[s] < least) least = did[s]; }
    for (int s = 1; s < 12 && s < steps; s++) first += did[s];
    qsort(took + 30, steps - 30, sizeof(double), by);
    printf("%s ns %.0f instructions %.0f least %.0f first %.0f\n", argv[1], took[30 + (steps - 30) / 2], mean / (steps - 100), least, first / 11);
    int32_t written[2] = {letters, mark}, filled[2] = {turn, last};
    size_t n = (size_t)rows * 4;
    printf("X=%016llx Y=%016llx VX=%016llx VY=%016llx HEAT=%016llx HP=%016llx CELL=%016llx crowd=%016llx written=%016llx swing=%016llx filled=%016llx items=%016llx left=%016llx right=%016llx summed=%016llx scaled=%016llx added=%016llx total=%016llx\n",
           fnv(X, n), fnv(Y, n), fnv(VX, n), fnv(VY, n), fnv(HEAT, n), fnv(HP, n), fnv(CELL, n), fnv(&crowd, 4), fnv(written, 8),
           fnv(&swing, 8), fnv(filled, 8), fnv(items, sizeof items), fnv(left, sizeof left), fnv(right, sizeof right),
           fnv(summed, sizeof summed), fnv(scaled, scaled ? 8192 * 4 : 0), fnv(&added, 4), fnv(&total, 4));
    return 0;
}
