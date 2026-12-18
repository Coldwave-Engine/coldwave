// The one C file that includes stb_truetype (../stb, see VENDORED there). Its functions
// take numbers and arrays of numbers, so no structure of the library is declared in
// Rust: `ttf.rs` keeps a font's state as bytes it never looks into.
//
// The library's own first lines: no security guarantee, not for untrusted font files.
// It reads past the end of a file that lies about its tables. Only fonts a game ships
// are given to it.

#include <math.h>
#include <stddef.h>

#define STBTT_STATIC
#define STB_TRUETYPE_IMPLEMENTATION
// A broken font must not stop the program: the library's checks are for its authors.
#define STBTT_assert(x) ((void)0)
#include "../stb/stb_truetype.h"

// How many bytes a font's state takes. `ttf.rs` keeps that many, aligned for pointers.
int frost_ttf_state_size(void) {
    return (int)sizeof(stbtt_fontinfo);
}

// Reads a font file's tables into `state`. `data` must stay where it is for as long as
// `state` is used: the state points into it. Returns 1, or 0 when it is not a font this
// library reads.
int frost_ttf_open(void *state, const unsigned char *data) {
    int offset = stbtt_GetFontOffsetForIndex(data, 0);
    if (offset < 0) {
        return 0;
    }
    return stbtt_InitFont((stbtt_fontinfo *)state, data, offset);
}

// The font's own glyph for a character, or 0 when it has none.
int frost_ttf_glyph(const void *state, int character) {
    return stbtt_FindGlyphIndex((const stbtt_fontinfo *)state, character);
}

// A line's measures at `size` pixels to the em, in pixels: how far above the baseline
// letters reach, how far below (a negative number), and the gap between two lines.
void frost_ttf_line(const void *state, float size, float *out3) {
    const stbtt_fontinfo *font = (const stbtt_fontinfo *)state;
    float scale = stbtt_ScaleForMappingEmToPixels(font, size);
    int ascent, descent, gap;
    stbtt_GetFontVMetrics(font, &ascent, &descent, &gap);
    out3[0] = ascent * scale;
    out3[1] = descent * scale;
    out3[2] = gap * scale;
}

// How far the pen moves after a glyph, in pixels.
float frost_ttf_advance(const void *state, float size, int glyph) {
    const stbtt_fontinfo *font = (const stbtt_fontinfo *)state;
    int advance, bearing;
    stbtt_GetGlyphHMetrics(font, glyph, &advance, &bearing);
    return advance * stbtt_ScaleForMappingEmToPixels(font, size);
}

// How much closer or further the second glyph of a pair stands, in pixels.
float frost_ttf_kern(const void *state, float size, int first, int second) {
    const stbtt_fontinfo *font = (const stbtt_fontinfo *)state;
    return stbtt_GetGlyphKernAdvance(font, first, second) * stbtt_ScaleForMappingEmToPixels(font, size);
}

// A glyph's outline with each point moved right by `shear` times its height above the
// baseline, in whole font units: a slant. The sums are in doubles, where each is exact,
// so every device moves every point alike. The answer is the number of points; the
// caller frees them with `stbtt_FreeShape`.
static int slanted(const stbtt_fontinfo *font, int glyph, float shear, stbtt_vertex **out) {
    int count = stbtt_GetGlyphShape(font, glyph, out);
    for (int at = 0; at < count; at++) {
        stbtt_vertex *point = &(*out)[at];
        point->x = (stbtt_vertex_type)floor((double)point->x + (double)shear * (double)point->y + 0.5);
        point->cx = (stbtt_vertex_type)floor((double)point->cx + (double)shear * (double)point->cy + 0.5);
        point->cx1 = (stbtt_vertex_type)floor((double)point->cx1 + (double)shear * (double)point->cy1 + 0.5);
    }
    return count;
}

// The box of pixels a slanted outline covers at `scale`: left, top, right, bottom, as
// `stbtt_GetGlyphBitmapBox` gives them. Nothing to draw: all 0.
static void slanted_box(const stbtt_vertex *points, int count, float scale, int *out4) {
    out4[0] = out4[1] = out4[2] = out4[3] = 0;
    if (count == 0) {
        return;
    }
    int left = points[0].x, right = points[0].x, bottom = points[0].y, top = points[0].y;
    for (int at = 0; at < count; at++) {
        const stbtt_vertex *point = &points[at];
        int xs[3] = {point->x, point->cx, point->cx1}, ys[3] = {point->y, point->cy, point->cy1};
        // A curve's control points count only when it is a curve.
        int used = point->type == STBTT_vcubic ? 3 : point->type == STBTT_vcurve ? 2 : 1;
        for (int i = 0; i < used; i++) {
            left = xs[i] < left ? xs[i] : left;
            right = xs[i] > right ? xs[i] : right;
            bottom = ys[i] < bottom ? ys[i] : bottom;
            top = ys[i] > top ? ys[i] : top;
        }
    }
    out4[0] = (int)floor(left * scale);
    out4[1] = (int)floor(-top * scale);
    out4[2] = (int)ceil(right * scale);
    out4[3] = (int)ceil(-bottom * scale);
}

// The box of pixels a glyph covers, slanted by `shear`, from the pen's place on the
// baseline, y downwards: left, top, right, bottom.
void frost_ttf_box(const void *state, float size, int glyph, float shear, int *out4) {
    const stbtt_fontinfo *font = (const stbtt_fontinfo *)state;
    float scale = stbtt_ScaleForMappingEmToPixels(font, size);
    if (shear == 0.0f) {
        stbtt_GetGlyphBitmapBox(font, glyph, scale, scale, &out4[0], &out4[1], &out4[2], &out4[3]);
        return;
    }
    stbtt_vertex *points;
    int count = slanted(font, glyph, shear, &points);
    slanted_box(points, count, scale, out4);
    stbtt_FreeShape(font, points);
}

// Draws a glyph's coverage, slanted by `shear`, one byte a pixel, into `out`: `width` by
// `height` pixels, rows `stride` bytes apart. The box is the one `frost_ttf_box` gave.
void frost_ttf_draw(const void *state, float size, int glyph, float shear, unsigned char *out, int width, int height, int stride) {
    const stbtt_fontinfo *font = (const stbtt_fontinfo *)state;
    float scale = stbtt_ScaleForMappingEmToPixels(font, size);
    if (shear == 0.0f) {
        stbtt_MakeGlyphBitmap(font, out, width, height, stride, scale, scale, glyph);
        return;
    }
    stbtt_vertex *points;
    int count = slanted(font, glyph, shear, &points);
    int box[4];
    slanted_box(points, count, scale, box);
    stbtt__bitmap bitmap = {width, height, stride, out};
    if (count > 0) {
        stbtt_Rasterize(&bitmap, 0.35f, points, count, scale, scale, 0.0f, 0.0f, box[0], box[1], 1, font->userdata);
    }
    stbtt_FreeShape(font, points);
}
