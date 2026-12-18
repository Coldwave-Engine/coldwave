//! A version 3-L QR in byte mode, for a short local URL (at most 53 bytes).
//! One Reed–Solomon block, mask 0, and a four-module quiet zone.
const N: usize = 29;

fn multiply(mut x: u8, mut y: u8) -> u8 {
    let mut result = 0;
    while y != 0 {
        if y & 1 != 0 {
            result ^= x;
        }
        x = (x << 1) ^ if x & 128 != 0 { 0x1d } else { 0 };
        y >>= 1;
    }
    result
}

fn codewords(text: &str) -> Vec<u8> {
    let mut bits = Vec::new();
    let mut push = |value: usize, count| {
        bits.extend((0..count).rev().map(|i| (value >> i) & 1 != 0));
    };
    push(4, 4);
    push(text.len(), 8);
    for byte in text.bytes() {
        push(byte as usize, 8);
    }
    push(0, 4);
    while bits.len() % 8 != 0 {
        bits.push(false);
    }
    let mut bytes: Vec<u8> =
        bits.chunks(8).map(|bits| bits.iter().fold(0, |a, b| (a << 1) | u8::from(*b))).collect();
    while bytes.len() < 55 {
        bytes.push(if (bytes.len() - (text.len() + 2)).is_multiple_of(2) { 0xec } else { 0x11 });
    }
    let mut divisor = [0u8; 15];
    divisor[14] = 1;
    let mut root = 1;
    for _ in 0..15 {
        for i in 0..15 {
            divisor[i] = multiply(divisor[i], root);
            if i + 1 < 15 {
                divisor[i] ^= divisor[i + 1];
            }
        }
        root = multiply(root, 2);
    }
    let mut remainder = [0u8; 15];
    for byte in &bytes {
        let factor = byte ^ remainder[0];
        remainder.rotate_left(1);
        remainder[14] = 0;
        for (r, d) in remainder.iter_mut().zip(divisor) {
            *r ^= multiply(d, factor);
        }
    }
    bytes.extend(remainder);
    bytes
}

fn matrix(text: &str) -> [[bool; N]; N] {
    let (mut cells, mut fixed) = ([[false; N]; N], [[false; N]; N]);
    let mut set = |x: usize, y: usize, black| {
        cells[y][x] = black;
        fixed[y][x] = true;
    };
    for i in 0..N {
        set(6, i, i % 2 == 0);
        set(i, 6, i % 2 == 0);
    }
    for (cx, cy) in [(3i32, 3i32), (25, 3), (3, 25)] {
        for dy in -4i32..=4 {
            for dx in -4i32..=4 {
                let (x, y) = (cx + dx, cy + dy);
                if (0..N as i32).contains(&x) && (0..N as i32).contains(&y) {
                    let distance = dx.abs().max(dy.abs());
                    set(x as usize, y as usize, distance != 2 && distance != 4);
                }
            }
        }
    }
    for dy in -2i32..=2 {
        for dx in -2i32..=2 {
            set((22 + dx) as usize, (22 + dy) as usize, dx.abs().max(dy.abs()) != 1);
        }
    }
    let bit = |i| (0x77c4u16 >> i) & 1 != 0; // L, mask 0, BCH encoded and masked.
    for i in 0..6 {
        set(8, i, bit(i));
    }
    set(8, 7, bit(6));
    set(8, 8, bit(7));
    set(7, 8, bit(8));
    for i in 9..15 {
        set(14 - i, 8, bit(i));
    }
    for i in 0..8 {
        set(N - 1 - i, 8, bit(i));
    }
    for i in 8..15 {
        set(8, N - 15 + i, bit(i));
    }
    set(8, N - 8, true);
    let bytes = codewords(text);
    let mut at = 0;
    let mut right = N - 1;
    loop {
        if right == 6 {
            right = 5;
        }
        for vertical in 0..N {
            let y = if (right + 1) & 2 == 0 { N - 1 - vertical } else { vertical };
            for x in [right, right - 1] {
                if fixed[y][x] {
                    continue;
                }
                let value = at < bytes.len() * 8 && (bytes[at / 8] >> (7 - at % 8)) & 1 != 0;
                cells[y][x] = value ^ ((x + y) % 2 == 0);
                at += 1;
            }
        }
        if right < 2 {
            break;
        }
        right -= 2;
    }
    cells
}

pub(super) fn terminal(text: &str) -> Option<String> {
    if text.len() > 53 {
        return None;
    }
    let cells = matrix(text);
    let mut out = String::new();
    for y in -4i32..N as i32 + 4 {
        for x in -4i32..N as i32 + 4 {
            let black = x >= 0 && y >= 0 && x < N as i32 && y < N as i32 && cells[y as usize][x as usize];
            // Explicit light background, independent of the terminal theme.
            out.push_str(if black { "\x1b[40m  " } else { "\x1b[47m  " });
        }
        out.push_str("\x1b[0m\n");
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn qr_has_one_block_and_refuses_an_overlong_url() {
        assert_eq!(codewords("http://192.168.1.2:12345/").len(), 70);
        assert!(terminal(&"x".repeat(54)).is_none());
        let cells = matrix("http://192.168.1.2:12345/");
        assert!(cells[0][0] && cells[3][3] && cells[22][22]);
        assert!(!cells[1][1] && !cells[21][21]);
    }
}
