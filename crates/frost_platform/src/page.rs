//! The web page that hosts the engine, as text. `frost export web` writes it out.

const PAGE: &str = include_str!("web/index.html");

/// What `frost dev --web` adds: a socket to the server the page came from, which sends
/// protocol messages when files are saved: a script's new code, the names of other files
/// to fetch and hand the engine as they are now, or a project file that loads the page
/// again. A C# script comes with its `assembly`, compiled for the page's .NET, which the
/// page loads (`frost.csLoad`, `web/csharp.js`) before the engine swaps the script in. The
/// page also takes the protocol's two
/// messages about time, `game.time` and `game.step`, should the server send them. A game
/// being made starts with no splash and says when it runs slow, and the page says once that
/// it is a development build.
const DEV: &str = r#"  Module["arguments"].push("--no-splash", "--tell-slow");
  developing = true;
  console.log("a development page: it takes the game's files as they are saved, and keeps all it may need of them; an export writes the page to ship");
  var socket = new WebSocket("ws://" + location.host + "/dev");
  socket.onmessage = function (event) {
    var message = JSON.parse(event.data);
    if (message["method"] === "script.reload") {
      var saved = message["params"];
      if (saved["assembly"] && frost.csLoad(saved["name"], saved["stamp"], saved["assembly"]) < 0) return;
      frost.file(saved["name"], saved["source"]);
    }
    if (message["method"] === "files.changed") message["params"]["names"].forEach(function (name) {
      fetch("game/" + name, { cache: "no-store" }).then(function (reply) { return reply.arrayBuffer(); })
        .then(function (bytes) { frost.file(name, new Uint8Array(bytes)); });
    });
    if (message["method"] === "game.reset") location.reload();
    if (message["method"] === "game.time") frost.time(message["params"]["rate"]);
    if (message["method"] === "game.step") frost.step((message["params"] || {})["steps"]);
  };"#;

/// What a page whose game saves adds: the slots, each a text in the browser's
/// `localStorage` under a key that starts with the game's id, so two games on one host
/// do not read each other's. They are handed to the engine before it starts, and the
/// engine calls `frost.save` for each write. A browser that refuses its storage (private
/// windows of some, a full quota) plays the game without saves. `__KEPT__` is filled in.
const SAVES: &str = r#"  var kept = __KEPT__;
  frost.saves = function () {
    try {
      for (var at = 0; at < localStorage.length; at++) {
        var key = localStorage.key(at);
        if (key.indexOf(kept) === 0) hand(key.slice(kept.length), new TextEncoder().encode(localStorage.getItem(key)), "player_save");
      }
    } catch (refused) { console.error("frost: saves are not kept here: " + refused); }
  };
  frost.keeps = function () {
    try { localStorage.getItem(kept); return 1; } catch (refused) { return 0; }
  };
  frost.save = function (slot, at, count) {
    try {
      if (count < 0) localStorage.removeItem(kept + slot);
      else localStorage.setItem(kept + slot, new TextDecoder().decode(playerHeap().slice(at, at + count)));
      return 1;
    } catch (refused) { return 0; }
  };"#;

/// What a page whose game has sounds adds: the browser's audio, playing what the engine
/// tells the page. `__SOUNDS__` is filled in.
const AUDIO: &str = include_str!("web/audio.js");
const FUSION: &str = include_str!("web/fusion.js");
/// What every page does around its game: the keys, the pointer's lock, the focus, the
/// page's pause and its panel, the corner's controls, fullscreen and sound
/// (`docs/web-page.md`, "Around the game"), and how they look.
const CONTROLS: &str = include_str!("web/controls.js");
const CONTROLS_STYLE: &str = include_str!("web/controls.css");
/// The corner's controls of a page whose loader does not show the engine's mark (a title of
/// its own, or `[web] loader = "none"`): three dots in its place.
const DOTS: &str =
    r#"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 12h.01M12 12h.01M18 12h.01"/></svg>"#;
/// What a phone needs to open the page from its home screen as an app with no browser
/// around it: on an iPhone, the one way to a game's whole screen (it has no fullscreen for
/// a page's element). `manifest.webmanifest`, which [`web_manifest`] writes, sits beside it.
const MANIFEST: &str = "<link rel=\"manifest\" href=\"manifest.webmanifest\">\n<meta name=\"mobile-web-app-capable\" content=\"yes\">\n<meta name=\"apple-mobile-web-app-capable\" content=\"yes\">\n<meta name=\"apple-mobile-web-app-status-bar-style\" content=\"black-translucent\">\n";
/// What a page's Fusion glue has besides for a module that asks the engine: its calls,
/// handed to the player (`web/fusion-engine.js`).
const FUSION_ENGINE: &str = include_str!("web/fusion-engine.js");
/// What a page whose game is in C# that is not Fusion's adds: the .NET runtime beside the
/// player, and the door between them. A prototype: see `web/csharp.js`.
const CSHARP: &str = include_str!("web/csharp.js");
/// With it, what the page does as the game holds at a step (the runtime's line after the
/// player's).
const CSHARP_HELD: &str = " if (line.indexOf(\"__SAYS__: holding at step \") === 0) { lines.push(frost.csLine()); console.log(frost.csLine()); }";
/// Before anything of the game is fetched: whether the browser takes the form of WebAssembly's
/// exceptions that .NET's runtime is compiled with (a module of one function with a
/// `try_table`). One that does not would fail in the middle of loading it. The versions are
/// MDN's and webassembly.org's (`docs/csharp.md`).
const CSHARP_ASKS: &str = r#"
  if (!WebAssembly.validate(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0, 1, 4, 1, 96, 0, 0, 3, 2, 1, 0, 10, 8, 1, 6, 0, 31, 64, 0, 11, 11]))) {
    sorry("It needs a newer browser: Safari 18.4 (on an iPhone or iPad, iOS 18.4), Chrome 137, Edge 137 or Firefox 131, or later.");
    throw new Error("this browser does not take try_table, which .NET's runtime needs");
  }"#;
/// The runtime is started as the page opens, before the game's files and the player are
/// asked for, so that they arrive at once and not one after another; the player waits for
/// it where it starts ([`CSHARP_LOAD`]), and a runtime that failed says so there, as a file
/// that did not arrive does.
const CSHARP_START: &str =
    "\n  var dotnetStarted = frost.loadCsharp();\n  dotnetStarted.catch(function () {});\n  parts.push(dotnetStarted);";
const CSHARP_LOAD: &str = "\n        await dotnetStarted;";

/// The engine's mark, the Coldwave symbol in its mid cut (drawn for 33 to 95 pixels; the
/// loader shows it at 44): the O cut by the horizon, a heavy arc above, a light arc below
/// and the line between, in the loader's text colour.
const MARK: &str = r##"<svg viewBox="0 0 512 512" aria-hidden="true"><g fill="currentColor" transform="translate(15.32,15.32) scale(0.9402)"><path d="M256,60 A196,196 0 0 1 450.3,230 L387.5,230 A134,134 0 0 0 256,122 L256,60 Z M256,60 A196,196 0 0 0 61.7,230 L124.5,230 A134,134 0 0 1 256,122 L256,60 Z"/><path d="M450.3,282 A196,196 0 0 1 256,452 L256,452 L256,416 A160,160 0 0 0 413.9,282 Z M61.7,282 A196,196 0 0 0 256,452 L256,452 L256,416 A160,160 0 0 1 98.1,282 Z"/><path d="M26,247 L486,247 L486,265 L26,265 Z"/></g></svg>"##;

/// What every loader stands on, and the two parts a game's own may use as the engine's does:
/// `class="still"`, the game's first picture where its frame will be, and `class="bar"`, a
/// hairline that fills with the bytes that have arrived. The page's controls come with the
/// game. `BG`, `FG`, `ACCENT`, `STILL` and `EDGE` are filled in.
const LOADER_STYLE: &str = "\
#loader { position: fixed; inset: 0; overflow: hidden; background: BG; color: FG; transition: opacity .5s; }
#loader .still { position: absolute; inset: EDGE; background: STILL; }
#loader .bar { position: absolute; left: 0; right: 0; bottom: 0; height: 1px; background: linear-gradient(ACCENT, ACCENT) 0 0 / calc(100% * var(--loaded, 0)) 100% no-repeat color-mix(in srgb, FG 16%, BG); transition: background-size .2s ease-out; }
#loader:not([data-stage=\"done\"]) ~ #over { visibility: hidden; }
@media (prefers-reduced-motion: reduce) { #loader, #loader * { animation: none !important; transition: none !important; } }
";

/// The engine's own loader over the game's still: its title as a poster has it, in the lower
/// left corner on a dark that falls off, and, once a visitor has waited three seconds, how much
/// comes, or that it is starting.
const LOADER_STILL: &str = "\
#loader b { position: absolute; left: 0; right: 0; bottom: 0; padding: 26vmin calc(5vmin + env(safe-area-inset-right)) calc(5vmin + env(safe-area-inset-bottom)) calc(5vmin + env(safe-area-inset-left)); color: #fff; font: 750 clamp(40px, 13vmin, 132px)/.95 system-ui, sans-serif; letter-spacing: -.03em; overflow-wrap: anywhere; background: radial-gradient(130% 100% at 0 100%, rgba(0, 0, 0, .72), rgba(0, 0, 0, .3) 45%, transparent 72%); }
#loader::after { content: attr(data-size); position: absolute; right: calc(16px + env(safe-area-inset-right)); bottom: calc(14px + env(safe-area-inset-bottom)); color: #fff; font: 12px system-ui, sans-serif; text-shadow: 0 0 4px black; animation: loading .6s 3s both; }
#loader[data-stage=\"starting\"]::after { content: 'starting'; }
@keyframes loading { from { opacity: 0; } }
";

/// The engine's own loader where there is no still: its mark or the game's title over a short
/// line, and how many bytes are to come.
const LOADER_PLAIN: &str = "\
#loader::before { content: ''; position: absolute; inset: 0; background: radial-gradient(60vmax 38vmax at 50% 46%, color-mix(in srgb, FG 7%, transparent), transparent); }
#loader svg, #loader b { position: absolute; left: 50%; top: 45%; transform: translate(-50%, -50%); animation: loading .6s ease-out; }
#loader svg { width: 72px; height: 72px; }
#loader b { width: 86vw; text-align: center; font: 650 clamp(28px, 6vmin, 52px)/1.1 system-ui, sans-serif; letter-spacing: -.01em; }
#loader .bar { left: 50%; right: auto; top: 60%; width: min(240px, 56vw); height: 2px; border-radius: 1px; transform: translateX(-50%); }
#loader::after { content: attr(data-size); position: absolute; left: 0; right: 0; top: calc(60% + 16px); text-align: center; font: 12px system-ui, sans-serif; font-variant-numeric: tabular-nums; opacity: .6; }
@keyframes loading { from { opacity: 0; } }
";

/// Who pauses the game on its page: `[web] pause`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pause {
    /// The page: its clock stops and its panel says why (the default).
    #[default]
    Page,
    /// The game, which has a pause of its own: the page draws nothing over it.
    Game,
}

/// What the page shows of its controls: `[web] controls`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Controls {
    /// A mark in the top right corner that opens into a stack (the default).
    #[default]
    Stack,
    /// A bar along the bottom.
    Bar,
    /// None (the page's keys and its pause panel stay).
    None,
}

/// What the page does around its game, from the project file.
#[derive(Clone, Copy, Debug, Default)]
pub struct Around<'a> {
    /// `[web] pause`.
    pub pause: Pause,
    /// `[web] controls`.
    pub controls: Controls,
    /// The keys the project binds, as a browser's codes (`KeyboardEvent.code`; a pointer's
    /// and a pad's by their names): the page takes F, M, P and Esc only when these do not.
    pub bound: &'a [String],
    /// The game is played over a network: the page never stops its clock.
    pub netted: bool,
    /// It is played through a relay: the page's address names the room (`#K7MX2Q`), which
    /// the game is told, and is given the room the game comes to play in.
    pub relayed: bool,
    /// Its scripts talk with the page (`page.say`, `events("page")`).
    pub talks: bool,
    /// Which way a phone holds it on its home screen: `Some(true)` on its side, `Some(false)`
    /// upright, `None` either way.
    pub landscape: Option<bool>,
}

/// For a game played through a relay: the page's address is its room's.
const ROOM: &str = r##"  // The room is the address's fragment, so the address is what a player sends a friend. A
  // link opened in a page that plays already is another room: the page starts again.
  var invited = /^#([0-9A-Za-z]{6})$/.exec(location.hash);
  if (invited) Module["arguments"].push("--room", invited[1]);
  frost.room = function (code) {
    history.replaceState(history.state, "", code ? "#" + code : location.pathname + location.search);
  };
  window.addEventListener("hashchange", function () { location.reload(); });
"##;

/// For a game that talks with its page: `frost.on(name, heard)` and `frost.say(name, value)`.
/// What the page says goes to the game as a line of TOML, which has a word for all JSON has
/// but `null`.
const TALK: &str = r##"  var heard = {}, may = 4, since = 0;
  frost.on = function (name, listener) { (heard["$" + name] = heard["$" + name] || []).push(listener); };
  // Once the frame is over, so a listener may ask anything of the game, and one that fails
  // is one error of the page's own.
  frost.said = function (name, json) {
    (heard["$" + name] || []).forEach(function (listener) {
      queueMicrotask(function () { listener(JSON.parse(json)); });
    });
  };
  function toml(value) {
    if (typeof value === "string") return JSON.stringify(value).replace(/\x7f/g, "\\u007f");
    if (typeof value === "boolean") return String(value);
    if (typeof value === "number" && isFinite(value))
      return Number.isSafeInteger(value) ? String(value) : value.toExponential();
    if (Array.isArray(value)) return "[" + value.map(toml).join(", ") + "]";
    if (!value || typeof value !== "object") throw new TypeError("no value a game can hold");
    return "{" + Object.keys(value).map(function (key) { return toml(key) + " = " + toml(value[key]); }).join(", ") + "}";
  }
  // False, and nothing said, for a value no game can hold (null, a function, NaN), more than
  // 512 bytes, or more than one a second after a burst of four.
  frost.say = function (name, value) {
    var line, now = performance.now();
    try {
      line = new TextEncoder().encode(toml(String(name)) + " = " + (value === undefined ? "{}" : toml(value)));
    } catch (error) {
      return false;
    }
    may = Math.min(4, may + (now - since) / 1000);
    since = now;
    if (line.length > (name === "token" ? 1024 : 512) || may < 1) return false;
    may -= 1;
    frost.ready.then(function () { hand("", line, "player_said"); });
    return true;
  };
"##;

/// The page object's name in `web/index.html`, and the name a page given none keeps.
const OBJECT: &str = "frost";

/// The start of a save's key in `localStorage` on a page given no name. Its own word,
/// not [`OBJECT`]: the object may be renamed, and the saves players already have in their
/// browsers must still be found under the key they were written with.
const SAVED: &str = "frost.save.";

/// What the page for one game is made from.
#[derive(Clone, Debug, Default)]
pub struct WebPage<'a> {
    /// The name in the browser tab.
    pub title: &'a str,
    /// The project file's name.
    pub project: &'a str,
    /// Every file of the game (the project file among them). The page fetches them from
    /// `game/` beside itself and hands them to the engine.
    pub files: &'a [String],
    /// The files the page fetches while the game plays, in that order, after `files`
    /// (docs/design/web-loading.md): each is handed to the engine as it arrives, as a saved
    /// file is, and the engine draws or plays it as nothing until then. Beside each, how many
    /// of the game's files it holds: 1, or a pack's.
    pub later: &'a [(String, usize)],
    /// The packs of `files` and `later` that lie in pieces (`game.pack`, `game.2.pack`), and
    /// how many each has.
    pub cut: &'a [(String, usize)],
    /// The files among `files` and `later` that are sounds (WAV). The page plays them with the
    /// browser's audio when the engine asks; with none, it carries no sound code.
    pub sounds: &'a [String],
    /// The game's id, when its scripts save: the page keeps the slots in the browser's
    /// `localStorage` under `frost.save.ID.SLOT`. With `None` it carries no code for saves.
    pub saves: Option<&'a str>,
    /// A name for the player in place of the engine's, for a site whose bytes are to
    /// carry none of the engine's names: the page fetches `NAME.js` and `NAME.wasm`,
    /// its object is `window.NAME`, a save's key starts with `NAME.save.`, and the
    /// player's lines start with `player: `. A JavaScript identifier. With `None` the
    /// files are `frost_player.js` and `frost_player.wasm` and the object is `window.frost`.
    pub name: Option<&'a str>,
    /// Whether the game's Fusion module (`compiled.wasm` among `files`) asks the engine:
    /// the page then hands its calls to the player, which is one with C#'s calls.
    pub asks: bool,
    /// The page's own script among `game/` (`[web] script`), a module run after the page's.
    pub script: Option<&'a str>,
    /// Whether the page also listens to the server it came from for saved files.
    pub dev: bool,
    /// The width and height of the game's frame. The canvas keeps this shape and is as
    /// large as fits the window's safe part.
    pub frame: (u32, u32),
    /// The game fills (`[window] fit = "fill"`): the canvas is the whole of the window's
    /// safe part, whatever its shape, and the player gives the frame that shape.
    pub fill: bool,
    /// The frame runs under a phone's notch and home bar (`[window] safe = "under"`): the
    /// canvas has the whole window, and the page tells the engine where they reach.
    pub under: bool,
    /// The page's colour, as 0xRRGGBB: also around a canvas that does not fill the window.
    pub background: u32,
    /// What is shown while the player downloads. `None` shows nothing.
    pub loader: Option<Loader<'a>>,
    /// The bytes a browser downloads beside the page, for the WebGPU build and then the
    /// WebGL2 build. The loader's line is the bytes that have arrived out of these.
    pub sizes: [Sizes; 2],
    /// The same for the threaded players (`gpu-threads/`, `gl-threads/`), when the export
    /// has them: a game with 3D physics on threads. A page that is cross-origin isolated,
    /// and so may share memory between threads, loads one of them; any other loads the
    /// plain one, to the same checksums, and says why in the console.
    pub threaded: Option<[Sizes; 2]>,
    /// What the page does around the game.
    pub around: Around<'a>,
}

/// What a browser downloads of one build beside the page, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sizes {
    /// The player's WebAssembly file.
    pub program: u64,
    /// The same file gzipped beside it (`frost_player.wasm.gz`), which the page takes from a
    /// host that does not compress the plain one; 0 when there is none.
    pub gzipped: u64,
    /// Everything else: the player's script and the game's files.
    pub rest: u64,
}

/// The loader: a mark or a title over a thin line of progress and the size of the
/// download. It is markup in the page; the browser fetches no font and no image for it.
#[derive(Clone, Copy, Debug)]
pub struct Loader<'a> {
    /// Shown in place of the engine's mark.
    pub title: Option<&'a str>,
    /// The game's own piece of HTML in place of the engine's, as it is (`[web] loader`).
    pub own: Option<&'a str>,
    /// Whether the game's first picture lies beside the page as `still.jpg`.
    pub still: bool,
    /// The colour of the progress line, as 0xRRGGBB.
    pub accent: u32,
}

/// The page for one game.
pub fn web_page(page: &WebPage) -> String {
    written(page, false)
}

/// The page for one game in C#, whose scripts a .NET runtime beside the player runs.
pub fn web_page_csharp(page: &WebPage) -> String {
    written(page, true)
}

fn written(page: &WebPage, csharp: bool) -> String {
    let list: Vec<String> = page.files.iter().map(|file| quoted(file)).collect();
    let colour = |colour: u32| format!("#{:06x}", colour & 0xff_ffff);
    let threaded = page.threaded.unwrap_or_default();
    let builds = page.sizes.iter().chain(threaded.iter().filter(|_| page.threaded.is_some()));
    let sizes: Vec<String> = ["gpu", "gl", "gpu-threads", "gl-threads"]
        .iter()
        .zip(builds)
        .map(|(build, size)| format!("\"{build}\": [{}, {}, {}]", size.program, size.gzipped, size.rest))
        .collect();
    let sizes = format!("{{ {} }}", sizes.join(", "));
    // A name and a number each, in order: no name of a file is a whole number, which
    // JavaScript would put first.
    let numbered = |list: &[(String, usize)]| {
        let each: Vec<String> =
            list.iter().map(|(name, number)| format!("{}: {number}", quoted(name))).collect();
        format!("{{{}}}", each.join(", "))
    };
    // The brand's ice on a dark page and its ink on a light one.
    let [_, red, green, blue] = page.background.to_be_bytes().map(u32::from);
    let dark = red * 299 + green * 587 + blue * 114 < 128_000;
    let ink = if dark { "#d3e5ee" } else { "#0a0e13" };
    let (style, loader) = match page.loader {
        None => (String::new(), String::new()),
        Some(loader) => {
            // A frame of its own shape stands in the page as the canvas does.
            let fit = if page.fill { "cover" } else { "contain" };
            // Beside a phone's cut-out too, unless the game draws under it.
            let edge = ["top", "right", "bottom", "left"].map(|side| format!("env(safe-area-inset-{side})"));
            let edge = if page.under { "0".to_owned() } else { edge.join(" ") };
            let still = match loader.still {
                true => format!("url(still.jpg) center / {fit} no-repeat"),
                false => "none".to_owned(),
            };
            let looks = match (loader.own, loader.still) {
                (Some(_), _) => "",
                (None, true) => LOADER_STILL,
                (None, false) => LOADER_PLAIN,
            };
            let style = format!("{LOADER_STYLE}{looks}")
                .replace("STILL", &still)
                .replace("EDGE", &edge)
                .replace("BG", &colour(page.background))
                .replace("FG", ink)
                .replace("ACCENT", &colour(loader.accent));
            let title = loader.title.map(|title| format!("<b>{}</b>", escaped(title)));
            const BAR: &str = "<i class=\"bar\"></i>";
            let face = match (loader.own, loader.still) {
                (Some(own), _) => own.trim_end().to_owned(),
                (None, true) => format!("<i class=\"still\"></i>{}{BAR}", title.unwrap_or_default()),
                (None, false) => format!("{}{BAR}", title.as_deref().unwrap_or(MARK)),
            };
            (style, format!("<div id=\"loader\">{face}</div>\n"))
        }
    };
    // The script's comments are for the people who read `web/index.html`; a browser is
    // not sent them.
    let sounds: Vec<String> = page.sounds.iter().map(|file| quoted(file)).collect();
    let text = PAGE
        .replace("__FUSION__", if page.files.iter().any(|n| n == "compiled.wasm") { FUSION } else { "" })
        .replace("__FUSION_ENGINE__", if page.asks { FUSION_ENGINE } else { "" })
        .replace(
            "__CSHARP__",
            &if csharp {
                format!("\n{}{CSHARP_START}", CSHARP.trim_end_matches('\n'))
            } else {
                String::new()
            },
        )
        .replace("__CSHARP_ASKS__", if csharp { CSHARP_ASKS } else { "" })
        .replace("__CSHARP_HELD__", if csharp { CSHARP_HELD } else { "" })
        .replace("__CSHARP_LOAD__", if csharp { CSHARP_LOAD } else { "" })
        .replace("__AUDIO__", if page.sounds.is_empty() { "" } else { AUDIO.trim_end() })
        .replace("__CONTROLS__", CONTROLS.trim_end())
        .replace("__ROOM__", if page.around.relayed { ROOM } else { "" })
        .replace("__TALK__", if page.around.talks { TALK } else { "" })
        .replace("__SAVES__", if page.saves.is_some() { SAVES } else { "" })
        .replace("__DEV__", if page.dev { DEV } else { "" })
        .replace("__SCRIPT__", &page.script.map_or_else(String::new, linked));
    let text: Vec<&str> = text.lines().filter(|line| !line.trim_start().starts_with("//")).collect();
    let text = text.join("\n") + "\n";
    // The engine's names, or the one the page is given in their place. They are written
    // in before anything of the game's, which may hold any word.
    let (text, player, says) = match page.name {
        None => (text, "frost_player", "frost_player"),
        Some(name) => (renamed(&text, name).replace("X-Frost-", "X-Player-"), name, "player"),
    };
    let kept = page.saves.map(|id| quoted(&save_key(page.name, id)));
    let around = &page.around;
    let accent = colour(page.loader.map_or(0xd3e5ee, |loader| loader.accent));
    let bound: Vec<String> = around.bound.iter().map(|code| quoted(code)).collect();
    // The engine's mark where the loader shows it, else plain dots: a game that puts its
    // own title on the loader, or shows nothing of the engine's, has no mark in its corner.
    let mark = if page.loader.is_some_and(|loader| loader.title.is_none()) { MARK } else { DOTS };
    text.replace("__CONTROLS_STYLE__", CONTROLS_STYLE)
        .replace("__MANIFEST__", if page.dev { "" } else { MANIFEST })
        .replace("__PAUSE__", if around.pause == Pause::Game { "game" } else { "page" })
        .replace(
            "__LOOK__",
            match around.controls {
                Controls::Stack => "stack",
                Controls::Bar => "bar",
                Controls::None => "none",
            },
        )
        .replace("__BOUND__", &format!("[{}]", bound.join(", ")))
        .replace("__NET__", if around.netted { "true" } else { "false" })
        .replace("__MARK__", mark)
        .replace("__ACCENT__", &accent)
        .replace("__PLAYER__", player)
        .replace("__SAYS__", says)
        .replace("__SOUNDS__", &format!("[{}]", sounds.join(", ")))
        .replace("__KEPT__", kept.as_deref().unwrap_or_default())
        .replace("__TITLE__", &escaped(page.title))
        .replace("__BACKGROUND__", &colour(page.background))
        .replace("__INK__", ink)
        .replace("__LOADER_STYLE__", &style)
        .replace("__SIZES__", &sizes)
        .replace("__FRAME__", &format!("[{}, {}]", page.frame.0, page.frame.1))
        .replace("__FILL__", if page.fill { "true" } else { "false" })
        .replace("__UNDER__", if page.under { "true" } else { "false" })
        .replace("\"__PROJECT__\"", &quoted(page.project))
        .replace("__FILES__", &format!("[{}]", list.join(", ")))
        .replace("__CUT__", &numbered(page.cut))
        .replace("__LATER__", &numbered(page.later))
        // Last: a game's own may hold any word.
        .replacen("__LOADER__", &loader, 1)
}

/// The page's web-app manifest (`manifest.webmanifest`, beside it): a phone that keeps the
/// page on its home screen opens it with no browser around it, on its side or upright as
/// the game is held, in the page's colour.
pub fn web_manifest(page: &WebPage) -> String {
    let colour = quoted(&format!("#{:06x}", page.background & 0xff_ffff));
    let turn = match page.around.landscape {
        Some(true) => "landscape",
        Some(false) => "portrait",
        None => "any",
    };
    format!(
        "{{\"name\": {title}, \"short_name\": {title}, \"start_url\": \".\", \"display\": \"fullscreen\", \"orientation\": \"{turn}\", \"background_color\": {colour}, \"theme_color\": {colour}}}\n",
        title = quoted(page.title)
    )
}

/// The start of the key a page keeps a game's slots under: [`SAVED`] and the game's id on
/// a page given no name, else the page's name, `.save.` and the id.
fn save_key(name: Option<&str>, id: &str) -> String {
    match name {
        None => format!("{SAVED}{id}."),
        Some(name) => format!("{name}.save.{id}."),
    }
}

/// The page's script with its object called `name`: every [`OBJECT`] that stands as a
/// word of its own (not part of `event` or `given`).
fn renamed(script: &str, name: &str) -> String {
    let word = |letter: char| letter.is_ascii_alphanumeric() || letter == '_' || letter == '$';
    let mut out = String::with_capacity(script.len());
    let mut rest = script;
    while let Some(at) = rest.find(OBJECT) {
        let (before, after) = (&rest[..at], &rest[at + OBJECT.len()..]);
        let alone = !before.chars().next_back().is_some_and(word) && !after.chars().next().is_some_and(word);
        out.push_str(before);
        out.push_str(if alone { name } else { OBJECT });
        rest = after;
    }
    out + rest
}

/// Text as a JavaScript string that is safe inside a `<script>` element.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' | '\\' => out.extend(['\\', letter]),
            // `<` is written as an escape so the text can never close the script element.
            letter if letter < ' ' || letter == '<' || letter == '\u{2028}' || letter == '\u{2029}' => {
                out.push_str(&format!("\\u{:04x}", u32::from(letter)));
            }
            letter => out.push(letter),
        }
    }
    out + "\""
}

/// Text as HTML text.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;")
}

/// The element that runs the module `name` of the game's files, its address escaped as the
/// page's `address` does.
fn linked(name: &str) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte);
    let address: String = name
        .bytes()
        .map(|byte| if plain(byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") })
        .collect();
    format!("<script type=\"module\" src=\"game/{address}\"></script>\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page<'a>(title: &'a str, project: &'a str, files: &'a [String]) -> WebPage<'a> {
        let loader = Some(Loader { title: None, accent: 0xd3e5ee, own: None, still: false });
        WebPage {
            title,
            project,
            files,
            later: &[],
            cut: &[],
            sounds: &[],
            saves: None,
            name: None,
            asks: false,
            script: None,
            dev: false,
            frame: (320, 180),
            fill: false,
            under: false,
            background: 0x15171c,
            loader,
            sizes: [
                Sizes { program: 1000, gzipped: 400, rest: 20 },
                Sizes { program: 3000, gzipped: 0, rest: 40 },
            ],
            threaded: None,
            around: Around::default(),
        }
    }

    #[test]
    fn the_page_names_the_game_and_its_files_and_nothing_is_left_to_fill_in() {
        let files = ["game.toml".to_owned(), "levels/one.toml".to_owned()];
        let text = web_page(&page("Demo <1>", "game.toml", &files));
        assert!(text.contains("<title>Demo &lt;1></title>"), "{text}");
        assert!(text.contains("var project = \"game.toml\";"));
        assert!(text.contains("var names = [\"game.toml\", \"levels/one.toml\"];"));
        assert!(text.contains("var sizes = { \"gpu\": [1000, 400, 20], \"gl\": [3000, 0, 40] };"));
        assert!(text.contains("var frame = [320, 180], fill = false, under = false;"));
        assert!(!text.contains("__"), "a placeholder is left");
        assert!(!text.lines().any(|line| line.trim_start().starts_with("//")), "a comment is left");
        assert!(text.ends_with("</html>\n"));
        // `frost.shown` waits for the line the player prints with the game's first picture.
        assert!(text.contains("/^frost_player: first picture at step (\\d+)/"), "{text}");
        assert!(text.contains("frost.shown = new Promise") && text.contains("frost.times[\"ready_ms\"]"));
        assert!(!text.contains("WebSocket"), "a shipped page listens to no server");
        assert!(!text.contains("AudioContext") && !text.contains("player_told"), "no sounds, no sound code");
        // The page keeps one thing in the browser's storage, the site's mute; a game's saves
        // only when it has them.
        assert!(
            !text.contains("kept + slot") && !text.contains("frost.save ="),
            "no saves, no code for them"
        );

        let filling = web_page(&WebPage { fill: true, ..page("Demo", "game.toml", &files) });
        assert!(
            filling.contains("var frame = [320, 180], fill = true, under = false;"),
            "a game that fills: the whole window"
        );
        assert!(filling.contains("viewport-fit=cover") && filling.contains("safe-area-inset-left"));
        assert!(
            filling.contains("orientationchange") && filling.contains("dppx"),
            "turns and densities are heard"
        );
        let dev = web_page(&WebPage { dev: true, ..page("Demo", "game.toml", &files) });
        assert!(dev.contains("new WebSocket(\"ws://\" + location.host + \"/dev\")"));
        assert!(dev.contains("\"script.reload\""));
        assert!(dev.contains("\"files.changed\""), "a saved file is handed to the engine, not a new page");
        assert!(dev.contains("\"game.time\"") && dev.contains("\"game.step\""));
        assert!(
            text.contains("frost.time = ") && text.contains("frost.step = "),
            "a shipped page can be paused by its host"
        );
    }

    #[test]
    fn the_loader_is_the_mark_or_the_game_s_title_or_nothing_and_fetches_nothing() {
        let files = ["game.toml".to_owned()];
        let marked = web_page(&page("Demo", "game.toml", &files));
        assert!(marked.contains("<div id=\"loader\"><svg viewBox=\"0 0 512 512\""), "{marked}");
        assert!(marked.contains("fill=\"currentColor\""), "the mark is drawn in the loader's text colour");
        assert!(marked.contains("background: #15171c; color: #d3e5ee;"));
        assert!(marked.contains("linear-gradient(#d3e5ee, #d3e5ee) 0 0 / calc(100% * var(--loaded, 0))"));

        let loader = Some(Loader { title: Some("Held <Note>"), accent: 0xffec27, own: None, still: false });
        let own = web_page(&WebPage { background: 0xfff1e8, loader, ..page("Held", "game.toml", &files) });
        assert!(own.contains("<div id=\"loader\"><b>Held &lt;Note></b><i class=\"bar\"></i></div>"), "{own}");
        assert!(!own.contains("0 0 512 512"), "a game with a title does not show the engine's mark");
        assert!(own.contains("background: #fff1e8; color: #0a0e13;"), "dark text on a light page");
        assert!(own.contains("linear-gradient(#ffec27, #ffec27)"));

        let none = web_page(&WebPage { loader: None, ..page("Demo", "game.toml", &files) });
        assert!(
            !none.contains("<div id=\"loader\"")
                && !none.contains("0 0 512 512")
                && !none.contains("#loader {"),
            "{none}"
        );
        assert!(
            none.contains("html, body { margin: 0; height: 100%; overflow: hidden; background: #15171c; }")
        );
        // Nothing on any of the pages is fetched from another place: no font, no image; the
        // one link is the page's own manifest, beside it.
        for text in [&marked, &own, &none] {
            let text = text.replace("<link rel=\"manifest\" href=\"manifest.webmanifest\">", "");
            for fetched in ["http://", "https://", "url(", "@import", "<img", "<link", "@font-face"] {
                assert!(!text.contains(fetched), "{fetched}");
            }
        }
    }

    #[test]
    fn a_still_stands_under_the_title_alone_and_a_page_of_the_game_s_own_is_as_it_is() {
        let files = ["game.toml".to_owned()];
        let shown = |title, own, still| {
            let loader = Some(Loader { title, accent: 0xffec27, own, still });
            web_page(&WebPage { loader, ..page("Held", "game.toml", &files) })
        };
        let still = shown(Some("Held"), None, true);
        assert!(still
            .contains("<div id=\"loader\"><i class=\"still\"></i><b>Held</b><i class=\"bar\"></i></div>"));
        assert!(
            still.contains("url(still.jpg) center / contain")
                && still.contains("animation: loading .6s 3s both")
        );
        // A game with no title shows no word and no mark of ours over its picture.
        assert!(shown(None, None, true)
            .contains("<div id=\"loader\"><i class=\"still\"></i><i class=\"bar\"></i></div>"));
        // The game's own: as it is, whatever it holds, with the two parts there to use.
        let words =
            "<style>p { color: red }</style>\n<p>__LATER__ __LOADER__ // BG</p>\n<i class=\"bar\"></i>";
        let own = shown(Some("Held"), Some(words), false);
        assert!(own.contains(&format!("<div id=\"loader\">{words}</div>")), "{own}");
        assert!(own.contains("inset: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left); background: none; }"));
        assert!(!own.contains("url(") && !own.contains("<b>Held") && !own.contains("#loader b {"));
    }

    /// The page's script is put together from several files that share one function's scope: a
    /// name declared in two of them is the last one's everywhere, and only in a game with both.
    #[test]
    fn no_function_of_the_page_is_declared_twice_whatever_the_game_has() {
        let files = ["game.toml".to_owned(), "sfx/hit.wav".to_owned(), "compiled.wasm".to_owned()];
        let whole = WebPage { sounds: &files[1..2], asks: true, ..page("Demo", "game.toml", &files) };
        for text in [web_page(&whole), web_page_csharp(&whole)] {
            let named = |line: &str| {
                let rest = line.strip_prefix("  ")?;
                let rest = rest.strip_prefix("async ").unwrap_or(rest).strip_prefix("function ")?;
                Some(rest.split('(').next()?.to_owned())
            };
            let mut names: Vec<String> = text.lines().filter_map(named).collect();
            assert!(names.len() > 20, "{names:?}");
            names.sort();
            let twice: Vec<_> = names.windows(2).filter(|two| two[0] == two[1]).collect();
            assert!(twice.is_empty(), "{twice:?}");
        }
    }

    #[test]
    fn the_page_s_own_script_is_linked_once_after_the_engine_s() {
        let files = ["game.toml".to_owned()];
        let plain = web_page(&page("Demo", "game.toml", &files));
        assert!(plain.ends_with("})();\n</script>\n</html>\n") && !plain.contains("__SCRIPT__"));
        let own =
            web_page(&WebPage { script: Some("web/my \"page\".js"), ..page("Demo", "game.toml", &files) });
        let line =
            "</script>\n<script type=\"module\" src=\"game/web/my%20%22page%22.js\"></script>\n</html>\n";
        assert!(own.ends_with(line), "{own}");
    }

    #[test]
    fn a_game_with_sounds_gets_the_sound_code_and_its_sounds_by_name() {
        let files = ["game.toml".to_owned(), "sfx/hit.wav".to_owned()];
        let text = web_page(&WebPage { sounds: &files[1..], ..page("Demo", "game.toml", &files) });
        assert!(text.contains("var sounds = [\"sfx/hit.wav\"];"), "{text}");
        assert!(text.contains("window.AudioContext") && text.contains("\"player_told\""));
        assert!(!text.contains("__"), "a placeholder is left");
        assert!(!text.lines().any(|line| line.trim_start().starts_with("//")), "a comment is left");
    }

    #[test]
    fn a_game_that_saves_gets_its_slots_kept_under_its_own_id() {
        let files = ["game.toml".to_owned()];
        let text = web_page(&WebPage { saves: Some("night-signal"), ..page("Demo", "game.toml", &files) });
        assert!(text.contains("var kept = \"frost.save.night-signal.\";"), "{text}");
        assert!(text.contains("localStorage.setItem(kept + slot, ") && text.contains("\"player_save\""));
        assert!(text.contains("if (frost.saves) frost.saves();"));
        assert!(!text.contains("__"), "a placeholder is left");
    }

    /// The page's parts share one scope, so a name one part gives again takes the place of
    /// another part's function or value in silence.
    #[test]
    fn no_part_of_the_page_takes_another_s_name() {
        let files = ["game.toml".to_owned(), "sfx/hit.wav".to_owned()];
        let whole =
            WebPage { sounds: &files[1..], saves: Some("a"), dev: true, ..page("Demo", "game.toml", &files) };
        let text = web_page(&whole);
        // The names one `var` gives: what stands before each `=`, or alone, outside any bracket.
        let given = |line: &str| -> Vec<String> {
            let mut depth = 0;
            let parts = line.split(|c: char| {
                depth += i32::from("([{".contains(c)) - i32::from(")]}".contains(c));
                depth == 0 && c == ','
            });
            let name = |part: &str| part.split(['=', ';']).next().unwrap().trim().to_owned();
            parts.map(name).collect()
        };
        let functions: Vec<String> = text
            .lines()
            .filter_map(|line| Some(line.strip_prefix("  function ")?.split_once('(')?.0.to_owned()))
            .collect();
        assert!(functions.iter().any(|name| name == "here"), "{functions:?}");
        let vars: Vec<String> =
            text.lines().filter_map(|line| line.strip_prefix("  var ")).flat_map(given).collect();
        let mut names: Vec<&String> = functions.iter().chain(&vars).collect();
        names.sort();
        let twice: Vec<&String> = names.windows(2).filter(|two| two[0] == two[1]).map(|two| two[0]).collect();
        assert!(twice.is_empty(), "one name given twice on the page: {twice:?}");
    }

    /// A page given a name carries none of the engine's: not in its object, its
    /// player's files, a save's key, the lines it waits for or a header it sends.
    #[test]
    fn a_page_given_a_name_carries_none_of_the_engine_s_names() {
        let files = ["game.toml".to_owned(), "sfx/hit.wav".to_owned()];
        let named = WebPage {
            name: Some("player"),
            sounds: &files[1..],
            saves: Some("night-signal"),
            asks: false,
            dev: true,
            ..page("Demo", "game.toml", &files)
        };
        let text = web_page(&named);
        assert!(text.contains("var player = window.player = {"), "{text}");
        assert!(text.contains("\"page\": player,"), "the engine finds the page's functions");
        assert!(text.contains("program = player.folder + \"/player.wasm\";"));
        assert!(text.contains("script.src = player.folder + \"/player.js\";"));
        assert!(text.contains("var kept = \"player.save.night-signal.\";"));
        assert!(text.contains("\"player: holding at step \"") && text.contains("\"X-Player-Backend\""));
        assert!(text.contains("/^player: first picture at step "), "{text}");
        assert!(text.contains("player.replay = ") && text.contains("\"player_step_recorded\""));
        assert!(!text.contains("__"), "a placeholder is left");
        // No `frost` that is not inside another word, in any case: `event` and `given` stay.
        let lower = text.to_lowercase();
        let old: Vec<&str> = lower
            .match_indices("frost")
            .filter(|(at, _)| {
                !lower[..*at].chars().next_back().is_some_and(|before| before.is_ascii_lowercase())
            })
            .map(|(at, _)| &lower[at.saturating_sub(20)..(at + 20).min(lower.len())])
            .collect();
        assert_eq!(old, [""; 0]);
        // The game's own words are the game's.
        let games = ["frost.toml".to_owned()];
        let own = web_page(&WebPage { name: Some("player"), ..page("frost", "frost.toml", &games) });
        assert!(
            own.contains("<title>frost</title>") && own.contains("var names = [\"frost.toml\"];"),
            "{own}"
        );
        // With no name, the page is the one it always was.
        let plain = web_page(&WebPage { name: None, ..named });
        assert!(plain.contains("var frost = window.frost = {") && plain.contains("\"/frost_player.wasm\""));
        assert!(
            plain.contains("\"frost_player: holding at step \"") && plain.contains("\"X-Frost-Backend\"")
        );
        assert!(plain.contains("var kept = \"frost.save.night-signal.\";"));
    }

    /// A save's key does not follow the page object's name: renaming the object (the
    /// engine's, or a page's own) loses no player's saves. And the object is swapped for
    /// a name of any length, the engine's names inside other words left alone.
    #[test]
    fn a_save_s_key_is_its_own_word_and_any_name_takes_the_object_s_place() {
        assert_eq!(save_key(None, "night-signal"), format!("{SAVED}night-signal."));
        assert_eq!(save_key(Some("p"), "night-signal"), "p.save.night-signal.");
        let script =
            format!("var {OBJECT} = window.{OBJECT} = {{}}; {OBJECT}.given = event; {OBJECT}_player;");
        for name in ["p", "a_much_longer_name"] {
            assert_eq!(
                renamed(&script, name),
                format!("var {name} = window.{name} = {{}}; {name}.given = event; {OBJECT}_player;")
            );
        }
    }

    #[test]
    fn fusion_is_instantiated_before_the_player_starts_and_uses_its_memory() {
        let files = ["game.toml".to_owned(), "compiled.wasm".to_owned()];
        let text = web_page(&page("Fusion", "game.toml", &files));
        assert!(text.contains("frost.loadFusion = async function (player)"));
        assert!(text.contains("{ env: { memory: memory } }"));
        assert!(text.contains("view.buffer !== memory.buffer"));
        let called = text.find("await frost.loadFusion(instance)").unwrap();
        let started = text.find("done(instance, module)").unwrap();
        assert!(called < started);
        assert!(!text.contains("__"));
        // Only a page whose module asks the engine hands its calls to the player.
        assert!(!text.contains("engine") && !text.contains("frost_cs_"));
        let asks = web_page(&WebPage { asks: true, ..page("Fusion", "game.toml", &files) });
        assert!(asks.contains("Module[\"_frost_cs_call\"]") && asks.contains("Module[\"_frost_cs_math\"]"));
        let given = asks.find("brought = { env: { memory: memory }, engine: {").unwrap();
        assert!(
            given
                < asks
                    .find("WebAssembly.instantiate(files[names.indexOf(\"compiled.wasm\")], brought)")
                    .unwrap()
        );
        assert!(!asks.contains("__"));
    }

    #[test]
    fn only_a_page_for_a_game_in_csharp_names_the_dotnet_runtime() {
        let files = ["game.toml".to_owned(), "main.luau".to_owned(), "compiled.wasm".to_owned()];
        let plain = web_page(&page("Luau", "game.toml", &files));
        for mark in ["dotnet", "loadCsharp", "try_table", "frost.cs", "frost_cs_", "__"] {
            assert!(!plain.contains(mark), "a page for a game in Luau names `{mark}`");
        }
        let csharp = web_page_csharp(&page("C#", "game.toml", &files));
        assert!(csharp.contains("dotnet/_framework/dotnet.js") && csharp.contains("frost.cs = function"));
        // The runtime is started before the game's files are asked for, and waited for
        // before the player starts.
        let started = csharp.find("var dotnetStarted = frost.loadCsharp();").unwrap();
        assert!(started < csharp.find("fetch(address(piece)").unwrap());
        let called = csharp.find("await dotnetStarted;").unwrap();
        assert!(called < csharp.find("done(instance, module)").unwrap());
        // The browser is asked before the first of the game's files is, and for C#'s
        // exceptions before SIMD, so an old one is told the newer versions C# needs.
        let asked = csharp.find("does not take try_table").unwrap();
        assert!(asked < csharp.find("does not take WebAssembly's SIMD").unwrap());
        assert!(asked < csharp.find("fetch(address(piece)").unwrap());
        assert!(!csharp.contains("__"));
    }

    #[test]
    fn every_page_asks_for_simd_before_it_fetches_the_game() {
        let files = ["game.toml".to_owned()];
        for text in
            [web_page(&page("Luau", "game.toml", &files)), web_page_csharp(&page("C#", "game.toml", &files))]
        {
            let asked = text.find("does not take WebAssembly's SIMD").unwrap();
            assert!(asked < text.find("fetch(address(piece)").unwrap());
            assert!(text[..asked].contains("sorry(\"It needs a newer browser: Safari 16.4"));
            assert!(text[..asked].contains("typeof DecompressionStream === \"undefined\""));
        }
    }

    /// What the page does around the game is the project's: who pauses, which controls, the
    /// keys it must leave alone; a page that shows nothing of the engine's has no mark in its
    /// corner; a shipped page names its manifest, a development page does not.
    #[test]
    fn the_page_around_the_game_follows_the_project() {
        let files = ["game.toml".to_owned()];
        let plain = web_page(&page("Demo", "game.toml", &files));
        assert!(
            plain.contains("var pausing = \"page\", look = \"stack\", bound = [], net = false;"),
            "{plain}"
        );
        assert!(plain.contains("id=\"over\"") || plain.contains("over.id = \"over\""));
        assert!(plain.contains("<link rel=\"manifest\" href=\"manifest.webmanifest\">"));
        assert!(plain.contains("apple-mobile-web-app-capable"));
        assert!(plain.contains("<svg viewBox=\"0 0 512 512\""), "the corner's mark is the engine's");
        let bound = ["KeyW".to_owned(), "Escape".to_owned()];
        let around = Around {
            pause: Pause::Game,
            controls: Controls::Bar,
            bound: &bound,
            netted: true,
            relayed: true,
            talks: true,
            landscape: None,
        };
        let own = web_page(&WebPage { around, loader: None, ..page("Demo", "game.toml", &files) });
        assert!(
            own.contains(
                "var pausing = \"game\", look = \"bar\", bound = [\"KeyW\", \"Escape\"], net = true;"
            ),
            "{own}"
        );
        assert!(own.contains(".push(\"--room\", invited[1])") && !plain.contains("--room"), "{own}");
        assert!(own.contains("frost.say = ") && !plain.contains("frost.say"), "{own}");
        assert!(!own.contains("0 0 512 512"), "no loader, nothing of the engine's: no mark");
        let dev = web_page(&WebPage { dev: true, ..page("Demo", "game.toml", &files) });
        assert!(!dev.contains("manifest"), "a development page has no manifest beside it");
        for text in [&plain, &own, &dev] {
            assert!(!text.contains("__"), "a placeholder is left");
            assert!(!text.lines().any(|line| line.trim_start().starts_with("//")), "a comment is left");
        }
        let manifest = web_manifest(&WebPage { around, ..page("Night <Signal>", "game.toml", &files) });
        assert_eq!(
            manifest,
            "{\"name\": \"Night \\u003cSignal>\", \"short_name\": \"Night \\u003cSignal>\", \"start_url\": \".\", \"display\": \"fullscreen\", \"orientation\": \"any\", \"background_color\": \"#15171c\", \"theme_color\": \"#15171c\"}\n"
        );
    }

    /// A page with a title of its own has three dots in its corner, drawn by their stroke as
    /// the other controls are: the rules for the engine's mark, which is filled and opens in
    /// two parts, reach only its group (`#mark g`), which the dots have not. Once they read
    /// `#mark svg { stroke: none }`, and the dots were an empty box.
    #[test]
    fn the_corner_s_dots_are_drawn_and_only_the_mark_is_filled_and_opens() {
        let files = ["game.toml".to_owned()];
        let loader = Some(Loader { title: Some("Held"), accent: 0xd3e5ee, own: None, still: false });
        let own = web_page(&WebPage { loader, ..page("Held", "game.toml", &files) });
        assert!(own.contains(&format!("aria-label=\"Controls\">{DOTS}</button>")), "{own}");
        assert!(!DOTS.contains("<g") && MARK.contains("<g fill=\"currentColor\""));
        for rule in
            CONTROLS_STYLE.lines().flat_map(|line| line.split('}')).filter(|rule| rule.contains("#mark"))
        {
            let selector = rule.split('{').next().unwrap_or_default();
            if rule.contains("stroke: none") || rule.contains("transform: translateY") {
                assert!(selector.contains("#mark g"), "a rule of the mark's reaches the dots: {rule}");
            }
        }
    }

    #[test]
    fn a_file_name_cannot_break_out_of_the_script() {
        let files = ["</script><b>\\".to_owned()];
        let text = web_page(&page("t", "a\"b.toml", &files));
        assert!(text.contains("var project = \"a\\\"b.toml\";"), "{text}");
        assert!(text.contains("var names = [\"\\u003c/script>\\u003cb>\\\\\"];"), "{text}");
    }
}
