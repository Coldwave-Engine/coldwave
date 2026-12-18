// Put in front of every Recast and Detour file and of recast.cpp by build.rs (`-include`,
// or `/FI` for Microsoft's compiler). The C library's headers are read first, under their
// own names; then the libraries' sort and four maths functions are renamed to ours, which
// recast.cpp defines and says why. Renamed on the command line instead (`-Dcosf=...`), the
// names reached into the C library's own headers too, where glibc builds names out of
// them (`__DECL_SIMD_cosf`), and no Linux build compiled.
#pragma once

#include <math.h>
#include <stddef.h>
#include <stdlib.h>

#ifdef __cplusplus
extern "C" {
#endif
void vr_sort(void* base, size_t count, size_t width, int (*compare)(const void*, const void*));
float vr_no_cosf(float);
float vr_no_sinf(float);
float vr_no_acosf(float);
float vr_no_atan2f(float, float);
#ifdef __cplusplus
}
#endif

#define qsort vr_sort
#define cosf vr_no_cosf
#define sinf vr_no_sinf
#define acosf vr_no_acosf
#define atan2f vr_no_atan2f
