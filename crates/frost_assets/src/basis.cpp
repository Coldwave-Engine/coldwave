// The one C++ file that includes Basis Universal's transcoder (`basis/`, see VENDORED there):
// what `basis.rs` calls. Numbers and byte arrays cross, and nothing is kept between calls but
// the transcoder's own tables. Built without exceptions (`build.rs`), and neither library
// throws one: where the transcoder finds no memory it ends the program.

#include "transcoder/basisu_transcoder.h"

using basist::transcoder_texture_format;

extern "C" {

// Makes the transcoder's tables: called once, before anything else here.
void frost_basis_open(void) { basist::basisu_transcoder_init(); }

// Makes `levels` levels of the KTX2 file of `length` bytes at `file`, from level `skip` on, into
// `into` (0 RGBA, 1 ASTC 4x4, 2 BC7, 3 ETC2 with alpha), one after another at `out`, which
// has room for `room` bytes. Returns 1 when all were made and filled `out` to the byte, or 0.
int frost_basis_levels(const uint8_t *file, uint32_t length, uint32_t skip, uint32_t levels, uint32_t into,
                       uint8_t *out, size_t room) {
    static const transcoder_texture_format kinds[4] = {
        transcoder_texture_format::cTFRGBA32,
        transcoder_texture_format::cTFASTC_4x4_RGBA,
        transcoder_texture_format::cTFBC7_RGBA,
        transcoder_texture_format::cTFETC2_RGBA,
    };
    if (into > 3) return 0;
    basist::ktx2_transcoder of;
    if (!of.init(file, length) || of.get_faces() != 1 || of.get_layers() > 1) return 0;
    if (skip >= of.get_levels() || !levels || levels > of.get_levels() - skip) return 0;
    if (!of.start_transcoding()) return 0;
    for (uint32_t level = skip; level < skip + levels; level++) {
        uint32_t width = of.get_width() >> level, height = of.get_height() >> level;
        if (!width) width = 1;
        if (!height) height = 1;
        // What the transcoder is told it may write, in pixels or in blocks, and its bytes.
        uint64_t units = into ? uint64_t((width + 3) / 4) * ((height + 3) / 4) : uint64_t(width) * height;
        uint64_t bytes = units * (into ? 16 : 4);
        if (bytes > room || units > UINT32_MAX) return 0;
        if (!of.transcode_image_level(level, 0, 0, out, uint32_t(units), kinds[into])) return 0;
        out += bytes;
        room -= size_t(bytes);
    }
    return room == 0;
}

}  // extern "C"
