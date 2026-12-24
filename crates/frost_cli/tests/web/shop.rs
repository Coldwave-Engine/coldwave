//! A game with a shop of its own, whole: `frost add shop` beside `fixtures/page`, exported,
//! served by the shop's own preview (`node shop/local.mjs FOLDER`, pretend money) and played
//! through a real `frost relay` that reads the shop's passes. A tap in the game says buy, the
//! page goes to the checkout and comes back to the same room, the page says what is owned, and
//! the hat is on that player on every page. Nothing is written by hand: `frost add shop` names
//! its `game.js` as the page's script. Needs Node, as the preview does.
//! `FROST_WEB_TESTS=1 cargo test -p frost_cli --features relay --test web shop`.

use super::browser::*;
use super::page::Driven;
use super::relay::{confirmed, done, relay, Running};

const HAT: u32 = 0xffec27;

/// What the README's lines do in the game, said for `fixtures/page`: a press buys.
const BUYS: &str = r#"
function step()
    for _, event in events("page") do
        if event.name == "play" then
            net.join(net.state().invited)
        elseif event.name == "token" then
            print(`player {event.player} owns {table.concat(event.said.owned, " ")}.`)
        elseif event.name == "shop" then
            print(`the shop says {event.said.code}`)
        end
    end
    for player = 0, 1 do
        if input.just_pressed("wave", player) then
            page.say("buy", { item = "hat" }, { player = player })
        end
    end
end
"#;

/// Waits until `there` finds what it looks for in what the page said.
fn until(page: &mut Driven, what: &str, there: impl Fn(&[String]) -> bool) {
    let began = Instant::now();
    while !there(&page.said()) {
        assert!(began.elapsed() < Duration::from_secs(40), "{what} never came: {:#?}", page.said());
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_tap_in_the_game_buys_a_hat_and_the_player_comes_back_to_the_same_room_with_it_on() {
    if !web_allowed("a_tap_in_the_game_buys_a_hat_and_the_player_comes_back_to_the_same_room_with_it_on") {
        return;
    }
    let folder = scratch("web_shop");
    let relay = relay(&folder, "open");
    let project = folder.join("page");
    fs::create_dir_all(&project).unwrap();
    for file in ["lamps.toml", "talk.luau"] {
        fs::copy(fixture("page").join(file), project.join(file)).unwrap();
    }
    fs::write(project.join("buys.luau"), BUYS).unwrap();
    let text = fs::read_to_string(fixture("page").join("game.toml")).unwrap();
    let text = text
        .replace("wss://relay.example.com", &format!("ws://127.0.0.1:{}", relay.port))
        .replace("d29a82645cce993b4460e914f7083194b9929a0576f2532a8d1c3a320a788a6a", &relay.public)
        .replace("[\"talk.luau\"]", "[\"talk.luau\", \"buys.luau\"]")
        .replace("[web]\nscript = \"page.js\"\n\n", "");
    let game = project.join("game.toml");
    fs::write(&game, text).unwrap();
    done(frost().args(["add", "shop"]).arg(&game));
    // The hat is the item the game knows by the number 7.
    let items = project.join("shop/shop.toml");
    let text = fs::read_to_string(&items).unwrap();
    assert!(text.contains("game = \"com.example.page\""), "the shop is the game's: {text}");
    fs::write(&items, text.replace("id = \"hat\"\nnumber = 1\n", "id = \"hat\"\nnumber = 7\n")).unwrap();

    let site = folder.join("site");
    done(frost().env("FROST_NET_TEST", "1").args(["export", "web"]).arg(&game).arg("--out").arg(&site));
    for file in ["game.js", "page.js"] {
        let shipped = fs::read_to_string(site.join("game/shop").join(file)).unwrap();
        assert_eq!(shipped, fs::read_to_string(project.join("shop").join(file)).unwrap());
    }

    // The key the relay reads passes with, given to the shop alone.
    let key = folder.join("token.key");
    let config = folder.join("relay.env");
    done(frost().args(["relay", "--token-key", "--out"]).arg(&key).arg("--config").arg(&config));
    let port = TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
    let mut shop = Command::new("node")
        .arg(project.join("shop/local.mjs"))
        .arg(&site)
        .env("PORT", port.to_string())
        .env("TOKEN_KEY", fs::read_to_string(&key).unwrap())
        .stdout(Stdio::piped())
        .spawn()
        .expect("node, which the shop's preview needs (24 or newer)");
    let mut said = BufReader::new(shop.stdout.take().unwrap()).lines();
    let _shop = Running(shop);
    let at = said.next().expect("the shop's address").unwrap();
    assert_eq!(at, format!("http://localhost:{port}"));

    let open = |name: &str, backend: &str, room: &str| {
        let size = format!("320x180{room}");
        let (at, folder) = (format!("{at}/"), folder.join(name));
        let mut page = Driven::open_at(&at, backend, &size, folder, "frost", "frost_player");
        until(&mut page, "a seat", |said| said.iter().any(|line| line.starts_with("confirmed step ")));
        page
    };
    // Two guests, neither with anything: the shop signs nothing for one who bought nothing.
    let mut ada = open("ada", "gpu", "");
    let room = ada.run("return location.hash;").as_str().unwrap().to_owned();
    let mut bo = open("bo", "gl", &room);
    assert_eq!([ada.middle_of(HAT), bo.middle_of(HAT)], [None, None], "nobody has a hat");

    // A press in the game, and everything after it is the page's, the shop's and the relay's.
    let tapped = Instant::now();
    ada.key(true, (" ", "Space", 32));
    ada.key(false, (" ", "Space", 32));
    let owns = |said: &[String]| said.iter().any(|line| line == "player 0 owns 7.");
    until(&mut bo, "the hat's owner", owns);
    println!(
        "bought, back in the room and known to the other page {} ms after the tap",
        tapped.elapsed().as_millis()
    );
    until(&mut ada, "the hat's owner", owns);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        ada.run("return location.hash + location.search.replace(/&.*/, '');"),
        format!("{room}?backend=gpu")
    );
    let hats = [ada.middle_of(HAT), bo.middle_of(HAT)].map(|hat| hat.expect("a hat").1);
    assert!((hats[0] - hats[1]).abs() < 0.02, "one hat, in one place on both pages: {hats:?}");
    assert!(!bo.said().iter().any(|line| line.contains("shop_return")), "only the buyer's page went away");

    let began = Instant::now();
    let both = loop {
        let (ada, bo) = (confirmed(&mut ada), confirmed(&mut bo));
        let both: Vec<_> = ada.into_iter().filter(|(step, _)| bo.iter().any(|(at, _)| at == step)).collect();
        if both.iter().filter(|sum| bo.contains(sum)).count() >= 4 {
            break both.into_iter().map(|sum| (bo.contains(&sum), sum)).collect::<Vec<_>>();
        }
        assert!(began.elapsed() < Duration::from_secs(20), "too few steps in common: {both:?}");
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(both.iter().all(|(same, _)| *same), "{both:?}");
    println!("{} checksums compared, to step {}", both.len(), both.last().unwrap().1 .0);
}
