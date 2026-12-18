//! A 3D game's first picture in a page: the pipelines that picture draws with are built
//! when it is drawn, and the picture is shown when they are; the rest of what the game can
//! draw with is built after it. Before, every pipeline was built first, one
//! after another, and the browser froze for as long. The game's clock starts at the
//! first picture: it is of step 0. In both web builds, with no splash. And the page makes
//! no WebGL2 context but the player's: one made only to ask the longest side a picture may
//! have cost a first visit a second.

use super::browser::*;
use std::time::{Duration, Instant};

#[test]
fn a_3d_page_shows_its_first_picture_before_every_pipeline_is_built_in_both_web_builds() {
    if !web_allowed("a_3d_page_shows_its_first_picture_before_every_pipeline_is_built_in_both_web_builds") {
        return;
    }
    let folder = scratch("web_first");
    let out = folder.join("site");
    let game = fixture("embers").join("game.toml");
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    // Every context the page asks of a canvas, said on the console: `context canvas webgl2`.
    let page = fs::read_to_string(out.join("index.html")).unwrap();
    let said = "<meta charset=\"utf-8\"><script>(function () { var ask = HTMLCanvasElement.prototype.getContext; \
                HTMLCanvasElement.prototype.getContext = function (kind) { \
                console.log('context ' + (this.id || 'another') + ' ' + kind); return ask.apply(this, arguments); }; })();</script>";
    assert!(page.contains("<meta charset=\"utf-8\">"), "the page's head is as this test knows it");
    fs::write(out.join("index.html"), page.replacen("<meta charset=\"utf-8\">", said, 1)).unwrap();
    let (port, _reports) = serve(out.clone());
    for backend in ["gl", "gpu"] {
        let url = format!("http://127.0.0.1:{port}/?backend={backend}&splash=0");
        let mut browser = Browser::open(&url, folder.join(format!("chrome-{backend}")));
        let lines = browser.console();
        let mut seen = Vec::new();
        let mut wait = |start: &str| -> String {
            let until = Instant::now() + Duration::from_secs(60);
            while let Some(left) = until.checked_duration_since(Instant::now()) {
                match lines.recv_timeout(left) {
                    Ok(line) if line.starts_with(start) => return line,
                    Ok(line) => seen.push(line),
                    Err(_) => break,
                }
            }
            panic!("{backend}: `{start}` never came; the page said:\n{}", seen.join("\n"))
        };
        let first = wait("frost_player: first picture at step ");
        assert!(first.starts_with("frost_player: first picture at step 0 "), "{backend}: {first}");
        // `N of M pipelines built for it in the S s since the window opened`.
        let built = wait("frost_player: ");
        let words: Vec<&str> = built.split_whitespace().collect();
        let (made, asked) = match words[..] {
            [_, made, "of", asked, "pipelines", "built", ..] => {
                (made.parse::<usize>().unwrap(), asked.parse::<usize>().unwrap())
            }
            _ => panic!("{backend}: {built}"),
        };
        assert!(0 < made && made < asked, "{backend}: the picture waited for every pipeline: {built}");
        assert!(seen.iter().any(|line| line.starts_with("context canvas")), "{backend}: {}", seen.join("\n"));
        assert!(
            !seen.iter().any(|line| line.starts_with("context another")),
            "{backend}: a context of another canvas was made:\n{}",
            seen.join("\n")
        );
    }
}
