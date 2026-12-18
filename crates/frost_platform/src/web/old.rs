//! The names the page's functions had before they were `player_…`: each is the function
//! of the new name and nothing else, kept so that a page written for the old names plays
//! on. The calls a page makes and waits for (`player_checksum` and the rest) came after
//! and have no old name. A player built with the `neutral` feature has none of these.
#![allow(missing_docs, clippy::missing_safety_doc)]

use std::ffi::{c_char, c_int};

#[no_mangle]
pub extern "C" fn frost_time(rate: f64, steps: c_int) {
    super::player_time(rate, steps);
}

#[no_mangle]
pub extern "C" fn frost_told() -> *const c_char {
    super::player_told()
}

#[no_mangle]
pub extern "C" fn frost_file_room(length: usize) -> *mut u8 {
    super::player_file_room(length)
}

#[no_mangle]
pub unsafe extern "C" fn frost_file(name: *const c_char) {
    // SAFETY: the same contract as the function of the new name.
    unsafe { super::player_file(name) }
}

#[no_mangle]
pub unsafe extern "C" fn frost_save(slot: *const c_char) {
    // SAFETY: the same contract as the function of the new name.
    unsafe { super::player_save(slot) }
}

#[no_mangle]
pub unsafe extern "C" fn frost_key(code: *const c_char, down: c_int) -> c_int {
    // SAFETY: the same contract as the function of the new name.
    unsafe { super::player_key(code, down) }
}

#[no_mangle]
pub extern "C" fn frost_pointer(x: f64, y: f64) {
    super::player_pointer(x, y);
}

#[no_mangle]
pub extern "C" fn frost_finger(id: f64, x: f64, y: f64, down: c_int) {
    super::player_finger(id, x, y, down);
}

#[no_mangle]
pub extern "C" fn frost_pad(
    index: c_int,
    buttons: c_int,
    left_x: f64,
    left_y: f64,
    right_x: f64,
    right_y: f64,
) {
    super::player_pad(index, buttons, left_x, left_y, right_x, right_y);
}

#[no_mangle]
pub extern "C" fn frost_wheel(across: f64, away: f64) {
    super::player_wheel(across, away);
}

#[no_mangle]
pub extern "C" fn frost_motion(right: f64, down: f64) {
    super::player_motion(right, down);
}

#[no_mangle]
pub extern "C" fn frost_captured(locked: c_int) {
    super::player_captured(locked);
}

#[no_mangle]
pub extern "C" fn frost_resize(width: c_int, height: c_int) {
    super::player_resize(width, height);
}
