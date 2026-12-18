//! The player as a library, for Android alone: the system's own NativeActivity loads it
//! (`libfrost_player.so`, built by `frost export android` as a `cdylib`) and calls the
//! `android_main` that `frost_platform::android_main!` writes, which runs the program's
//! `main` (`main.rs`, the same file every other system's program is). On any other system
//! this library is empty.

frost_platform::on_android! {
    #[path = "main.rs"]
    mod player;

    frost_platform::android_main!(player::main);
}
