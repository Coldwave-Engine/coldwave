// A picture's next smaller level made on the card, as the cook makes it (frost_assets'
// `halved`): each pixel the mean of the two by two under it, or fewer at an odd edge, a
// colour's in linear light. For a picture with no alpha, as a JPEG is. A web page's alone
// (browser_page.h).

@group(0) @binding(0) var above: texture_2d<f32>;

@vertex
fn corner(@builtin(vertex_index) at: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(at & 1u) * 4.0 - 1.0, f32(at >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

fn mean(place: vec4<f32>, colour: bool) -> vec3<f32> {
    let size = vec2<i32>(textureDimensions(above));
    let first = vec2<i32>(place.xy) * 2;
    var sum = vec3<f32>(0.0);
    var count = 0.0;
    for (var i = 0; i < 4; i++) {
        let at = first + vec2<i32>(i & 1, i >> 1u);
        if (at.x < size.x && at.y < size.y) {
            let c = textureLoad(above, at, 0).rgb;
            let light = select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
            sum += select(c, light, colour);
            count += 1.0;
        }
    }
    return sum / count;
}

@fragment
fn colour(@builtin(position) place: vec4<f32>) -> @location(0) vec4<f32> {
    let l = mean(place, true);
    let c = select(1.055 * pow(l, vec3<f32>(1.0 / 2.4)) - 0.055, l * 12.92, l <= vec3<f32>(0.0031308));
    return vec4<f32>(c, 1.0);
}

@fragment
fn plain(@builtin(position) place: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(mean(place, false), 1.0);
}
