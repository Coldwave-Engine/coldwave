  // What the page does around the game (the whole table is `docs/web-page.md`, "Around
  // the game"): the keys, the pointer's lock, the focus, a pause, its panel, the
  // corner's controls, fullscreen and sound. One rule under all of it: a recorded or
  // deterministic run is never touched. The page's pause stops the step clock
  // (`frost.time(0)`), so no step runs while it is up; everything the game is told (keys let
  // go, the pointer held or not, the window away and back) is ordinary input at a step.
  //
  // `[web] pause = "page"` (the default): the page pauses, and the game never sees the
  // pointer go while it does. `"game"`: the game has its own pause and the page draws
  // nothing over it; it lets the pointer and the keys go, the game hears that, and its own
  // RESUME takes the pointer again on its press. A page that drives the clock itself
  // (`frost.drive`, a site's replays) or plays a recording (`?hold`) never pauses.
  var pausing = "__PAUSE__", look = "__LOOK__", bound = __BOUND__, net = __NET__;
  var paused = null, driven = options.has("hold"), played = false, rate = 1;
  var capturing = false, ours = false, escaped = -1e9, gaveUp = false, resuming = false, retry = 0, asking = 0;
  // A development page (`frost dev --web`) does not pause when its window is left: its author
  // is in the editor beside it, watching the game take each save.
  var muted = false, wake = 0, awake = 0, developing = false;
  var touch = matchMedia("(hover: none) and (pointer: coarse)").matches;
  function binds(code) { return bound.indexOf(code) >= 0; }
  function ownsPause() { return pausing === "game" || driven; }
  try { muted = localStorage.getItem("frost.muted") === "1"; } catch (refused) {}

  // The overlay: as large as the canvas and where it is, so the corner's controls and the
  // panel are the game's frame's and follow its size (container queries), not the window's.
  var over = document.createElement("div");
  over.id = "over";
  over.innerHTML = '<div id="paused" role="dialog" aria-modal="true" aria-labelledby="paused-title" hidden><div>' +
    '<b id="paused-title">Paused</b><p></p><button id="resume">Resume</button><nav>' +
    '<button data-do="restart">Restart</button><button data-do="sound">Sound off</button><button data-do="full">Fullscreen</button>' +
    '</nav></div></div><div id="said" aria-live="polite"></div><div id="ask">Click to play</div>' +
    (look === "none" ? "" : '<div id="ctl" class="' + look + '"><button id="mark" aria-expanded="false" aria-label="Controls">__MARK__</button><span>' +
    '<button data-do="pause" aria-label="Pause">' + icon("M9 6v12M15 6v12") + '</button>' +
    '<button data-do="restart" aria-label="Restart">' + icon("M4 12a8 8 0 1 0 2.6-5.9M4 5v4h4") + '</button>' +
    '<button data-do="sound" aria-label="Sound">' + icon("M5 10v4h3l4 3V7L8 10H5zM16 9.5a4 4 0 0 1 0 5") + '</button>' +
    '<button data-do="full" aria-label="Fullscreen">' + icon("M5 9V5h4M19 9V5h-4M5 15v4h4M19 15v4h-4") + '</button></span></div>');
  document.body.appendChild(over);
  function icon(path) { return '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="' + path + '"/></svg>'; }
  function the(selector) { return over.querySelector(selector); }
  var panel = the("#paused"), resumeButton = the("#resume"), said = the("#said"), ctl = the("#ctl");
  var canFull = !!(document.fullscreenEnabled || document.webkitFullscreenEnabled);
  over.querySelectorAll('[data-do="full"]').forEach(function (button) { button.hidden = !canFull; });
  over.querySelectorAll('[data-do="sound"]').forEach(function (button) { button.hidden = !frost.audio; });
  over.querySelectorAll('[data-do="pause"]').forEach(function (button) { button.hidden = ownsPause(); });
  function place() {
    var box = canvas.getBoundingClientRect();
    over.style.left = box.left + "px"; over.style.top = box.top + "px";
    over.style.width = box.width + "px"; over.style.height = box.height + "px";
  }
  function say(words, ms) {
    said.textContent = words; said.className = words ? "on" : "";
    clearTimeout(say.done);
    if (words && ms) say.done = setTimeout(function () { said.className = ""; }, ms);
  }
  function redraw() {
    // A game that wants the pointer and has not got it, with no pause of its own: one press
    // takes it (the press that started the game was too long ago, or the page opened alone).
    // And a game played with others whose page has no keyboard, left or opened behind.
    var ask = ((capturing && !locked() && canLock()) || (net && !touch && !here())) && !paused && !ownsPause() && frost.started;
    over.className = (locked() ? "locked " : "") + (touch ? "touch " : "") + (driven ? "driven " : "") + (ask ? "ask " : "") + (awake ? "" : "idle");
    if (ctl) ctl.querySelector('[data-do="pause"]').setAttribute("aria-pressed", String(!!paused));
    over.querySelectorAll('[data-do="sound"]').forEach(function (button) {
      button.setAttribute("aria-pressed", String(muted));
      if (!button.firstChild || button.firstChild.nodeType === 3) button.textContent = muted ? "Sound on" : "Sound off";
    });
    over.querySelectorAll('[data-do="full"]').forEach(function (button) {
      button.setAttribute("aria-pressed", String(full()));
      if (!button.firstChild || button.firstChild.nodeType === 3) button.textContent = full() ? "Leave fullscreen" : "Fullscreen";
    });
  }
  // The controls sink away two seconds after the pointer last moved, and are gone while the
  // game holds the pointer; a touch screen keeps them, a little faded, where a thumb finds them.
  function woken() {
    awake = 1; redraw(); clearTimeout(wake);
    wake = setTimeout(function () { if (ctl && !ctl.contains(document.activeElement) && !ctl.classList.contains("open") && !paused) { awake = 0; redraw(); } }, 2000);
  }
  ["pointermove", "pointerdown"].forEach(function (kind) { window.addEventListener(kind, function () { if (!locked()) woken(); }, { passive: true }); });
  woken();

  // The pointer's lock, which the game asks for with `input.capture` (`frost.capture`). The
  // browser locks only in answer to a person's press: asked at once while the press that
  // started it still counts (`userActivation`), else at the next press on the game, a press
  // that is then the page's and never the game's (no stray shot on "click to resume").
  function locked() { return document.pointerLockElement === canvas; }
  function activated() { return navigator.userActivation ? navigator.userActivation.isActive : true; }
  function canLock() { return !!canvas.requestPointerLock && !touch && !gaveUp; }
  function lock() {
    if (!capturing || locked() || !canLock() || performance.now() < asking) return;
    asking = performance.now() + 500;
    var asked;
    try { asked = canvas.requestPointerLock({ unadjustedMovement: true }); } catch (no) { return refused(no); }
    if (asked && asked.catch) asked.catch(function (no) {
      if (no && no.name !== "NotSupportedError") return refused(no);
      try { var again = canvas.requestPointerLock(); if (again && again.catch) again.catch(refused); } catch (none) { refused(none); }
    });
  }
  // Refused soon after the person left the lock with Esc: Chrome's wait (1.25 s). The press
  // still counts for a few seconds, so the page asks again on it as the wait ends: one press
  // resumes, a second later, and the person is told why. Refused otherwise (a sandboxed
  // frame, no lock at all here): the page stops asking and says so; the game is told the
  // pointer is not held, as it is, and looks by dragging.
  function refused() {
    asking = 0;
    var now = performance.now();
    if (now - escaped < 3000) {
      say("One moment: the browser gives the mouse back in a second");
      if (paused) resumeButton.textContent = "Ready in a moment";
      clearTimeout(retry);
      retry = setTimeout(function () {
        if (activated()) lock();
        else { say("Ready: click to play", 2500); resumeButton.textContent = "Resume"; }
      }, Math.max(0, escaped + 1300 - now));
      return;
    }
    gaveUp = true;
    say("This page cannot hold the mouse here", 4000);
    if (paused) play();
  }
  document.addEventListener("pointerlockerror", function () { refused(); });
  frost.capture = function (on) {
    capturing = !!on;
    if (!capturing && locked()) { ours = true; document.exitPointerLock(); }
    if (capturing && activated()) lock();
    redraw();
  };
  document.addEventListener("pointerlockchange", function () {
    var held = locked();
    asking = 0;
    if (held) {
      clearTimeout(retry); say("");
      resumeButton.textContent = "Resume";
      if (paused) play();
      captured(1);
      return redraw();
    }
    var page = ours; ours = false;
    // The page's pause stops the clock before the game is told: it never sees a step with
    // the pointer gone. Chrome says the lock went before it says the window did, so which
    // it was (Esc, or the window left) is looked at a moment later.
    if (!page && capturing && !ownsPause() && !paused) pause("escape");
    setTimeout(function () {
      var away = !here();
      if (!page && !away) escaped = performance.now();
      if (paused === "escape" && away) net ? play() : pause("away");
    }, 40);
    letGo();
    captured(0);
    redraw();
  });
  function captured(held) { if (frost.started) Module["ccall"]("player_captured", null, ["number"], [held]); }

  // The page's pause: the clock stops (no step runs, so nothing is recorded), every key is
  // let go, and the panel says why with Resume focused. Resume takes the pointer back first
  // when the game wants it, then the clock runs from the same step.
  var time = frost.time;
  frost.time = function (given) { rate = given; time(given); };
  var drive = frost.drive;
  frost.drive = function (on) { driven = on !== false; if (driven && paused) play(); redraw(); return drive(on); };
  function pause(why) {
    if (ownsPause()) return;
    if (!paused && !net) time(0);
    paused = why;
    letGo();
    if (locked()) { ours = true; document.exitPointerLock(); }
    var words = { escape: "You pressed Esc.", away: "Paused while you were away.", pad: "The controller went." };
    panel.querySelector("p").textContent = words[why] || "";
    panel.querySelector("p").hidden = !words[why];
    panel.hidden = false;
    awake = 1; redraw();
    if (document.hasFocus()) resumeButton.focus({ preventScroll: true });
  }
  function resume() {
    if (!paused) return;
    if (capturing && !locked() && canLock()) { resuming = true; return lock(); }
    play();
  }
  function play() {
    if (!paused) return;
    paused = null; resuming = false;
    panel.hidden = true;
    if (!net) time(rate);
    canvas.focus({ preventScroll: true });
    woken();
  }
  resumeButton.onclick = function (event) { event.stopPropagation(); resume(); };
  panel.addEventListener("pointerdown", function (event) { if (event.target === panel) resume(); });
  over.addEventListener("click", function (event) {
    var button = event.target.closest && event.target.closest("[data-do]");
    if (!button) return;
    var what = button.getAttribute("data-do");
    if (what === "pause") paused ? resume() : pause("button");
    if (what === "restart") { frost.reset(); if (paused) resume(); }
    if (what === "sound") mute(!muted);
    if (what === "full") fullscreen();
    if (what !== "sound") opened(false);
  });
  // The mark opens the controls and they stay open, on a touch screen too, until the mark is
  // pressed again, the game is pressed, or a control is chosen: pause, restart and fullscreen
  // fold them away; sound leaves them open, to be pressed back. A keyboard's focus shows them
  // while it is in them.
  function opened(open) {
    if (!ctl) return;
    ctl.classList.toggle("open", open);
    the("#mark").setAttribute("aria-expanded", String(open));
    woken();
  }
  if (ctl) the("#mark").onclick = function () { opened(!ctl.classList.contains("open")); };

  // Away: the window or the tab left. Every key is let go (no key-up comes back from
  // there), the game is told (`events("away")`, as always), and after the person has
  // played, the page pauses and says so. It never resumes by itself. A game played over a
  // network goes on without the person, so nothing pauses: "Click to play" stands over it
  // until the page has the focus again, and the next key is the game's.
  function here() { return document.hasFocus() && !document.hidden; }
  function letGo() {
    finger = null;
    if (frost.started) Module["ccall"]("player_key", "number", ["string", "number"], ["", 0]);
  }
  function activity() {
    if (frost.started) Module["ccall"]("player_active", null, ["number"], [here() ? 1 : 0]);
    redraw();
    if (here()) return;
    letGo();
    if (played && !paused && !developing && !net) pause("away");
  }
  window.addEventListener("focus", activity);
  window.addEventListener("blur", activity);
  document.addEventListener("visibilitychange", activity);

  // Keys. With Ctrl, Alt or Cmd held a key is the browser's (Ctrl+W, Cmd+Q); F1 to F12 the
  // browser keeps too. While the game plays its keys are its own and none scrolls the page;
  // Tab is the game's only while it holds the pointer, else it moves the focus. F, M, P and
  // Esc are the page's (fullscreen, sound, pause) only when the game binds none of them.
  // While the page's panel is up no key reaches the game.
  var scrolls = ["Space", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "PageUp", "PageDown", "Home", "End"];
  function key(down) {
    return function (event) {
      var code = event.code, modifier = /^(Shift|Control|Alt|Meta)/.test(code);
      if (!frost.started) return;
      // macOS sends no key-up for a key let go while Cmd is held.
      if (down && /^Meta/.test(code)) letGo();
      if (!modifier && (event.metaKey || event.ctrlKey || event.altKey)) return;
      if (down) played = true;
      if (down && !event.repeat && pageKey(event)) return;
      if (paused) return;
      if (code === "Tab" && !(locked() && binds("Tab"))) return;
      var known = Module["ccall"]("player_key", "number", ["string", "number"], [code, down]);
      if ((known || scrolls.indexOf(code) >= 0) && !/^F[0-9]+$/.test(code)) event.preventDefault();
      if (down && code !== "Escape") lock();
    };
  }
  function pageKey(event) {
    var code = event.code, free = !binds(code);
    // Esc in fullscreen, claimed (Keyboard Lock, a top-level page): the page's pause with no
    // wait after it, or the game's own key when it pauses itself.
    if (code === "Escape" && claimed && locked()) {
      event.preventDefault();
      if (ownsPause()) { ours = true; document.exitPointerLock(); return false; }
      pause("escape");
      return true;
    }
    if (paused) {
      if (code === "Escape" && capturing && canLock()) say("Esc cannot take the mouse back: press Enter or click", 2500);
      else if ((code === "Escape" || code === "KeyP") && free) resume();
      else if (code === "KeyF" && free) fullscreen();
      else if (code === "KeyM" && free) mute(!muted);
      else return true;
      event.preventDefault();
      return true;
    }
    if (!free) return false;
    if (code === "KeyF" && canFull) fullscreen();
    else if (code === "KeyM" && frost.audio) mute(!muted);
    else if ((code === "KeyP" || code === "Escape") && !ownsPause()) pause("key");
    else return false;
    event.preventDefault();
    return true;
  }
  window.addEventListener("keydown", key(1));
  window.addEventListener("keyup", key(0));

  // A press on the game. While the game wants the pointer and does not hold it, the press
  // only takes it back. A double-click is fullscreen only in a game that binds no pointer
  // button: in any other its first click is already a press of the game.
  function pressed(event) {
    played = true;
    if (ctl && ctl.classList.contains("open")) opened(false);
    // The page stops a press's own default (no text chosen, no menu), and with it the
    // browser's focusing: so the game's window and canvas are given the focus here, or a
    // page in a frame that had none would hear the press and none of the keys after it.
    try { window.focus(); } catch (refused) {}
    canvas.focus({ preventScroll: true });
    if (event.pointerType === "touch" && !touch) { touch = true; redraw(); }
    if (event.pointerType !== "touch" && capturing && !locked() && canLock() && !paused) {
      event.preventDefault();
      lock();
      return true;
    }
    return false;
  }
  canvas.addEventListener("dblclick", function (event) {
    if (!/Mouse/.test(bound.join(" ")) && canFull && !paused) fullscreen();
  });

  // Fullscreen: the whole page, so the controls come too. In a top-level page Esc is then
  // claimed (Keyboard Lock): a short press pauses with no wait to come back, and holding it
  // leaves fullscreen. In a frame it cannot be: there Esc leaves both at once.
  var claimed = false;
  function full() { return !!(document.fullscreenElement || document.webkitFullscreenElement); }
  function fullscreen() {
    if (full()) return (document.exitFullscreen || document.webkitExitFullscreen).call(document);
    var root = document.documentElement, ask = root.requestFullscreen || root.webkitRequestFullscreen;
    var asked = ask && ask.call(root, { navigationUI: "hide" });
    if (asked && asked.catch) asked.catch(function () { say("This page may not go fullscreen here", 2500); });
  }
  function turned() {
    claimed = false;
    if (full() && navigator.keyboard && navigator.keyboard.lock && window.top === window) {
      navigator.keyboard.lock(["Escape"]).then(function () { claimed = true; }, function () {});
    }
    // A phone's game on its side, where the browser lets a page turn it (Android).
    if (full() && touch && screen.orientation && screen.orientation.lock) screen.orientation.lock(frame[0] >= frame[1] ? "landscape" : "portrait").catch(function () {});
    redraw();
  }
  document.addEventListener("fullscreenchange", turned);
  document.addEventListener("webkitfullscreenchange", turned);

  // Sound: unlocked by the first press (audio.js); M and the controls mute it, and this site
  // remembers that.
  function mute(on) {
    muted = on;
    if (frost.audio && frost.audio.mute) frost.audio.mute(on);
    try { localStorage.setItem("frost.muted", on ? "1" : "0"); } catch (refused) {}
    say(on ? "Sound off" : "Sound on", 1000);
    redraw();
  }
  if (muted && frost.audio && frost.audio.mute) frost.audio.mute(true);

  // A gamepad's Start pauses when the game leaves it free; on the panel A chooses, B
  // resumes and the cross moves along it; a pad that goes pauses, as consoles do.
  var padWas = 0;
  function padded(bits) {
    var went = bits & ~padWas;
    padWas = bits;
    if (!went) return;
    woken();
    if (went & 512 && !binds("PadStart")) return paused ? resume() : pause("button");
    if (!paused) return;
    var items = [resumeButton].concat(Array.prototype.slice.call(panel.querySelectorAll("nav button:not([hidden])")));
    var at = items.indexOf(document.activeElement);
    if (went & 1) (at >= 0 ? items[at] : resumeButton).click();
    if (went & 2) resume();
    if (went & 0x6000) items[Math.max(0, Math.min(items.length - 1, at + (went & 0x2000 ? 1 : -1)))].focus();
  }
  window.addEventListener("gamepaddisconnected", function () { letGo(); if (played && !paused) pause("pad"); });
