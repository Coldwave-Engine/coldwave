// Owns color; reads shared View/paint as needed. No clock or history.
// sRGB bytes (0 to 1) to linear light, and back.
fn linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn encoded(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
}

// A colour's four bytes, as a vertex attribute (`Uint8x4`) carries them, from 0 to 1: each
// times the f32 nearest 1/255. Not `/ 255.0`, and not a `Unorm8x4` attribute: a device's
// own fetch divides exactly, while Metal under fast math, unpacking the bytes itself as wgpu
// does natively, multiplies by that reciprocal, and the two differ in the last bit of 126 of
// the 256 bytes, which the lit pass then rounds to a level apart. The multiply is one
// rounding, the same bits on every device.
fn unorm8(bytes: vec4<u32>) -> vec4<f32> {
    return vec4<f32>(bytes) * 0.003921568859368563;
}
