//! Pixel-perfect mode (`[window] pixel = true`) in a browser: `fixtures/pixel` drawn at
//! three canvas sizes, each a whole number of pixels to the frame's own, is the native
//! picture byte for byte in both web builds, with a turned coin, a crate scaled by 1.5 and
//! a figure and camera moved by thirds of a frame pixel, and a porthole, a mask of a turned
//! and scaled picture whose cut steps at the frame's pixels; and in the world every frame
//! pixel is one colour, natively and in both, so nothing lies between the frame's pixels.

use std::fs;
use std::time::Duration;

use super::browser::*;

/// The fixture's frame, and its band at the top where `Screen` things are drawn at the
/// canvas's own pixels.
const FRAME: (u32, u32) = (160, 90);
const BAND: u32 = 10;

/// Where the frame is in a picture `size` pixels: its corner from the top left, and how
/// many pixels a frame pixel is (as `frost_render`'s `fit.rs` puts it).
fn placed((width, height): (u32, u32)) -> (u32, u32, u32) {
    let by = (width / FRAME.0).min(height / FRAME.1);
    let left = (width - by * FRAME.0) / 2;
    let below = (height - by * FRAME.1) / 2;
    (left, height - below - by * FRAME.1, by)
}

/// The pixels of the frame in a picture of `size`, row by row.
fn frame(picture: &[u8], size: (u32, u32)) -> Vec<u8> {
    let (left, top, by) = placed(size);
    let rows = (top..top + by * FRAME.1).flat_map(|y| (left..left + by * FRAME.0).map(move |x| (y, x)));
    rows.flat_map(|(y, x)| {
        let at = ((y * size.0 + x) * 3) as usize;
        picture[at..at + 3].to_vec()
    })
    .collect()
}

/// How many frame pixels of the world (below the band) are not one colour.
fn mixed(picture: &[u8], size: (u32, u32)) -> usize {
    let (left, top, by) = placed(size);
    let pixel = |x: u32, y: u32| {
        let at = ((y * size.0 + x) * 3) as usize;
        &picture[at..at + 3]
    };
    let cells = (BAND..FRAME.1).flat_map(|row| (0..FRAME.0).map(move |column| (row, column)));
    cells
        .filter(|(row, column)| {
            let (x, y) = (left + column * by, top + row * by);
            let first = pixel(x, y);
            (0..by).any(|dy| (0..by).any(|dx| pixel(x + dx, y + dy) != first))
        })
        .count()
}

#[test]
fn a_pixel_perfect_world_is_the_native_picture_at_three_sizes_in_both_web_builds() {
    let name = "a_pixel_perfect_world_is_the_native_picture_at_three_sizes_in_both_web_builds";
    if !web_allowed(name) {
        return;
    }
    let folder = scratch("web_pixel");
    let game = fixture("pixel").join("game.toml");
    let out = folder.join("site");
    let export =
        frost().args(["export", "web", "--recording"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let (port, reports) = serve(out);
    let mut past = Vec::new();
    for size in [(640, 360), (500, 300), (1000, 700)] {
        let shot = folder.join(format!("native-{}x{}.png", size.0, size.1));
        let run = frost()
            .args([
                "run",
                "--headless",
                "--steps",
                "90",
                "--size",
                &format!("{}x{}", size.0, size.1),
                "--shot",
            ])
            .arg(&shot)
            .arg(&game)
            .output()
            .unwrap();
        assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
        let printed = String::from_utf8(run.stdout).unwrap();
        let checksum = printed.lines().find_map(|line| line.strip_prefix("world checksum: ")).unwrap();
        let (width, height, native) = rgb(&fs::read(&shot).unwrap());
        assert_eq!((width, height), size);
        assert_eq!(
            mixed(&native, size),
            0,
            "natively at {size:?}, a frame pixel of the world is two colours"
        );
        for backend in ["gl", "gpu"] {
            let url = format!(
                "http://127.0.0.1:{port}/?backend={backend}&size={}x{}&hold=90&report=/report",
                size.0, size.1
            );
            let _browser = Browser::open(&url, folder.join(format!("chrome-{backend}-{}", size.0)));
            let report = reports
                .recv_timeout(Duration::from_secs(60))
                .unwrap_or_else(|_| panic!("the {backend} page never reported a picture"));
            let holding = format!("frost_player: holding at step 90 checksum {checksum}");
            assert!(report.lines.lines().any(|line| line == holding), "{backend} printed:\n{}", report.lines);
            fs::write(folder.join(format!("web-{backend}-{}x{}.png", size.0, size.1)), &report.png).unwrap();
            let (web_width, web_height, web) = rgb(&report.png);
            assert_eq!((web_width, web_height), size, "{backend}");
            let (ours, theirs) = (frame(&native, size), frame(&web, size));
            let differing = ours.chunks(3).zip(theirs.chunks(3)).filter(|(a, b)| a != b).count();
            println!("pixel {backend} {size:?}: {differing} pixels of the frame differ from native");
            if differing != 0 {
                past.push(format!("{backend} at {size:?}: {differing} pixels of the frame differ"));
            }
            if mixed(&web, size) != 0 {
                past.push(format!("{backend} at {size:?}: a frame pixel of the world is two colours"));
            }
            // The page's bars are the background, 0x1d2030.
            let (left, top, by) = placed(size);
            let bar = |x: u32, y: u32| web[((y * size.0 + x) * 3) as usize..][..3] == [0x1d, 0x20, 0x30];
            let edges = [(0, 0), (size.0 - 1, size.1 - 1), (left.saturating_sub(1), top + by)];
            if (left > 0 || top > 0) && !edges.iter().all(|(x, y)| bar(*x, *y)) {
                past.push(format!("{backend} at {size:?}: a bar is not the background"));
            }
        }
    }
    assert!(past.is_empty(), "{}", past.join("; "));
}
