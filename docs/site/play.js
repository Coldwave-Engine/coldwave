/* The games played in a page: the front page's and the docs' (scripts/site makes each
   figure.play from docs/site.toml's `demo`, one markup for both, and this one script plays
   it). No dependencies, nothing fetched until a Play is pressed. */
/* ---------- the games, played in the page ----------
   Each figure.play is the engine's own web export of a game (scripts/site writes each one of
   docs/site.toml's `demo` to its path). Nothing of it is fetched before Play: the press puts the
   export's page in a frame over the poster, a one-pixel line along the frame's bottom edge
   follows the download (the page's frost.received of frost.expected), and the game shows once
   its player has started (frost.started); focus goes into it
   and the line under the frame says the controls. Esc is the game's page's, as in any export
   (docs/web-page.md, "Around the game"): it pauses, and on the panel resumes. The Stop control
   takes the frame away (and the game with it) and gives focus back to Play; pressing another
   game's Play ends this one, so one plays at a time. A browser with neither WebGPU nor
   WebGL2 is told so on the control, which does nothing. The size said is what that browser
   downloads, with gzip: the WebGPU build where there is WebGPU, else the WebGL2 one.
   The page's Play is disabled and says nothing until this script has made it one (`ready`), so
   where the script has not arrived, or never does, the figure is a picture and no dead button.
   A figure with data-needs="pointer" cannot be played by touch alone, and a touch screen is told so on
   its control, which does nothing there.
   Larger, beside Stop while it plays, raises the game over the dimmed page (the lightbox's
   backdrop and close) in its own frame's shape, as large as fits the window; fullscreen is
   the game's own, its controls' (docs/web-page.md). The frame is not moved, since an iframe
   moved in the document loads again: the box it is in is drawn fixed instead, so the game
   goes on as it was. Focus goes into the game; the close, Esc (in the game too, where the
   game's page also pauses, as on any Esc), Back or a press on the backdrop bring it back to
   the card, with focus on Larger.
   A figure with data-whole (the front page's) is large from its Play on, and the same ways
   back end its game: the card is a picture again, with focus on its Play. */
[].forEach.call(document.querySelectorAll('figure.play[data-game]'), function (fig) {
  var name = fig.getAttribute('data-name') || 'The game';
  // The page gives the Play control and the box the game is played in; everything else is
  // taken when the page has it and made here when it has not, so a site's embed written to
  // an older markup keeps working (crates/frost_cli/tests/web/around.rs holds one such).
  var go = fig.querySelector('.play-go'), box = fig.querySelector('.play-box');
  if (!go || !box) return;
  var words = fig.querySelector('figcaption') || fig;
  function part(cls, tag, html, into) {
    var el = fig.querySelector('.' + cls);
    if (el) return el;
    el = document.createElement(tag || 'span');
    el.className = cls;
    if (html) el.innerHTML = html;
    if (into) { el.hidden = true; into.appendChild(el); }
    return el; // a word the page did not show: kept here, shown nowhere
  }
  var line = part('play-line', 'i'), keys = part('play-keys'), size = part('play-size'), word = part('play-word');
  // Larger, its fullscreen word and the close, after the page's words and before its Stop.
  var whole = fig.hasAttribute('data-whole');
  var full = part('play-full', 'span', 'Fullscreen: the mark at the game\'s top right', words);
  var large = part('play-large', 'button', 'Larger <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M7 1.5h3.5V5M5 10.5H1.5V7M10.5 1.5L7 5M1.5 10.5L5 7"/></svg>', words);
  var stop = part('play-stop', 'button', 'Stop', words);
  stop.parentNode.insertBefore(full, stop); stop.parentNode.insertBefore(large, stop);
  var close = part('play-close', 'button', '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18"/></svg>', fig);
  [large, stop, close].forEach(function (b) { b.type = 'button'; });
  close.classList.add('lb-btn', 'lb-close');
  large.setAttribute('aria-label', 'Make ' + name + ' large');
  close.setAttribute('aria-label', 'Back to the page (Esc)');
  var gpu = !!navigator.gpu, gl = 'WebGL2RenderingContext' in window;
  var touch = matchMedia('(hover: none) and (pointer: coarse)').matches;
  fig.classList.add('ready');
  size.textContent = gpu ? fig.getAttribute('data-gpu') : fig.getAttribute('data-gl');
  // A screen with no hover and a coarse pointer is told the game's own touch controls (its
  // figure's by-touch line).
  if (touch) fig.classList.add('touch');
  if (touch && fig.getAttribute('data-needs') === 'pointer') {
    word.textContent = 'Needs a mouse or a gamepad';
    go.disabled = true;
    go.setAttribute('aria-label', name + ' needs a mouse or a gamepad, and cannot be played by touch');
    return;
  }
  if (!gpu && !gl) {
    word.textContent = 'This browser has neither WebGPU nor WebGL2 to play it';
    go.disabled = true;
    go.setAttribute('aria-label', name + ' cannot play in this browser: it has neither WebGPU nor WebGL2');
    return;
  }
  go.disabled = false;
  go.setAttribute('aria-label', 'Play ' + name + ' in your browser, a ' + (gpu ? fig.getAttribute('data-gpu') : fig.getAttribute('data-gl')) + ' download');
  var frame = null, timer = 0, shown = 0, said = word.innerHTML;
  function progress(p) { line.style.width = (Math.max(0, Math.min(1, p)) * 100).toFixed(1) + '%'; }
  function inner() { try { return frame && frame.contentWindow; } catch (e) { return null; } }
  function failed(text) {
    end();
    word.textContent = text + ' Press to try again.';
  }
  function watch() {
    var w = inner(), d = null, f = null;
    try { d = w && w.document; f = w && w.frost; } catch (e) {}
    if (f && f.started) {
      progress(1);
      fig.classList.remove('loading');
      fig.classList.add('playing');
      keys.hidden = false;
      stop.hidden = false;
      large.hidden = whole;
      // Esc in the game, while it is large, brings it back to the card too.
      try { w.addEventListener('keydown', function (e) { if (e.key === 'Escape') shrink(); }, true); } catch (e) {}
      into(w, d);
      return;
    }
    // The export's page counts the bytes that have arrived (frost.received of frost.expected);
    // the frame's line follows them, and creeps while the page has not said yet.
    var said = f && f.expected ? f.received / f.expected : -1;
    shown = said >= 0 ? Math.max(shown, said * 0.97) : Math.min(0.2, shown + (0.2 - shown) * 0.03);
    progress(shown);
    var sorry = d && d.getElementById && d.getElementById('sorry');
    if (sorry) { var why = sorry.querySelector('p'); failed('It did not start: ' + (why ? why.textContent : 'the page said no more.')); return; }
    timer = setTimeout(watch, 100);
  }
  function start() {
    if (frame || go.disabled) return;
    document.dispatchEvent(new CustomEvent('cw-play', { detail: fig }));
    shown = 0; progress(0);
    word.textContent = 'Loading \u00b7 ' + size.textContent.split(' \u00b7 ')[0];
    fig.classList.add('loading');
    // The card's film rests while its game plays (site.js leaves a playing card's film alone).
    [].forEach.call(fig.querySelectorAll('video'), function (v) { v.pause(); });
    frame = document.createElement('iframe');
    frame.className = 'play-frame';
    frame.title = name + ', playing in this page';
    frame.setAttribute('allow', 'autoplay; fullscreen; gamepad');
    frame.src = fig.getAttribute('data-game');
    box.insertBefore(frame, line);
    if (whole) enlarge();
    watch();
  }
  // Focus into the game: its frame, its window and its canvas.
  function into(w, d) {
    frame.focus();
    try { w.focus(); var c = d.getElementById('canvas'); if (c) c.focus(); } catch (e) {}
  }
  var pushed = false;
  function enlarge() {
    if (!frame || fig.classList.contains('large')) return;
    // The game's frame shape is its canvas's, which the export fits to the frame it is in.
    var ratio = 16 / 9, w = inner();
    try { var c = w.document.getElementById('canvas'); if (c && c.clientWidth && c.clientHeight) ratio = c.clientWidth / c.clientHeight; } catch (e) {}
    fig.style.setProperty('--ratio', ratio.toFixed(4));
    fig.classList.add('large');
    document.documentElement.classList.add('game-large');
    large.hidden = true;
    close.hidden = false;
    full.hidden = !(document.fullscreenEnabled || document.webkitFullscreenEnabled);
    if (!pushed) { history.pushState({ gameLarge: true }, ''); pushed = true; }
    // Until the game has started, Esc is heard by the page: focus waits on the close.
    if (!fig.classList.contains('playing')) { close.focus(); return; }
    try { into(w, w.document); } catch (e) { frame.focus(); }
  }
  function shrink(quiet) {
    if (!fig.classList.contains('large')) return;
    fig.classList.remove('large');
    document.documentElement.classList.remove('game-large');
    close.hidden = true;
    full.hidden = true;
    large.hidden = !frame;
    if (pushed) { pushed = false; if (history.state && history.state.gameLarge) history.back(); }
    if (whole && !quiet) { end(); return; }
    if (!quiet && frame) large.focus({ preventScroll: true });
  }
  large.addEventListener('click', enlarge);
  close.addEventListener('click', function () { shrink(); });
  fig.addEventListener('click', function (e) { if (e.target === fig) shrink(); }); // the backdrop
  window.addEventListener('popstate', function () { if (pushed) { pushed = false; shrink(); } });
  document.addEventListener('keydown', function (e) { if (e.key === 'Escape' && fig.classList.contains('large')) { e.preventDefault(); shrink(); } });
  // While it is large, focus stays with the game, its words and its close.
  document.addEventListener('focusin', function (e) { if (fig.classList.contains('large') && !fig.contains(e.target)) close.focus(); });
  function end(quiet) {
    if (!frame) return;
    shrink(true);
    clearTimeout(timer);
    frame.src = 'about:blank';
    frame.remove();
    frame = null;
    fig.classList.remove('loading', 'playing');
    if (!matchMedia('(prefers-reduced-motion: reduce)').matches) [].forEach.call(fig.querySelectorAll('video[data-scene]'), function (v) { var p = v.play(); if (p && p.catch) p.catch(function () {}); });
    word.innerHTML = said;
    keys.hidden = true;
    stop.hidden = true;
    large.hidden = true;
    progress(0);
    if (!quiet) go.focus({ preventScroll: true });
  }
  document.addEventListener('cw-play', function (e) { if (e.detail !== fig) end(true); });
  go.addEventListener('click', start);
  stop.addEventListener('click', function () { end(); });
});
