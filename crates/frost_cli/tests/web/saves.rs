//! Save recordings and browser storage, on both web backends.

use super::*;

/// Saves are input: a held step starts from the saves the recording declares on every
/// backend, so the fixture's board and its picture are the same natively and in both web
/// builds, whatever the browser has stored.
#[test]
fn a_recording_that_starts_from_saves_ends_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("a_recording_that_starts_from_saves_ends_the_same_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("saves", 40, (320, 180), &["game/tally.luau"]);
}

/// What a game saves in a browser is there when the page is loaded again: the page
/// keeps each slot in `localStorage` under the game's id and hands the slots over before
/// the game starts. One browser loads the game three times in a frame of a page that
/// reloads it, with another game's save and a key of the site's own beside it.
///
/// Then the same game in a browser that keeps nothing, twice over: one that refuses
/// the page its storage altogether (what blocking a site's data does, and some private
/// windows), and one whose storage is full. The game plays, holds what it saved while
/// the page is open, and says once that nothing is kept, not once a write.
#[test]
fn a_web_game_finds_its_saves_again_after_a_reload_and_no_other_game_s() {
    if !web_allowed("a_web_game_finds_its_saves_again_after_a_reload_and_no_other_game_s") {
        return;
    }
    let folder = scratch("web_saves");
    let (project, out) = (folder.join("kept"), folder.join("site"));
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("game.toml"), "scene = \"s.toml\"\nscripts = [\"k.luau\"]\nid = \"web.kept\"\n")
        .unwrap();
    fs::write(project.join("s.toml"), "").unwrap();
    // Every kind of value goes through the browser's storage and comes back.
    let script = r#"
function on_scene()
    local kept = save.get("profile") or { launches = 0, trail = {} }
    kept.launches += 1
    table.insert(kept.trail, { at = kept.launches / 4, word = "caf\u{e9} \"q\"", on = kept.launches % 2 == 1 })
    save.set("profile", kept)
    local last = kept.trail[#kept.trail]
    -- No quote in the line: the test reads it out of Chrome's log, which quotes it.
    print("launch " .. kept.launches .. " trail " .. #kept.trail .. " at " .. last.at .. " word " .. #last.word
        .. " " .. tostring(kept.trail[1].on) .. " slots " .. table.concat(save.slots(), ","))
    -- The third launch fills every slot a game may have, each near the most it may hold.
    if kept.launches == 3 then
        for slot = 1, 31 do
            save.set("fill-" .. slot, { text = string.rep("x", 65000) })
        end
    end
end
-- A game that saves in every step, for five steps, and then says what it holds.
local steps = 0
function step(dt)
    steps += 1
    local kept = save.get("profile")
    if steps <= 5 then
        kept.steps = steps
        save.set("profile", kept)
    elseif steps == 8 then
        print("stepped " .. kept.steps .. " launches " .. kept.launches)
    end
end
"#;
    fs::write(project.join("k.luau"), script).unwrap();
    let export = frost()
        .args(["export", "web"])
        .arg(project.join("game.toml"))
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let page = fs::read_to_string(out.join("index.html")).unwrap();
    assert!(
        page.contains("var kept = \"frost.save.web.kept.\";"),
        "the page keeps slots under the game's id"
    );

    for backend in ["gl", "gpu"] {
        let again = r#"<!doctype html><iframe id="game" width="400" height="300"></iframe><script>
localStorage.setItem("frost.save.other.profile", "launches = 50\n");
localStorage.setItem("theme", "dark");
var game = document.getElementById("game"), seen = 0;
game.src = "/?backend=BACKEND";
setInterval(function () {
  var frost = game.contentWindow.frost;
  if (!frost || !frost.lines.some(function (line) { return line.indexOf("launch " + (seen + 1) + " ") === 0; })) return;
  seen += 1;
  if (seen < 3) game.contentWindow.location.reload();
  else setTimeout(function () { console.log("stored " + /launches = \d+/.exec(localStorage.getItem("frost.save.web.kept.profile")) + ", keys " + localStorage.length); }, 1500);
}, 50);
</script>"#;
        fs::write(out.join("again.html"), again.replace("BACKEND", backend)).unwrap();
        let (port, _reports) = serve(out.clone());
        let url = format!("http://127.0.0.1:{port}/again.html");
        let mut browser = Browser::open(&url, folder.join(format!("chrome-{backend}")));
        let console = browser.console();
        let (mut launches, mut stored, mut said) = (Vec::new(), None, Vec::new());
        let until = Instant::now() + Duration::from_secs(90);
        while stored.is_none() {
            let left = until.saturating_duration_since(Instant::now());
            let line = console.recv_timeout(left).unwrap_or_else(|_| {
                panic!("{backend}: the third launch never came. The console:\n{}", said.join("\n"))
            });
            if line.starts_with("launch ") {
                launches.push(line.clone());
            } else if let Some(rest) = line.strip_prefix("stored ") {
                stored = Some(rest.to_owned());
            }
            said.push(line);
        }
        println!("saves {backend}: {launches:?}");
        assert_eq!(
            launches,
            [
                "launch 1 trail 1 at 0.25 word 9 true slots profile",
                "launch 2 trail 2 at 0.5 word 9 true slots profile",
                "launch 3 trail 3 at 0.75 word 9 true slots profile",
            ],
            "{backend}: each load found what the one before kept, and nothing of the other game"
        );
        let stored = stored.unwrap();
        // The slot is TOML text under the game's own key, beside the two keys that are not its.
        // And 31 more of 64 KB each: the most a game may keep, about 2 MB, is taken.
        assert_eq!(stored, "launches = 3, keys 34", "{backend}");
        assert!(!said.iter().any(|line| line.contains("E0604")), "{backend}: a save was refused: {said:?}");
        assert!(
            said.iter().any(|line| line == "frost_player: saves are kept in the browser's localStorage"),
            "{said:?}"
        );
        drop(browser);

        let refusals = [
            (
                "blocked",
                r#"Object.defineProperty(window, "localStorage", { get: function () { throw new DOMException("The operation is insecure.", "SecurityError"); } });"#,
            ),
            (
                "full",
                r#"Storage.prototype.setItem = function () { throw new DOMException("The quota has been exceeded.", "QuotaExceededError"); };"#,
            ),
        ];
        for (refusal, script) in refusals {
            // The exported page, with the browser's refusal put in before its own code.
            let refused = page.replacen("<script>", &format!("<script>{script}</script><script>"), 1);
            assert_ne!(refused, page);
            fs::write(out.join("refused.html"), refused).unwrap();
            let (port, _reports) = serve(out.clone());
            let url = format!("http://127.0.0.1:{port}/refused.html?backend={backend}");
            let mut browser = Browser::open(&url, folder.join(format!("chrome-{backend}-{refusal}")));
            let console = browser.console();
            let mut said = Vec::new();
            let until = Instant::now() + Duration::from_secs(90);
            while !said.iter().any(|line: &String| line.starts_with("stepped ")) {
                let left = until.saturating_duration_since(Instant::now());
                said.push(console.recv_timeout(left).unwrap_or_else(|_| {
                    panic!("{backend}, {refusal}: the game never played. The console:\n{}", said.join("\n"))
                }));
            }
            // A while longer, for anything that would be said again.
            while let Ok(line) = console.recv_timeout(Duration::from_millis(500)) {
                said.push(line);
            }
            println!("saves {backend}, storage {refusal}: {said:?}");
            let has = |start: &str| said.iter().filter(|line| line.starts_with(start)).count();
            assert_eq!(has("launch 1 trail 1 at 0.25 word 9 true slots profile"), 1, "{said:?}");
            // What it saved it still holds, while the page is open.
            assert_eq!(has("stepped 5 launches 1"), 1, "{said:?}");
            // No storage at all: the player says where the saves are, once, and that is
            // the telling. Storage that is there and full: the first refused write is.
            let told: Vec<_> = said.iter().filter(|line| line.contains("E0604")).collect();
            if refusal == "blocked" {
                assert_eq!(has("frost_player: saves are kept in memory for this visit only: this browser gives the page no storage"), 1, "{said:?}");
                assert_eq!((told.len(), has("frost: saves are not kept here: ")), (0, 1), "{said:?}");
            } else {
                assert_eq!(has("frost_player: saves are kept in the browser's localStorage"), 1, "{said:?}");
                assert_eq!(told.len(), 1, "{backend}: six refused writes are told of once: {said:?}");
                assert!(told[0].contains("the browser's localStorage (slot profile)"), "{told:?}");
            }
        }
    }
}
