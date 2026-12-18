// The ceiling: each kernel of this folder written by hand in plain C from its C#, the same
// arithmetic in the same order, no fast-math and no fused multiply-add (`scripts/fusion-bench`
// compiles it with clang at -O3 for this machine and times each kernel's step on the rows
// `setup.luau` lays out). What every other route is measured against: 1.00x is as fast as
// optimised C. `ceiling NAME ROWS STEPS` prints `NAME: N ns a step`, the median step of
// STEPS after the first 30, and a check of what the steps left so that nothing is thrown away.
//
// Two things are not what Fusion runs, and say so in the table's notes: the sine and the
// cosine are this system's own (not musl's, so not its bits), and nothing is bounds-checked.
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

// A barrier the compiler cannot see through: what was written is taken as read.
#define KEEP(p) __asm__ volatile("" : : "r"(p) : "memory")

static int rows;
static float *X, *Y, *VX, *VY, *HEAT;
static int32_t *HP, *CELL;
static const float DT = 1.0f / 60.0f;

static void lay_out(void) {
    X = calloc(rows, 4), Y = calloc(rows, 4), VX = calloc(rows, 4), VY = calloc(rows, 4);
    HEAT = calloc(rows, 4), HP = calloc(rows, 4), CELL = calloc(rows, 4);
    for (int i = 0; i < rows; i++) {
        X[i] = (float)(i % 320), Y[i] = (float)((i * 7) % 240);
        VX[i] = (float)(((i % 7) - 3) * 20), VY[i] = (float)(((i % 11) - 5) * 12);
        HEAT[i] = (float)((double)(i % 97) / 97.0), HP[i] = 50 + i % 50, CELL[i] = 0;
    }
}

static float clampf(float v, float lo, float hi) { return v < lo ? lo : v > hi ? hi : v; }

static void integrate(void) {
    for (int i = 0; i < rows; i++) {
        X[i] += VX[i] * DT;
        Y[i] += VY[i] * DT;
    }
}

static void bounds(void) {
    for (int i = 0; i < rows; i++) {
        float x = X[i], y = Y[i], vx = VX[i], vy = VY[i];
        VX[i] = x < 0.0f ? fabsf(vx) : x > 320.0f ? -fabsf(vx) : vx;
        VY[i] = y < 0.0f ? fabsf(vy) : y > 240.0f ? -fabsf(vy) : vy;
        X[i] = clampf(x, 0.0f, 320.0f);
        Y[i] = clampf(y, 0.0f, 240.0f);
    }
}

static void branchy(void) {
    double step = DT;
    for (int i = 0; i < rows; i++) {
        double heat = HEAT[i] + 0.75 * step;
        int hp = HP[i];
        if (heat > 1.0) { heat -= 1.0; hp -= 1; }
        if (hp <= 0) { hp = 100; heat = heat * 0.5; }
        else if (X[i] > 160.0f) heat += 0.01;
        HEAT[i] = (float)heat;
        HP[i] = hp;
    }
}

static void nested(void) {
    int some = rows < 768 ? rows : 768;
    for (int i = 0; i < some; i++) {
        float x = X[i], y = Y[i];
        int near = 0;
        for (int j = 0; j < some; j++) {
            float dx = X[j] - x, dy = Y[j] - y;
            if (dx * dx + dy * dy < 400.0f) near++;
        }
        CELL[i] = near;
    }
}

// The dictionary of `table.cs`, as .NET's and Fusion's are made: a prime count of slots,
// buckets of chained entries, twice as many slots when full. Made anew every step.
typedef struct { int32_t hash, next, key, value; } Entry;
typedef struct { int32_t *buckets; Entry *entries; int size, used; } Dict;

static int prime(int least) {
    int at = least < 3 ? 3 : least | 1;
    for (;; at += 2) {
        int is = 1;
        for (int d = 3; d * d <= at; d += 2)
            if (at % d == 0) { is = 0; break; }
        if (is) return at;
    }
}

static void grow(Dict *d) {
    int size = prime(d->size ? 2 * d->used : 0);
    Entry *more = calloc(size, sizeof(Entry));
    if (d->used) memcpy(more, d->entries, d->used * sizeof(Entry));
    free(d->entries), free(d->buckets);
    d->entries = more, d->buckets = calloc(size, 4), d->size = size;
    for (int s = 0; s < d->used; s++) {
        int b = (int)((uint32_t)more[s].hash % (uint32_t)size);
        more[s].next = d->buckets[b] - 1;
        d->buckets[b] = s + 1;
    }
}

static int find(const Dict *d, int key) {
    if (!d->size) return -1;
    for (int at = d->buckets[(uint32_t)key % (uint32_t)d->size] - 1; at >= 0; at = d->entries[at].next)
        if (d->entries[at].hash == key && d->entries[at].key == key) return at;
    return -1;
}

static void put(Dict *d, int key, int value) {
    int at = find(d, key);
    if (at >= 0) { d->entries[at].value = value; return; }
    if (d->used == d->size) grow(d);
    int b = (int)((uint32_t)key % (uint32_t)d->size), s = d->used++;
    d->entries[s] = (Entry){key, d->buckets[b] - 1, key, value};
    d->buckets[b] = s + 1;
}

static int crowd;
static void table(void) {
    Dict d = {0};
    int some = rows < 20000 ? rows : 20000;
    for (int i = 0; i < some; i++) {
        int key = (int)(X[i] * 0.125f) * 64 + (int)(Y[i] * 0.125f);
        int at = find(&d, key);
        put(&d, key, (at >= 0 ? d.entries[at].value : 0) + 1);
    }
    int most = 0;
    for (int i = 0; i < some; i++) {
        int key = (int)(X[i] * 0.125f) * 64 + (int)(Y[i] * 0.125f);
        int here = d.entries[find(&d, key)].value;
        if (here > most) most = here;
    }
    crowd = most;
    free(d.entries), free(d.buckets);
}

// `text.cs`: a line a row for 64 rows, in a buffer that doubles, then hashed by character.
static char *text;
static int room, length, letters, mark;
static void add(const char *s, int n) {
    if (length + n > room) {
        while (length + n > room) room = room ? 2 * room : 16;
        text = realloc(text, room);
    }
    memcpy(text + length, s, n), length += n;
}
static void number(int v) {
    char digits[12];
    int n = 0;
    unsigned u = v < 0 ? 0u - (unsigned)v : (unsigned)v;
    do digits[11 - n++] = (char)('0' + u % 10); while ((u /= 10) != 0);
    if (v < 0) digits[11 - n++] = '-';
    add(digits + 12 - n, n);
}
static void lines(void) {
    int some = rows < 64 ? rows : 64;
    length = 0, room = 0, free(text), text = NULL;
    for (int i = 0; i < some; i++) {
        add("row ", 4), number(i);
        add(": hp ", 5), number(HP[i]);
        add("/", 1), add("100", 3), add("\n", 1);
    }
    uint32_t m = 17;
    for (int i = 0; i < length; i++) m = m * 31u + (uint32_t)(unsigned char)text[i];
    letters = length, mark = (int)m;
}

static double swing;
static void maths(void) {
    int some = rows < 20000 ? rows : 20000;
    double sum = 0.0;
    for (int i = 0; i < some; i++) {
        double a = X[i] * 0.01;
        double s = sin(a), c = cos(a);
        sum += sqrt(s * s + c * c * (double)HEAT[i]);
    }
    swing = sum;
}

static int32_t items[32768];
static int turn, last;
static void fill(void) {
    turn++;
    for (int round = 0; round < 16; round++) {
        for (int i = 0; i < 32768; i++) items[i] = turn + round;
        KEEP(items);
    }
    last = items[turn & 32767];
}

// `sums.cs`: four sums, lane k adding rows 4t + k, then (0 + 1) + (2 + 3), then the rest.
static float total;
static void sums(void) {
    float s0 = 0.0f, s1 = 0.0f, s2 = 0.0f, s3 = 0.0f;
    int i = 0;
    for (; i + 4 <= rows; i += 4) {
        s0 += X[i] * VX[i], s1 += X[i + 1] * VX[i + 1];
        s2 += X[i + 2] * VX[i + 2], s3 += X[i + 3] * VX[i + 3];
    }
    float t = (s0 + s1) + (s2 + s3);
    for (; i < rows; i++) t += X[i] * VX[i];
    total = t * DT;
}

static float left[16384], right[16384], summed[16384], *scaled;
static float added;
static void arrays(void) {
    if (!scaled) {
        scaled = malloc(8192 * 4);
        for (int i = 0; i < 8192; i++) scaled[i] = 1.0f + i * 0.001f;
    }
    for (int i = 0; i < 16384; i++) {
        left[i] = i * 0.5f + DT;
        right[i] = 100.0f - i * 0.25f;
    }
    for (int round = 0; round < 4; round++) {
        for (int i = 0; i < 16384; i++) summed[i] = left[i] + right[i];
        KEEP(summed);
        for (int i = 0; i < 16384; i++) left[i] = summed[i] + right[i];
        KEEP(left);
        float by = round % 2 == 0 ? 1.5f : 1.0f / 1.5f;
        for (int i = 0; i < 8192; i++) scaled[i] = scaled[i] * by;
        KEEP(scaled);
    }
    added = summed[777] + left[4096] + scaled[100];
}

static int earlier(const void *a, const void *b) {
    long x = *(const long *)a, y = *(const long *)b;
    return (x > y) - (x < y);
}

int main(int argc, char **argv) {
    if (argc != 4) return fprintf(stderr, "ceiling NAME ROWS STEPS\n"), 2;
    static const struct { const char *name; void (*step)(void); } kernels[] = {
        {"integrate", integrate}, {"bounds", bounds}, {"branchy", branchy}, {"nested", nested},
        {"table", table}, {"text", lines}, {"maths", maths}, {"fill", fill}, {"arrays", arrays},
        // `vectors.cs` is `bounds.cs` written with .NET's vectors: the same C.
        {"vectors", bounds}, {"sums", sums},
    };
    void (*step)(void) = NULL;
    for (size_t k = 0; k < sizeof kernels / sizeof kernels[0]; k++)
        if (!strcmp(argv[1], kernels[k].name)) step = kernels[k].step;
    if (!step) return fprintf(stderr, "no kernel is called %s\n", argv[1]), 2;
    rows = atoi(argv[2]);
    int steps = atoi(argv[3]);
    if (steps <= 30) return fprintf(stderr, "more than 30 steps\n"), 2;
    lay_out();
    long *took = malloc(sizeof(long) * steps);
    for (int s = 0; s < steps; s++) {
        uint64_t a = clock_gettime_nsec_np(CLOCK_UPTIME_RAW);
        step();
        KEEP(X); KEEP(HP); KEEP(CELL); KEEP(HEAT);
        took[s] = (long)(clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - a);
    }
    qsort(took + 30, steps - 30, sizeof(long), earlier);
    double check = X[1] + Y[2] + VX[3] + HEAT[4] + HP[5] + CELL[6] + crowd + letters + mark + swing + last + added + total;
    printf("%s: %ld ns a step (check %.6g)\n", argv[1], took[30 + (steps - 30) / 2], check);
    return 0;
}
