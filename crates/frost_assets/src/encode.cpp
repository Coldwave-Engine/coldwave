// The one C++ file that includes Basis Universal's encoder (`basis/encoder`, see VENDORED there):
// what `basis.rs` calls to make a picture (a sprite's, or a model's with its levels) into a KTX2
// file of UASTC blocks, for the cook.
// Built only with the crate's `cook` feature: tools have it, a player never does. Numbers and
// byte arrays cross, and nothing is kept between calls but the encoder's own tables. Built
// without exceptions (`build.rs`); where the encoder finds no memory it ends the program.

#include "encoder/basisu_comp.h"
#include "encoder/basisu_enc.h"

#include <cstring>

extern "C" {

// Makes the encoder's tables (and the transcoder's, which it reads): called once, before
// anything else here.
void frost_basis_encoder_open(void) { basisu::basisu_encoder_init(); }

// Makes the RGBA picture `width` by `height` at `rgba` (eight bits a channel, straight
// alpha, the top row first) and its `levels - 1` smaller levels after it (each half the one
// before, a side never below 1, as `texture.rs` makes them) into a KTX2 file of those levels
// of UASTC blocks, packed with Zstandard. `colour` 1: a colour, sRGB, its error weighed as an
// eye sees it; 0: data (a normal, metal and roughness, occlusion), linear, every channel alike.
// Writes it at `out`, which has room for `room` bytes, when it fits. Returns the file's length
// (which may be more than `room`, when nothing was written), or 0 when it could not be made.
// `small` 0: UASTC; 1 to 255: ETC1S of that quality, far fewer bytes and visibly blockier.
// `threads` (1 to 64) share the blocks; with no rate-distortion pass each block is chosen
// alone, so a picture makes the same bytes on any number of them (a test holds it).
size_t frost_basis_encode(const uint8_t *rgba, uint32_t width, uint32_t height, uint32_t levels, uint32_t colour,
                          uint32_t threads, uint32_t small, uint8_t *out, size_t room) {
    if (!width || !height || width > 8192 || height > 8192 || !levels || levels > 14) return 0;
    if (!threads || threads > 64 || small > 255) return 0;
    basisu::basis_compressor_params params;
    params.m_source_mipmap_images.resize(1);
    for (uint32_t level = 0; level < levels; level++) {
        uint32_t w = width >> level, h = height >> level;
        if (!w) w = 1;
        if (!h) h = 1;
        basisu::image picture(w, h);
        std::memcpy(picture.get_ptr(), rgba, size_t(w) * h * 4);
        rgba += size_t(w) * h * 4;
        if (level == 0) {
            params.m_source_images.push_back(picture);
        } else {
            params.m_source_mipmap_images[0].push_back(picture);
        }
    }
    if (levels == 1) params.m_source_mipmap_images.clear();
    params.m_create_ktx2_file = true;
    params.m_uastc = small == 0;
    params.m_rdo_uastc = false;
    if (small) {
        params.m_quality_level = int(small);
        params.m_compression_level = 2;
    }
    params.m_mip_gen = false;
    params.m_perceptual = colour != 0;
    params.m_ktx2_srgb_transfer_func = colour != 0;
    params.m_ktx2_uastc_supercompression = basist::KTX2_SS_ZSTANDARD;
    params.m_ktx2_zstd_supercompression_level = 18;
    params.m_status_output = false;
    params.m_multithreading = threads > 1;
    basisu::job_pool pool(threads);
    params.m_pJob_pool = &pool;

    basisu::basis_compressor compressor;
    if (!compressor.init(params) || compressor.process() != basisu::basis_compressor::cECSuccess) return 0;
    const basisu::uint8_vec &file = compressor.get_output_ktx2_file();
    if (file.empty()) return 0;
    if (file.size() <= room) std::memcpy(out, file.data(), file.size());
    return file.size();
}

}  // extern "C"
