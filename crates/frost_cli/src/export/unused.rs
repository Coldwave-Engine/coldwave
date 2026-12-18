//! What the WebGL2 player is built with and no browser reads: `wasm-bindgen`'s notes for its
//! own command-line tool (`__wasm_bindgen_unstable`, half a megabyte, 0.1 MB with gzip),
//! which `glow`, the GL that `wgpu` draws with, brings on every `wasm32` target. That tool is
//! not run for an Emscripten build, and nothing in the page asks a module for a custom
//! section, so the export leaves them out of the file it writes.

/// The custom sections the export leaves out: each whose name starts so.
const LEFT_OUT: &str = "__wasm_bindgen";

/// `module` with every custom section whose name starts with [`LEFT_OUT`] left out, or as
/// it is when it is not a module this reads to its end.
pub(super) fn left_out(module: Vec<u8>) -> Vec<u8> {
    const HEAD: usize = 8;
    if module.len() < HEAD || &module[..4] != b"\0asm" {
        return module;
    }
    let mut kept = module[..HEAD].to_vec();
    let mut at = HEAD;
    while at < module.len() {
        let id = module[at];
        let Some((size, after)) = number(&module, at + 1) else { return module };
        let Some(end) = after.checked_add(size).filter(|end| *end <= module.len()) else { return module };
        let named = id == 0
            && number(&module, after).is_some_and(|(length, name)| {
                module.get(name..name + length).is_some_and(|name| name.starts_with(LEFT_OUT.as_bytes()))
            });
        if !named {
            kept.extend_from_slice(&module[at..end]);
        }
        at = end;
    }
    kept
}

/// An unsigned LEB128 number at `at`, and where what follows it starts.
fn number(bytes: &[u8], mut at: usize) -> Option<(usize, usize)> {
    let mut value = 0usize;
    for shift in (0..35).step_by(7) {
        let byte = *bytes.get(at)?;
        at += 1;
        value |= usize::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some((value, at));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A section: its id, its size and its bytes.
    fn section(id: u8, bytes: &[u8]) -> Vec<u8> {
        let mut section = vec![id, bytes.len() as u8];
        section.extend_from_slice(bytes);
        section
    }

    fn custom(name: &str, rest: &[u8]) -> Vec<u8> {
        let mut bytes = vec![name.len() as u8];
        bytes.extend_from_slice(name.as_bytes());
        bytes.extend_from_slice(rest);
        section(0, &bytes)
    }

    #[test]
    fn only_wasm_bindgens_notes_are_left_out_and_anything_else_is_kept_byte_for_byte() {
        let head = b"\0asm\x01\0\0\0".to_vec();
        let typed = section(1, &[1, 0x60, 0, 0]);
        let named = custom("name", &[1, 2, 3]);
        let module = [
            head.clone(),
            typed.clone(),
            custom("__wasm_bindgen_unstable", &[9; 40]),
            named.clone(),
            custom("__wasm_bindgen_emscripten_marker", &[]),
        ]
        .concat();
        assert_eq!(left_out(module), [head.clone(), typed.clone(), named.clone()].concat());
        // Nothing to leave out, or not a module read to its end: as it is.
        let plain = [head.clone(), typed, named].concat();
        assert_eq!(left_out(plain.clone()), plain);
        let cut = [head, vec![0, 50, 1]].concat();
        assert_eq!(left_out(cut.clone()), cut);
        assert_eq!(left_out(b"not a module".to_vec()), b"not a module".to_vec());
    }
}
