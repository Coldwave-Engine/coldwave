//! What a player's own hands do is seen at once, in a page, in a relay's room, though the input
//! is given eight steps ahead: a head that turns (`MouseLook`, `fixtures/mouselook`) and a shot's
//! flash (`AtOnce`, `fixtures/atonce`). The page's own canvas is looked at after every frame: the
//! mouse is moved once, or a key pressed. Without the component each waits all of its steps.
//! `FROST_WEB_TESTS=1 cargo test -p frost_cli --features relay --test web looked`.

use super::browser::*;
use super::page::Driven;
use super::relay::{confirmed, done, relay_behind, Relay};

/// After each of sixty frames, how far the picture is from the one before `HANDS`, which is done
/// just after the first: the mean of its small copy's differences.
const WATCHED: &str = r#"
const canvas = document.querySelector("canvas");
const small = Object.assign(document.createElement("canvas"), { width: 64, height: 36 });
const pen = small.getContext("2d", { willReadFrequently: true });
const picture = () => { pen.drawImage(canvas, 0, 0, 64, 36); return pen.getImageData(0, 0, 64, 36).data; };
return new Promise(done => {
  let before = null; const far = [];
  const watch = () => {
    const now = picture();
    if (before === null) {
      before = now;
      HANDS
    }
    let sum = 0;
    for (let n = 0; n < now.length; n++) sum += Math.abs(now[n] - before[n]);
    far.push(sum / now.length);
    far.length < 60 ? requestAnimationFrame(watch) : done(far);
  };
  requestAnimationFrame(watch);
});
"#;

/// A fixture in a room of its own, eight steps ahead: its files as `change` leaves them, played
/// in a page until the room is well under way, and what is seen of `hands`.
fn watched(
    folder: &Path,
    relay: &Relay,
    name: &str,
    script: &str,
    hands: &str,
    change: impl Fn(&str) -> String,
) -> Vec<f64> {
    let from = fixture(name.split('-').next().unwrap());
    let project = folder.join(name);
    fs::create_dir_all(&project).unwrap();
    for file in fs::read_dir(&from).unwrap().map(|file| file.unwrap().path()).filter(|file| file.is_file()) {
        let to = project.join(file.file_name().unwrap());
        match fs::read_to_string(&file) {
            Ok(text) => fs::write(&to, change(&text)).unwrap(),
            Err(_) => drop(fs::copy(&file, &to).unwrap()),
        }
    }
    let hosts = "\nfunction on_scene()\n    if net.state().phase == \"alone\" then\n        net.host()\n    end\nend\n";
    let text = fs::read_to_string(project.join(script)).unwrap();
    fs::write(project.join(script), text + hosts).unwrap();
    let game = project.join("game.toml");
    let net = format!(
        "[net]\nbegin_with = 1\nrelay = \"ws://127.0.0.1:{}\"\nrelay_key = \"{}\"\ndelay = 8",
        relay.port, relay.public
    );
    let text = fs::read_to_string(&game).unwrap();
    let delay = text.split("[net]\n").nth(1).and_then(|net| net.lines().next()).unwrap();
    let text = text.replace(&format!("[net]\n{delay}"), &net);
    fs::write(&game, text.replace("com.example.", &format!("com.example.{name}-"))).unwrap();
    let site = folder.join(format!("site-{name}"));
    done(frost().env("FROST_NET_TEST", "1").args(["export", "web"]).arg(&game).arg("--out").arg(&site));
    let (served, _reports) = serve(site);
    let mut page = Driven::open(served, "gpu", "640x360", folder.join(format!("chrome-{name}")));
    let began = Instant::now();
    while confirmed(&mut page).last().is_none_or(|(step, _)| *step < 120) {
        assert!(began.elapsed() < Duration::from_secs(40), "no seat: {:?}", page.said());
        std::thread::sleep(Duration::from_millis(50));
    }
    let far = page.run(&WATCHED.replace("HANDS", hands));
    let far: Vec<f64> = far.as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect();
    println!("{name}: {far:.2?}");
    far
}

#[test]
fn a_look_turns_the_picture_at_once_though_its_step_waits() {
    if !web_allowed("a_look_turns_the_picture_at_once_though_its_step_waits") {
        return;
    }
    let folder = scratch("web_looked");
    let relay = relay_behind(&folder, "open", Duration::from_millis(40));
    let moved = r#"canvas.dispatchEvent(new PointerEvent("pointermove", { pointerType: "mouse", movementX: 60, bubbles: true }));"#;
    let turned = [true, false].map(|with| {
        let off = |text: &str| {
            let text = text.replace("MouseLook = { right", "MouseLook = { on = false, right");
            text.replace("\"on\", not back", "\"on\", false")
        };
        let change = |text: &str| if with { text.to_owned() } else { off(text) };
        let far = watched(&folder, &relay, &format!("mouselook-{with}"), "walk.luau", moved, change);
        let last = far[59];
        assert!(last > 1.0, "the picture turned");
        let first = far.iter().position(|far| *far > last / 2.0).unwrap();
        println!("MouseLook {with}: turned {first} frames after the mouse moved, {:.1}", far[first]);
        assert!(far[first..].iter().all(|far| (far - last).abs() < last / 50.0), "once, to where it stays");
        first
    });
    assert!(turned[0] <= 3 && turned[1] >= turned[0] + 7, "{turned:?} frames");
}

#[test]
fn an_own_shot_is_seen_with_the_press_and_once_though_its_step_waits() {
    if !web_allowed("an_own_shot_is_seen_with_the_press_and_once_though_its_step_waits") {
        return;
    }
    let folder = scratch("web_at_once");
    let relay = relay_behind(&folder, "open", Duration::from_millis(40));
    let pressed =
        r#"canvas.dispatchEvent(new KeyboardEvent("keydown", { code: "Space", key: " ", bubbles: true }));"#;
    let lit = [true, false].map(|with| {
        let change = |text: &str| match with {
            true => text.to_owned(),
            false => text.replace("\"ready\", rest == 0", "\"ready\", false"),
        };
        let far = watched(&folder, &relay, &format!("atonce-{with}"), "shoot.luau", pressed, change);
        let most = far.iter().copied().fold(0.0, f64::max);
        assert!(most > 0.02, "a flash was seen");
        let shown: Vec<usize> = (0..60).filter(|at| far[*at] > most / 2.0).collect();
        println!("AtOnce {with}: lit in the frames {shown:?} after the press");
        assert!(shown.len() <= 5 && shown[shown.len() - 1] - shown[0] < 5, "one flash: {shown:?}");
        shown[0]
    });
    assert!(lit[0] <= 3 && lit[1] >= lit[0] + 7, "{lit:?} frames");
}
