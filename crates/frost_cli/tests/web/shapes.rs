//! One room, four pages of other shapes: a page's 1161x720, a phone's 844x390, a tablet's
//! 1024x768 and a desktop's 1280x720. The game fills them all, and its interface is drawn at
//! each one's own edges, yet all come to one checksum, and a tap on a player's button is
//! that button's in every world.
//! `FROST_WEB_TESTS=1 cargo test -p frost_cli --features relay --test web shapes`.

use super::browser::*;
use super::page::Driven;
use super::relay::{confirmed, done, relay};

const SCREENS: [(u32, u32); 4] = [(1161, 720), (844, 390), (1024, 768), (1280, 720)];

const PROJECT: &str = r#"
id = "com.example.shapes"
scene = "scene.toml"
scripts = ["step.luau"]
[components]
Runner = { player = 0, taps = 0, wide = 0.0 }
[input]
actions = ["x", "y", "press"]
players = 4
pointer = { x = "x", y = "y" }
[input.keys]
press = "MouseLeft"
[ui]
press = "press"
[window]
size = [1280, 720]
fit = "fill"
[net]
begin_with = 1
"#;

/// Each player's button is at the frame's right edge; what the frame says of its size is in
/// the world too.
const STEP: &str = r#"
function on_scene()
    local room = net.state()
    if room.phase == "alone" then net.join(room.invited) end
end
function step()
    local taps = ""
    for _, one in each("Runner") do
        local player = get(one, "Runner", "player")
        set(one, "Runner", "wide", (frame.size()))
        for _ in events("tap_" .. player) do
            set(one, "Runner", "taps", get(one, "Runner", "taps") + 1)
        end
        taps ..= " " .. get(one, "Runner", "taps")
    end
    if taps ~= state.taps then
        state.taps = taps
        print("taps" .. taps)
    end
end
"#;

/// The seats the relay gave, by what its log says.
fn seated(folder: &Path) -> usize {
    fs::read_to_string(folder.join("relay.txt")).unwrap().matches("\"event\":\"seated\"").count()
}

#[test]
fn four_pages_of_other_shapes_play_one_room_and_a_tap_is_one_button_s_in_all() {
    if !web_allowed("four_pages_of_other_shapes_play_one_room_and_a_tap_is_one_button_s_in_all") {
        return;
    }
    let folder = scratch("web_shapes");
    let relay = relay(&folder, "open");
    let project = folder.join("game");
    fs::create_dir_all(&project).unwrap();
    let scene: String = (0..4)
        .map(|n| {
            format!(
                "[runner_{n}]\nRunner = {{ player = {n} }}\n[button_{n}]\nTransform = {{}}\n\
                 Node = {{ w = 120, h = 80 }}\nRect = {{ color = 0xf2a53b }}\n\
                 Button = {{ event = \"tap_{n}\" }}\nFor = {{ player = {n} }}\nScreen = {{}}\n\
                 Anchor = {{ x = 1, y = 0, dx = -40, dy = {} }}\n",
                60 + 120 * n
            )
        })
        .collect();
    let game = project.join("game.toml");
    let net = format!("relay = \"ws://127.0.0.1:{}\"\nrelay_key = \"{}\"\n", relay.port, relay.public);
    fs::write(&game, format!("{PROJECT}{net}")).unwrap();
    fs::write(project.join("scene.toml"), scene).unwrap();
    fs::write(project.join("step.luau"), STEP).unwrap();
    let site = folder.join("site");
    done(frost().env("FROST_NET_TEST", "1").args(["export", "web"]).arg(&game).arg("--out").arg(&site));
    let (served, _reports) = serve(site);

    let began = Instant::now();
    let mut pages: Vec<Driven> = Vec::new();
    for (n, (width, height)) in SCREENS.into_iter().enumerate() {
        let backend = if n % 2 == 0 { "gpu" } else { "gl" };
        pages.push(Driven::open(
            served,
            backend,
            &format!("{width}x{height}"),
            folder.join(format!("chrome-{n}")),
        ));
        while seated(&folder) <= n {
            let said = pages[n].said();
            assert!(began.elapsed() < Duration::from_secs(60), "page {n} has no seat: {said:?}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    let mut taps = [0; 4];
    for (n, (width, height)) in SCREENS.into_iter().enumerate() {
        // The frame is as large as fits, its button at the canvas's own right and bottom.
        let (width, height) = (f64::from(width), f64::from(height));
        let scale = (width / 1280.0).min(height / 720.0);
        let page = pages[n].run(
            "var box = document.querySelector('canvas').getBoundingClientRect();
             return [box.left, box.top, innerWidth, innerHeight];",
        );
        let [left, top, across, down] = [0, 1, 2, 3].map(|n| page[n].as_f64().unwrap());
        let x = left + width - 100.0 * scale;
        let y = top + height - (100.0 + 120.0 * n as f64) * scale;
        let drawn = pages[n].middle_of(0xf2a53b).expect("its button is drawn");
        let drawn = (drawn.0 * across, drawn.1 * down);
        let near = (drawn.0 - x).abs().max((drawn.1 - y).abs()) < 2.0;
        assert!(near, "page {n} draws it at {drawn:?} and not {x}, {y}");
        if n == 1 || n == 2 {
            pages[n].tap(x, y);
        } else {
            pages[n].click(x, y);
        }
        taps[n] = 1;
        let told = format!("taps {} {} {} {}", taps[0], taps[1], taps[2], taps[3]);
        for (at, page) in pages.iter_mut().enumerate() {
            let tapped = Instant::now();
            while !page.said().contains(&told) {
                let said = page.said();
                assert!(tapped.elapsed() < Duration::from_secs(10), "{told}, page {at}: {said:?}");
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }

    std::thread::sleep(Duration::from_secs(3));
    let sums: Vec<_> = pages.iter_mut().map(confirmed).collect();
    for (at, page) in sums.iter().enumerate().skip(1) {
        let mut compared = 0;
        for (step, sum) in page {
            if let Some((_, first)) = sums[0].iter().find(|(other, _)| other == step) {
                assert_eq!(sum, first, "pages 0 and {at} at step {step}");
                compared += 1;
            }
        }
        println!("pages 0 and {at}: {compared} checksums the same");
        assert!(compared > 2, "page {at}: {page:?} beside {:?}", sums[0]);
    }
}
