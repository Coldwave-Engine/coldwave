// 2D lights without 2D shadows (a program without `shadows2d`, made for a game with no
// `Occluder`, where no light can cast one): a light's falloff as it is.
fn shadowed(falloff: i32, u: i32, v: i32, d2: i32, shadow: i32) -> i32 {
    return falloff;
}
