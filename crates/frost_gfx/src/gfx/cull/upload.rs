//! Persistent CPU witness for cull input pages. Coalesce adjacent dirty pages into
//! one queue write; unchanged frames upload nothing and camera-only frames one page.
#[derive(Debug, Default)]
pub(super) struct Upload {
    bytes: Vec<u8>,
}
const PAGE: usize = 4096;
impl Upload {
    pub(super) fn write(&mut self, bytes: &[u8], replaced: bool, mut write: impl FnMut(u64, &[u8])) -> u64 {
        let mut uploaded = 0;
        let mut start = None;
        for at in (0..bytes.len()).step_by(PAGE) {
            let end = (at + PAGE).min(bytes.len());
            let dirty = replaced || self.bytes.get(at..end) != Some(&bytes[at..end]);
            if dirty {
                start.get_or_insert(at);
            } else if let Some(first) = start.take() {
                write(first as u64, &bytes[first..at]);
                uploaded += (at - first) as u64;
            }
        }
        if let Some(first) = start {
            write(first as u64, &bytes[first..]);
            uploaded += (bytes.len() - first) as u64;
        }
        if uploaded > 0 {
            self.bytes.clear();
            self.bytes.extend_from_slice(bytes);
        } else {
            self.bytes.truncate(bytes.len());
        }
        uploaded
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unchanged_camera_sparse_shrink_and_reallocated_inputs_keep_every_byte() {
        let mut upload = Upload::default();
        let mut bytes = vec![0u8; PAGE * 4];
        let mut gpu = vec![0u8; bytes.len()];
        for step in 0..7 {
            let replaced = step == 0 || step == 6;
            match step {
                2 => bytes[0] = 1,
                3 => bytes[PAGE * 2] = 2,
                4 => bytes.truncate(PAGE * 2),
                5 => bytes.resize(PAGE * 4, 3),
                6 => gpu.fill(99),
                _ => {}
            }
            let n = upload.write(&bytes, replaced, |at, part| {
                gpu[at as usize..at as usize + part.len()].copy_from_slice(part);
            });
            assert_eq!(&gpu[..bytes.len()], bytes, "step {step}");
            assert_eq!(n, [PAGE * 4, 0, PAGE, PAGE, 0, PAGE * 2, PAGE * 4][step] as u64);
        }
    }
}
