//! Calls nested too deep: counted by the module itself, the same on every route.
//!
//! A method that calls itself with no end it reaches would run off the stack. The module
//! counts how deep its calls are nested in a global of its own ([`GLOBAL`]) and stops the
//! step past [`DEEPEST`](crate::fusion::DEEPEST), the line marked
//! [`DEEP`](crate::fusion::DEEP); the player says so (`fusion_host.rs`). So a page's
//! engine and the machine code stop at the same depth, where before the machine code
//! stopped at wasm2c's count and a page at whatever its engine's stack held. And the
//! machine code no longer pays wasm2c's count, which is a thread-local, a call through the
//! system's thread-local lookup on entering and leaving every function.
//!
//! **Not every function counts.** All of the program is here and every call is a call by
//! name, so how far each function can lead is known: a function that calls nothing leads
//! nowhere, and one that calls only functions leading at most `n` deeper leads at most
//! `n + 1`. A function leading at most [`NEAR`] deeper is not counted; every other one,
//! and every one on a loop of calls (which can lead anywhere), is. A function that is not
//! counted can only call functions that are not counted, so such frames are only ever at
//! the top of the stack: past the counted [`DEEPEST`], at most [`NEAR`] more.
//!
//! Every way in sets the count to 0, so a step that stopped leaves nothing behind it.
use std::collections::{HashMap, HashSet};

use super::Writer;
use crate::fusion::tree::Module;

/// The module's global that holds how deep the calls are, after the line (0), the arena's
/// two (1, 2) and the statics area's two (3, 4), which a module that counts always has.
pub(super) const GLOBAL: u8 = 5;
/// How much deeper a function may lead and not be counted itself.
const NEAR: u32 = 4;

/// The functions whose every call is counted.
pub(super) fn counted(module: &Module) -> HashSet<String> {
    let calls: HashMap<&str, Vec<String>> = module
        .functions
        .iter()
        .map(|function| (function.name.as_str(), crate::fusion::fold::calls(function)))
        .collect();
    let mut leads: HashMap<&str, Option<u32>> = HashMap::new();
    module
        .functions
        .iter()
        .filter(|function| lead(&function.name, &calls, &mut leads) > NEAR)
        .map(|function| function.name.clone())
        .collect()
}

/// How far a function can lead: `None` in `leads` while it is being looked at, so meeting
/// it again is a loop of calls, which can lead anywhere. A function that can come to call
/// one on a loop is on that loop, so only such functions are given that.
fn lead<'a>(
    name: &'a str,
    calls: &'a HashMap<&str, Vec<String>>,
    leads: &mut HashMap<&'a str, Option<u32>>,
) -> u32 {
    match leads.get(name) {
        Some(Some(known)) => return *known,
        Some(None) => return u32::MAX,
        None => {}
    }
    leads.insert(name, None);
    let mut most = 0;
    for called in calls.get(name).into_iter().flatten() {
        if let Some((called, _)) = calls.get_key_value(called.as_str()) {
            most = most.max(lead(called, calls, leads).saturating_add(1));
        }
    }
    leads.insert(name, Some(most));
    most
}

impl Writer<'_> {
    /// On entering a counted function: one deeper, and the step stops past the deepest.
    pub(super) fn deeper(&mut self) {
        self.code.extend_from_slice(&[0x23, GLOBAL, 0x41, 0x01, 0x6A, 0x24, GLOBAL, 0x23, GLOBAL]);
        self.whole(crate::fusion::DEEPEST as i32);
        self.op(0x4B);
        self.open(0x04, crate::fusion::wasm::EMPTY);
        self.whole(crate::fusion::DEEP as i32);
        self.code.extend_from_slice(&[0x24, 0x00, 0x00]);
        self.close();
    }

    /// On leaving one, by a `return` or its end.
    pub(super) fn shallower(&mut self) {
        if self.counted {
            self.code.extend_from_slice(&[0x23, GLOBAL, 0x41, 0x01, 0x6B, 0x24, GLOBAL]);
        }
    }
}

/// At every way in: no call is nested yet.
pub(super) fn begin(code: &mut Vec<u8>) {
    code.extend_from_slice(&[0x41, 0x00, 0x24, GLOBAL]);
}
