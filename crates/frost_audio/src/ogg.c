// The one C file that includes stb_vorbis (../stb, see VENDORED there). Its functions
// take numbers, arrays of numbers and one handle that Rust never looks into, so no
// structure of the library is declared in Rust.

#define STB_VORBIS_NO_STDIO
#define STB_VORBIS_NO_PUSHDATA_API
#define STB_VORBIS_NO_INTEGER_CONVERSION
#include "../stb/stb_vorbis.c"

// Opens an Ogg Vorbis file held in memory. `data` must stay where it is until
// `frost_ogg_close`: the decoder reads from it as it goes. Returns the decoder, or null
// with the library's error number in `error`.
void *frost_ogg_open(const unsigned char *data, int length, int *error) {
    return stb_vorbis_open_memory(data, length, error, NULL);
}

void frost_ogg_close(void *decoder) {
    stb_vorbis_close((stb_vorbis *)decoder);
}

// Samples of one channel in a second, channels, and how many moments the whole file is.
void frost_ogg_info(void *decoder, unsigned int *out3) {
    stb_vorbis *vorbis = (stb_vorbis *)decoder;
    stb_vorbis_info info = stb_vorbis_get_info(vorbis);
    out3[0] = info.sample_rate;
    out3[1] = (unsigned int)info.channels;
    out3[2] = stb_vorbis_stream_length_in_samples(vorbis);
}

// Decodes the next moments into `out`, which has room for `floats` numbers: the
// channels of each moment side by side, `channels` of them. Returns how many moments
// were written; 0 at the end of the file.
int frost_ogg_read(void *decoder, int channels, float *out, int floats) {
    return stb_vorbis_get_samples_float_interleaved((stb_vorbis *)decoder, channels, out, floats);
}

// Makes `moment` the next one read. Returns 1, or 0 when it is past the end.
int frost_ogg_seek(void *decoder, unsigned int moment) {
    return stb_vorbis_seek((stb_vorbis *)decoder, moment);
}
