//! A link is a room: `fixtures/duel/link.toml` exported for the web and played by strangers
//! through a real `frost relay`. One page hosts and its address becomes the room's; a
//! second page (the other web build) opened at that address is in it with nothing pressed;
//! `frost run --headless --join CODE`, a desktop program, takes the third seat and the game
//! begins. A fourth, a page, opens the link twenty seconds in and takes the last seat; the
//! second page is closed a little later, and nobody waits. 1,800 steps after the first they
//! have one checksum at every sixtieth step, though the second page's connection was cut on
//! the way, and the paddle the second page's keys drove stood in one place on both. Each page holds a mouse of its own for a while, and the
//! same steps of it are read on both.
//! `FROST_WEB_TESTS=1 cargo test -p frost_cli --features relay --test web relay`.

use std::net::Shutdown;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

use super::browser::*;
use super::page::Driven;

/// The steps every pair of checksums is compared to.
const STEPS: usize = 1800;

/// How many bytes the lines carried: to the browsers, and from them.
type Carried = Arc<[AtomicU64; 2]>;

/// A line of TCP from `port` on to the relay's door at `to`, each connection of which can
/// be cut as a network cuts it: gone, with no word of the browser's or the relay's. What it
/// carries arrives `delay` later.
fn cable(to: u16, delay: Duration) -> (u16, Arc<Mutex<Vec<TcpStream>>>, Carried) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let lines = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&lines);
    let carried = Carried::default();
    let counted = Arc::clone(&carried);
    std::thread::spawn(move || {
        for near in listener.incoming().flatten() {
            let Ok(far) = TcpStream::connect(("127.0.0.1", to)) else { continue };
            for stream in [&near, &far] {
                stream.set_nodelay(true).unwrap();
            }
            kept.lock().unwrap().push(near.try_clone().unwrap());
            let ways = [(far.try_clone().unwrap(), near.try_clone().unwrap()), (near, far)];
            for (way, (mut from, mut onto)) in ways.into_iter().enumerate() {
                let counted = Arc::clone(&counted);
                let (come, go) = channel::<(Instant, Vec<u8>)>();
                std::thread::spawn(move || {
                    let mut buffer = [0; 4096];
                    while let Ok(n @ 1..) = from.read(&mut buffer) {
                        counted[way].fetch_add(n as u64, Ordering::Relaxed);
                        if come.send((Instant::now() + delay, buffer[..n].to_vec())).is_err() {
                            break;
                        }
                    }
                });
                std::thread::spawn(move || {
                    for (at, bytes) in go {
                        std::thread::sleep(at.saturating_duration_since(Instant::now()));
                        if onto.write_all(&bytes).is_err() {
                            break;
                        }
                    }
                    let _ = onto.shutdown(Shutdown::Both);
                });
            }
        }
    });
    (port, lines, carried)
}

/// `step: checksum` of each sixtieth step the page said it confirmed, in their order.
pub(super) fn confirmed(page: &mut Driven) -> Vec<(usize, String)> {
    let said = page.said();
    let read = |line: &String| {
        let (step, sum) = line.strip_prefix("confirmed step ")?.split_once(": ")?;
        Some((step.parse().ok()?, sum.to_owned()))
    };
    said.iter().filter_map(read).collect()
}

/// Asks for every player's pointer once the court is up, and says from which step to which
/// each was held, when no correction can reach those steps any more.
const HELD: &str = r#"
state.step, state.from, state.to = 0, {}, {}
function step(dt)
    if not find("ball") then return end
    state.step += 1
    for player = 0, 1 do
        if state.step == 1 then input.capture(player) end
        local held, id = input.captured(player), tostring(player)
        if held and not state.from[id] then state.from[id] = state.step end
        if not held and state.from[id] and not state.to[id] then
            state.to[id] = state.step
            input.capture(player, false)
        end
        if state.to[id] == state.step - 60 then
            print(`the mouse of {player} was held from {state.from[id]} to {state.to[id]}`)
        end
    end
end
"#;

/// What the page said of the two mice, each line once and in the players' order.
fn mice(page: &mut Driven) -> Vec<String> {
    let mut said = page.said();
    said.retain(|line| line.starts_with("the mouse of "));
    said.sort();
    said.dedup();
    said
}

/// `frost relay` ended when dropped.
pub(super) struct Running(pub(super) Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A command run to its end, and what it printed.
pub(super) fn done(command: &mut Command) -> String {
    let done = command.output().unwrap();
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
    String::from_utf8(done.stdout).unwrap()
}

/// `frost relay` for every game, its door behind a cable on the port a project names, which
/// is its UDP port too.
pub(super) struct Relay {
    pub(super) port: u16,
    pub(super) public: String,
    lines: Arc<Mutex<Vec<TcpStream>>>,
    carried: Carried,
    log: PathBuf,
    _running: Running,
}

impl Relay {
    /// The bytes its lines to browsers carried so far: to them, and from them.
    pub(super) fn carried(&self) -> (u64, u64) {
        (self.carried[0].load(Ordering::Relaxed), self.carried[1].load(Ordering::Relaxed))
    }
}

pub(super) fn relay(folder: &Path, tokens: &str) -> Relay {
    relay_behind(folder, tokens, Duration::ZERO)
}

/// The same, that far away from every browser.
pub(super) fn relay_behind(folder: &Path, tokens: &str, delay: Duration) -> Relay {
    let web = TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
    let (port, lines, carried) = cable(web, delay);
    let key = folder.join("relay.key");
    done(frost().args(["relay", "--new-key", "--out"]).arg(&key));
    let config = folder.join("relay.env");
    let settings = format!(
        "FROST_RELAY_KEY_FILE={}\nFROST_RELAY_LISTEN=127.0.0.1:{port}\nFROST_RELAY_WEB=127.0.0.1:{web}\nFROST_RELAY_TOKENS={tokens}\nFROST_RELAY_GAMES=com.example.*\nFROST_RELAY_RATE_ADDRESS=100,100,100\n",
        key.display()
    );
    fs::write(&config, settings).unwrap();
    let public = done(frost().args(["relay", "--public-key", "--config"]).arg(&config));
    let public = public.lines().find_map(|line| line.strip_prefix("public key: ")).unwrap().to_owned();
    let log = folder.join("relay.txt");
    let said = fs::File::create(&log).unwrap();
    let relay = frost().args(["relay", "--config"]).arg(&config).stdout(said).spawn().unwrap();
    Relay { port, public, lines, carried, log, _running: Running(relay) }
}

#[test]
fn two_pages_and_a_desktop_program_play_one_room_from_a_link_and_a_cut_page_comes_back() {
    let test = "two_pages_and_a_desktop_program_play_one_room_from_a_link_and_a_cut_page_comes_back";
    if !web_allowed(test) {
        return;
    }
    let folder = scratch("web_relay");
    let Relay { port, public, lines, log, .. } = &relay(&folder, "open");

    // The game, with that relay's address and key in its project file.
    let project = folder.join("duel");
    fs::create_dir_all(project.join("sounds")).unwrap();
    for file in ["menu.toml", "square.toml", "duel.luau", "menu.luau", "sounds/hit.wav", "sounds/point.wav"] {
        fs::copy(fixture("duel").join(file), project.join(file)).unwrap();
    }
    fs::write(project.join("held.luau"), HELD).unwrap();
    let text = fs::read_to_string(fixture("duel").join("link.toml")).unwrap();
    let text: Vec<String> = text
        .lines()
        .map(|line| match line.split(" = ").next() {
            Some("relay") => format!("relay = \"ws://127.0.0.1:{port}\""),
            Some("scripts") => "scripts = [\"duel.luau\", \"menu.luau\", \"held.luau\"]".to_owned(),
            Some("relay_key") => format!("relay_key = \"{public}\""),
            _ => line.to_owned(),
        })
        .collect();
    let game = project.join("link.toml");
    fs::write(&game, text.join("\n") + "\n").unwrap();
    let site = folder.join("site");
    done(frost().env("FROST_NET_TEST", "1").args(["export", "web"]).arg(&game).arg("--out").arg(&site));
    let (served, _reports) = serve(site);

    // HOST has the focus: one key makes the room, and the page's address is its link.
    let began = Instant::now();
    let mut host = Driven::open_in(served, "gpu", "640x360", folder.join("chrome-host"), "");
    let enter = ("Enter", "Enter", 13);
    let mut room = String::new();
    while room.is_empty() {
        assert!(began.elapsed() < Duration::from_secs(30), "no room: {:?}", host.said());
        for down in [true, false] {
            host.key(down, enter);
            std::thread::sleep(Duration::from_millis(100));
        }
        room = host.run("return location.hash;").as_str().unwrap().to_owned();
    }
    println!("the room's link after {} ms: {room}", began.elapsed().as_millis());
    let mut guest = Driven::open_in(served, "gl", "640x360", folder.join("chrome-guest"), &room);
    // The second seat is the guest's: the desktop program asks for one after it has its own.
    while fs::read_to_string(log).unwrap().matches("\"event\":\"seated\"").count() < 2 {
        assert!(began.elapsed() < Duration::from_secs(60), "the guest has no seat: {:?}", guest.said());
        std::thread::sleep(Duration::from_millis(20));
    }
    let sums = folder.join("desktop.txt");
    let joined = Instant::now();
    let mut desktop = frost()
        .args(["run", "--headless", "--join", &room[1..], "--seconds", "34", "--sums"])
        .arg(&sums)
        .arg(&game)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let (mut down, mut cut) = (false, false);
    let every = STEPS / 60;
    // The page that opens the link once the game is under way, past what the relay holds.
    let mut late: Option<(Driven, Instant)> = None;
    let mut played = Vec::new();
    loop {
        // Both players at a page move, each to a rhythm of its own.
        down = !down;
        host.key(down, ("w", "KeyW", 87));
        guest.key(!down, ("s", "KeyS", 83));
        std::thread::sleep(Duration::from_millis(350));
        let (at_host, at_guest) = (confirmed(&mut host).len(), confirmed(&mut guest).len());
        // Each mouse is held by a press on its page and let go later, the guest's over the cut.
        for (page, at, held) in [(&mut host, at_host, 3..8), (&mut guest, at_guest, 5..14)] {
            let locked = page.run("return !!document.pointerLockElement;") == true;
            if held.contains(&at) && !locked {
                page.click(320.0, 180.0);
            } else if at >= held.end && locked {
                page.run("document.exitPointerLock(); return 0;");
            } else if at >= held.end {
                // The page says the mouse was let go, on a panel over the court.
                page.run("var on = document.querySelector('#paused'); if (!on.hidden) document.querySelector('#resume').click(); return 0;");
            }
        }
        if !cut && at_guest >= every / 3 {
            cut = true;
            // The guest's was the second line opened.
            lines.lock().unwrap()[1].shutdown(Shutdown::Both).unwrap();
        }
        if late.is_none() && at_host >= every * 2 / 3 {
            println!("the host's step {} when the late one opens the link", at_host * 60);
            late = Some((
                Driven::open_in(served, "gpu", "640x360", folder.join("chrome-late"), &room),
                Instant::now(),
            ));
        }
        if at_guest >= every * 5 / 6 {
            break;
        }
        let ends = joined.elapsed() > Duration::from_secs(75);
        assert!(!ends, "the pages stopped: {:?}\n{:?}", host.said(), guest.said());
    }
    // Each page's keys moved its own player's paddle from the middle of its side, and the
    // other page shows it where this one does.
    for (whose, paddle) in [("host", 0x29adff), ("guest", 0xff004d)] {
        let [there, here] =
            [&mut host, &mut guest].map(|page| page.middle_of(paddle).expect("the player's paddle").1);
        println!("the {whose}'s paddle is {there:.3} down the host's page and {here:.3} down the guest's");
        assert!((there - 0.5).abs() > 0.2, "the {whose}'s keys do not move its paddle");
        assert!((there - here).abs() < 0.02, "the two pages show it in two places");
    }
    let (at_host, at_guest) = (mice(&mut host), mice(&mut guest));
    played.push(("the page that was cut, then closed", confirmed(&mut guest)));
    drop(guest);
    let (mut late, opened) = late.expect("opened above");
    while confirmed(&mut host).len() < every || confirmed(&mut late).len() < 5 {
        std::thread::sleep(Duration::from_millis(100));
        let ends = joined.elapsed() > Duration::from_secs(75);
        assert!(!ends, "the pages stopped: {:?}\n{:?}", host.said(), late.said());
    }
    println!("{STEPS} steps confirmed after {} ms", joined.elapsed().as_millis());
    println!(
        "the late page has five checksums {} ms after its link was opened",
        opened.elapsed().as_millis()
    );
    played.push(("the first page", confirmed(&mut host)));
    played.push(("the page that came late", confirmed(&mut late)));
    assert!(desktop.wait().unwrap().success());
    let sums = fs::read_to_string(&sums).unwrap();
    let desktop: Vec<&str> = sums.lines().collect();
    for (whose, sums) in &played {
        println!("{whose}: steps {} to {}", sums[0].0, sums.last().unwrap().0);
        let both: Vec<_> = sums.iter().filter(|(step, _)| *step <= desktop.len()).collect();
        assert!(both.len() >= 5, "{whose}: {both:?}");
        for (step, sum) in both {
            assert_eq!(sum, desktop[step - 1], "{whose} and the desktop program at step {step}");
        }
    }
    assert!(played[2].1[0].0 > STEPS / 2, "it came late: {:?}", played[2].1[0]);
    assert_eq!(lines.lock().unwrap().len(), 4, "the cut page opened a line again, and no other did");
    println!("on the first page {at_host:?}");
    assert_eq!(at_host.len(), 2, "each page's mouse is held once and let go: {:?}", host.said());
    assert_eq!(at_host, at_guest, "both pages read each mouse at the same steps");
}

/// A page that opens the link of a 3D game a desktop program has played alone for ten
/// seconds fetches it from there, Jolt's state in it, and has its checksum from then on.
#[test]
fn a_page_takes_a_3d_game_under_way_from_a_desktop_program() {
    if !web_allowed("a_page_takes_a_3d_game_under_way_from_a_desktop_program") {
        return;
    }
    let folder = scratch("web_relay_3d");
    let relay = relay(&folder, "open");
    let project = folder.join("walk");
    fs::create_dir_all(&project).unwrap();
    for file in ["scene.toml", "walk.luau"] {
        fs::copy(fixture("walk").join(file), project.join(file)).unwrap();
    }
    fs::write(
        project.join("join.luau"),
        "function on_scene() local room = net.state(); if room.invited then net.join(room.invited) end end\n",
    )
    .unwrap();
    let text = fs::read_to_string(fixture("walk").join("game.toml")).unwrap();
    let net = format!(
        "[net]\nbegin_with = 1\nrelay = \"ws://127.0.0.1:{}\"\nrelay_key = \"{}\"\n\n[input]\nplayers = 2\n",
        relay.port, relay.public
    );
    let text = text
        .replace("[input]\n", &net)
        .replace("scene = \"scene.toml\"", "id = \"com.example.walk\"\nscene = \"scene.toml\"")
        .replace("[\"walk.luau\"]", "[\"walk.luau\", \"join.luau\"]");
    let game = project.join("game.toml");
    fs::write(&game, text).unwrap();
    let site = folder.join("site");
    done(frost().env("FROST_NET_TEST", "1").args(["export", "web"]).arg(&game).arg("--out").arg(&site));
    let (served, _reports) = serve(site);
    let sums = folder.join("desktop.txt");
    let mut desktop = frost()
        .args(["run", "--headless", "--host", "--seconds", "22", "--sums"])
        .arg(&sums)
        .arg(&game)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let began = Instant::now();
    let mut said = BufReader::new(desktop.stdout.take().unwrap()).lines().map_while(Result::ok);
    let room = said.find_map(|line| Some(line.split_once("room ")?.1.get(..6)?.to_owned())).expect("a room");
    std::thread::sleep(Duration::from_secs(10).saturating_sub(began.elapsed()));
    let mut page = Driven::open_in(served, "gl", "640x360", folder.join("chrome"), &format!("#{room}"));
    while confirmed(&mut page).len() < 5 {
        assert!(began.elapsed() < Duration::from_secs(40), "the page never came in: {:?}", page.said());
        std::thread::sleep(Duration::from_millis(100));
    }
    let page = confirmed(&mut page);
    println!("the rest the desktop said: {:?}", said.collect::<Vec<_>>());
    assert!(desktop.wait().unwrap().success());
    let sums = fs::read_to_string(&sums).unwrap();
    let desktop: Vec<&str> = sums.lines().collect();
    println!(
        "the page has the steps {} to {}, the desktop 1 to {}",
        page[0].0,
        page.last().unwrap().0,
        desktop.len()
    );
    assert!(page[0].0 > 512, "it came in past what the relay holds");
    for (step, sum) in page.iter().filter(|(step, _)| *step <= desktop.len()) {
        assert_eq!(sum, desktop[step - 1], "the page and the desktop program at step {step}");
    }
}

/// The page of `fixtures/page` and its game: the script waits for the page's `play` to ask for
/// a seat, and tells every page each word it heard.
const TALKS: &str = r#"
function step()
    for _, event in events("page") do
        if event.name == "play" then
            if net.state().phase == "alone" then net.join(net.state().invited) end
        else
            page.say("heard", { player = event.player, name = event.name, said = event.said })
        end
    end
end
"#;

/// Two pages and their game talk through a relay that wants a connect token: the token a page
/// brings lets it in and tells every page what its player owns, a word of one page's is heard
/// on both once and in one order, a press is told to its own player's page alone, and one that
/// buys something in the match says a fresh token.
#[test]
fn two_pages_say_things_to_their_game_and_hear_from_it_and_a_token_says_what_is_owned() {
    if !web_allowed("two_pages_say_things_to_their_game_and_hear_from_it_and_a_token_says_what_is_owned") {
        return;
    }
    let folder = scratch("web_relay_page");
    let relay = relay(&folder, "required");
    let project = folder.join("page");
    fs::create_dir_all(&project).unwrap();
    for file in ["lamps.toml", "talk.luau", "page.js"] {
        fs::copy(fixture("page").join(file), project.join(file)).unwrap();
    }
    fs::write(project.join("talks.luau"), TALKS).unwrap();
    let text = fs::read_to_string(fixture("page").join("game.toml")).unwrap();
    let text = text
        .replace("wss://relay.example.com", &format!("ws://127.0.0.1:{}", relay.port))
        .replace("d29a82645cce993b4460e914f7083194b9929a0576f2532a8d1c3a320a788a6a", &relay.public)
        .replace("[\"talk.luau\"]", "[\"talk.luau\", \"talks.luau\"]");
    let game = project.join("game.toml");
    fs::write(&game, text).unwrap();
    let site = folder.join("site");
    done(frost().env("FROST_NET_TEST", "1").args(["export", "web"]).arg(&game).arg("--out").arg(&site));
    let (served, _reports) = serve(site);
    // What the game's own server would do.
    let token = |user: &str, own: &str| {
        let config = folder.join("relay.env");
        let of = ["relay", "token", "--game", "com.example.page@0", "--user", user, "--own", own, "--config"];
        done(frost().args(of).arg(config)).trim().to_owned()
    };
    let mut pages = Vec::new();
    for (backend, user, own) in [("gpu", "ada", "7,9"), ("gl", "bo", "2")] {
        let mut page = Driven::open_in(served, backend, "320x180", folder.join(user), "");
        let script = format!(
            "window.heard = []; window.waved = [];
            frost.on('heard', function (said) {{ heard.push(said); if (window.asked) window.took = performance.now() - asked; }});
            frost.on('waved', function (said) {{ waved.push(said.times); }});
            return [frost.say('token', '{}'), frost.say('play')];",
            token(user, own)
        );
        assert_eq!(page.run(&script), serde_json::json!([true, true]));
        let began = Instant::now();
        while confirmed(&mut page).is_empty() {
            assert!(began.elapsed() < Duration::from_secs(30), "{user} has no seat: {:?}", page.said());
            std::thread::sleep(Duration::from_millis(50));
        }
        pages.push(page);
    }
    let [ada, bo] = &mut pages[..] else { panic!("two pages") };
    let rooms = [&mut *ada, &mut *bo].map(|page| page.run("return location.hash;"));
    assert_eq!(rooms[0], rooms[1], "the second page asked for any room with a seat");
    let heard = |page: &mut Driven, n: usize| {
        let began = Instant::now();
        loop {
            let heard = page.run("return heard;");
            if heard.as_array().unwrap().len() >= n {
                return heard;
            }
            assert!(began.elapsed() < Duration::from_secs(20), "heard only {heard}: {:?}", page.said());
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let owns = |player: u8, user: &str, owned: &[u16]| serde_json::json!({ "player": player, "name": "token", "said": { "user": user, "owned": owned } });
    assert_eq!(heard(ada, 2), serde_json::json!([owns(0, "ada", &[7, 9]), owns(1, "bo", &[2])]));

    // What the page may not say it is told at once, and nothing goes out.
    let refused = ada.run(
        "return [frost.say('x', null), frost.say('x', NaN), frost.say('x', 'y'.repeat(512)), frost.say('', 1) && 0];",
    );
    assert_eq!(refused, serde_json::json!([false, false, false, 0]));
    for down in [true, false, true, false] {
        ada.key(down, (" ", "Space", 32));
        std::thread::sleep(Duration::from_millis(150));
    }
    let hue = "window.asked = performance.now(); return frost.say('colour', { hue: 2, why: 'it\\'s \"red\"\\n', list: [1.5, true] });";
    bo.run("window.asked = performance.now(); return 0;");
    assert_eq!(ada.run(hue), true);
    let colour = serde_json::json!({ "player": 0, "name": "colour", "said": { "hue": 2, "why": "it's \"red\"\n", "list": [1.5, true] } });
    assert_eq!(heard(ada, 3)[2], colour);
    println!("said and heard again on its own page after {} ms", ada.run("return Math.round(took);"));
    // Bought in the match; then a token of someone else's.
    for token in [token("bo", "2,7"), token("ada", "7")] {
        bo.run(&format!("return frost.say('token', '{token}');"));
    }
    let bought = owns(1, "bo", &[2, 7]);
    assert_eq!(heard(ada, 4)[3], bought);
    std::thread::sleep(Duration::from_secs(2));
    let said = bo.said();
    let refusal = said.iter().filter(|line| line.contains("E0585") && line.contains("another player's"));
    assert_eq!(refusal.count(), 1, "{said:?}");
    assert_eq!(
        heard(ada, 4),
        serde_json::json!([owns(0, "ada", &[7, 9]), owns(1, "bo", &[2]), colour, bought])
    );
    // The second page came in after the first's token.
    let there = heard(bo, 2);
    let there = there.as_array().unwrap();
    assert_eq!(there[there.len() - 2..], [colour, bought], "{there:?}");
    assert!(!there.contains(&owns(0, "ada", &[7, 9])), "told of the time before it came: {there:?}");
    assert_eq!(ada.run("return waved;"), serde_json::json!([1, 2]));
    // The page's own script, which the export put there, heard them too.
    assert_eq!(ada.run("return document.title;"), "Page: waved 2");
    assert_eq!(bo.run("return waved;"), serde_json::json!([]), "a press is of its own player's page");
    let (ada, bo) = (confirmed(ada), confirmed(bo));
    let both: Vec<_> = bo.iter().filter(|(step, _)| ada.iter().any(|(at, _)| at == step)).collect();
    assert!(both.len() >= 5, "{both:?}");
    assert!(both.iter().all(|sum| ada.contains(sum)), "{ada:?}\n{bo:?}");
    println!("{} checksums compared, to step {}", both.len(), both.last().unwrap().0);
}

/// `fixtures/duel/bots.toml` opened by two strangers who name no room: each is in the game with
/// nothing pressed (`net.join()`), the second in the first one's, in a bot's seat.
#[test]
fn strangers_who_open_a_game_with_bots_are_put_in_one_room() {
    if !web_allowed("strangers_who_open_a_game_with_bots_are_put_in_one_room") {
        return;
    }
    let folder = scratch("web_relay_bots");
    let relay = relay(&folder, "open");
    let project = folder.join("duel");
    fs::create_dir_all(project.join("sounds")).unwrap();
    for file in ["square.toml", "duel.luau", "bots.luau", "sounds/hit.wav", "sounds/point.wav"] {
        fs::copy(fixture("duel").join(file), project.join(file)).unwrap();
    }
    let who = "state.was = 1\nfunction step()\n  local n = 0\n  for player = 0, 3 do if input.person(player) then n += 1 end end\n  if n ~= state.was then state.was = n print(`{n} people`) end\nend\n";
    fs::write(project.join("who.luau"), who).unwrap();
    let text = fs::read_to_string(fixture("duel").join("bots.toml")).unwrap();
    let text = text
        .replace("wss://relay.example.com", &format!("ws://127.0.0.1:{}", relay.port))
        .replace("d29a82645cce993b4460e914f7083194b9929a0576f2532a8d1c3a320a788a6a", &relay.public)
        .replace("\"bots.luau\"]", "\"bots.luau\", \"who.luau\"]");
    let game = project.join("bots.toml");
    fs::write(&game, text).unwrap();
    let site = folder.join("site");
    done(frost().env("FROST_NET_TEST", "1").args(["export", "web"]).arg(&game).arg("--out").arg(&site));
    let (served, _reports) = serve(site);
    let mut pages = Vec::new();
    for name in ["one", "two"] {
        let began = Instant::now();
        let mut page = Driven::open_in(served, "gpu", "640x360", folder.join(name), "");
        while confirmed(&mut page).is_empty() {
            assert!(began.elapsed() < Duration::from_secs(30), "{name} is not in: {:?}", page.said());
            std::thread::sleep(Duration::from_millis(20));
        }
        println!("stranger {name} plays {} ms after the page was opened", began.elapsed().as_millis());
        pages.push(page);
    }
    let began = Instant::now();
    while pages
        .iter_mut()
        .any(|page| !page.said().iter().any(|line| line == "2 people") || confirmed(page).len() < 5)
    {
        assert!(
            began.elapsed() < Duration::from_secs(30),
            "{:?}",
            pages.iter_mut().map(Driven::said).collect::<Vec<_>>()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let rooms: Vec<_> = pages.iter_mut().map(|page| page.run("return location.hash;")).collect();
    assert_eq!(rooms[0], rooms[1]);
    let sums: Vec<_> = pages.iter_mut().map(confirmed).collect();
    let both: Vec<_> = sums[1].iter().filter(|(step, _)| sums[0].iter().any(|(at, _)| at == step)).collect();
    assert!(both.len() >= 3 && both.iter().all(|sum| sums[0].contains(sum)), "{sums:?}");
    println!("in room {}, {} checksums compared", rooms[0], both.len());
}
