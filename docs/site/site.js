// The site's one script: light or dark, the pages menu on a phone, copy buttons, search
// over search-index.js (the same entries as search.json, loaded as a script so the site
// also works opened from files), and the home page's moving parts: the hero film, the
// showcase clips on hover, the terminal that plays when seen, and the game
// that loads only when asked. It fetches nothing from anywhere else.
(function () {
  var root = document.body.dataset.root || "";
  var html = document.documentElement;

  document.querySelectorAll(".theme").forEach(function (button) {
    button.addEventListener("click", function () {
      var dark = html.dataset.theme !== "light";
      html.dataset.theme = dark ? "light" : "dark";
      try { localStorage.setItem("cw-theme", html.dataset.theme); } catch (e) {}
    });
  });

  // On a phone the search is a button: it opens the field across the header.
  var top = document.querySelector(".top"), findOpen = document.querySelector(".find-open");
  function finding(on) {
    top.classList.toggle("finding", on);
    findOpen.setAttribute("aria-expanded", on);
    if (on) document.querySelector(".search input").focus();
  }
  if (findOpen) findOpen.addEventListener("click", function () { finding(!top.classList.contains("finding")); });

  var menu = document.querySelector(".menu");
  menu.addEventListener("click", function () {
    var open = document.body.classList.toggle("open");
    menu.setAttribute("aria-expanded", open);
  });
  document.addEventListener("keydown", function (e) {
    if (e.key !== "Escape" || !document.body.classList.contains("open")) return;
    document.body.classList.remove("open");
    menu.setAttribute("aria-expanded", false);
    menu.focus();
  });

  document.querySelectorAll(".code:not([data-output])").forEach(function (block) {
    var pre = block.querySelector("pre");
    var head = block.querySelector(".code-head");
    if (!head) {
      head = document.createElement("div");
      head.className = "code-head bare";
      block.insertBefore(head, pre);
    }
    var button = document.createElement("button");
    button.className = "copy";
    button.type = "button";
    button.textContent = "Copy";
    button.setAttribute("aria-label", "Copy this code");
    button.addEventListener("click", function () {
      // A file shown in pieces (the Fusion page's) is copied whole.
      var text = Array.from(block.querySelectorAll("pre code"), function (code) { return code.innerText; }).join("\n\n");
      var done = function () {
        button.textContent = "Copied";
        button.classList.add("done");
        setTimeout(function () { button.textContent = "Copy"; button.classList.remove("done"); }, 1400);
      };
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(done, function () {});
      }
    });
    head.appendChild(button);
  });

  // The line about the command's name: shown until the reader dismisses it, once.
  var bar = document.querySelector(".bar-close");
  bar = bar && bar.closest(".bar"); // the front page has other .bar elements (Fusion's bars)
  if (bar) {
    var gone = false;
    try { gone = localStorage.getItem("cw-bar") === "1"; } catch (e) {}
    if (!gone) bar.hidden = false;
    bar.querySelector(".bar-close").addEventListener("click", function () {
      bar.hidden = true;
      try { localStorage.setItem("cw-bar", "1"); } catch (e) {}
    });
  }

  // The sidebar's filter: pages whose name has every word typed; groups open to show them.
  var filter = document.querySelector(".nav .filter");
  if (filter) {
    filter.addEventListener("input", function () {
      var words = filter.value.toLowerCase().split(/\s+/).filter(Boolean);
      document.querySelectorAll(".nav .group").forEach(function (group) {
        var shown = 0;
        group.querySelectorAll("li").forEach(function (li) {
          var name = li.textContent.toLowerCase();
          var match = words.every(function (w) { return name.indexOf(w) >= 0; });
          li.hidden = !match;
          if (match) shown++;
        });
        group.hidden = shown === 0;
        if (words.length && shown) group.open = true;
      });
    });
  }

  // On this page: the section being read is marked as the page scrolls: the last heading
  // above the reading line, or none above the first.
  var tocLinks = document.querySelectorAll(".toc a");
  if (tocLinks.length) {
    var byId = {}, marked = null, queued = false;
    tocLinks.forEach(function (a) { byId[a.getAttribute("href").slice(1)] = a; });
    var heads = Array.prototype.filter.call(document.querySelectorAll("article h2[id]"), function (h) { return byId[h.id]; });
    var spy = function () {
      queued = false;
      var line = Math.min(160, innerHeight * 0.3), now = null;
      for (var i = 0; i < heads.length && heads[i].getBoundingClientRect().top <= line; i++) now = byId[heads[i].id];
      if (innerHeight + scrollY >= document.documentElement.scrollHeight - 2 && heads.length) now = byId[heads[heads.length - 1].id];
      if (now === marked) return;
      if (marked) marked.removeAttribute("aria-current");
      marked = now;
      if (marked) marked.setAttribute("aria-current", "true");
    };
    addEventListener("scroll", function () { if (!queued) { queued = true; requestAnimationFrame(spy); } }, { passive: true });
    spy();
  }

  // Tabs: one pane at a time; arrow keys move between tabs.
  document.querySelectorAll("[role=tablist]").forEach(function (list) {
    var tabs = Array.prototype.slice.call(list.querySelectorAll("[role=tab]"));
    function show(tab, focus) {
      tabs.forEach(function (t) {
        var on = t === tab;
        t.setAttribute("aria-selected", on ? "true" : "false");
        t.tabIndex = on ? 0 : -1;
        var pane = document.getElementById(t.getAttribute("aria-controls"));
        if (pane) pane.hidden = !on;
      });
      if (focus) tab.focus();
    }
    tabs.forEach(function (t, n) {
      t.tabIndex = t.getAttribute("aria-selected") === "true" ? 0 : -1;
      t.addEventListener("click", function () { show(t, false); });
      t.addEventListener("keydown", function (e) {
        if (e.key === "ArrowRight") { e.preventDefault(); show(tabs[(n + 1) % tabs.length], true); }
        if (e.key === "ArrowLeft") { e.preventDefault(); show(tabs[(n + tabs.length - 1) % tabs.length], true); }
      });
    });
  });

  // A game's shelf: a still takes the big picture's place; the first button brings back
  // the moving picture.
  document.querySelectorAll(".made-pane").forEach(function (pane) {
    var video = pane.querySelector(".made-view video"), still = pane.querySelector(".made-still");
    pane.querySelectorAll(".made-shelf button").forEach(function (b) {
      b.addEventListener("click", function () {
        pane.querySelectorAll(".made-shelf button").forEach(function (o) { o.setAttribute("aria-pressed", String(o === b)); });
        if (b.dataset.full) { video.pause(); video.hidden = true; still.src = b.dataset.full; still.alt = b.getAttribute("aria-label").replace(/^Show: /, ""); still.hidden = false; }
        else { still.hidden = true; video.hidden = false; }
      });
    });
  });

  // Luau or C#: one choice for every sample on every page, kept in this browser and in
  // the address (?lang=cs), so a link shows what its sender saw.
  function setLang(lang, keep) {
    html.dataset.lang = lang;
    document.querySelectorAll("[data-set-lang]").forEach(function (b) {
      b.setAttribute("aria-pressed", String(b.dataset.setLang === lang));
    });
    if (!keep) return;
    try { localStorage.setItem("cw-lang", lang); } catch (e) {}
    var url = new URL(location.href);
    if (lang === "cs") url.searchParams.set("lang", "cs"); else url.searchParams.delete("lang");
    history.replaceState(history.state, "", url);
  }
  setLang(html.dataset.lang || "luau", false);
  document.addEventListener("click", function (e) {
    var b = e.target.closest && e.target.closest("[data-set-lang]");
    if (!b) return;
    var top = b.getBoundingClientRect().top;
    setLang(b.dataset.setLang, true);
    // Keep the clicked control where it was: the samples above it change height.
    window.scrollBy(0, b.getBoundingClientRect().top - top);
  });
  // An agent's request says which language the reader writes in.
  document.querySelectorAll(".ways blockquote p:last-of-type").forEach(function (p) {
    var said = document.createElement("span");
    said.className = "lang-cs";
    said.textContent = " Write the scripts in C#.";
    p.appendChild(said);
  });

  // A request to an agent: a button copies it.
  document.querySelectorAll(".ways blockquote").forEach(function (quote) {
    var button = document.createElement("button");
    button.type = "button";
    button.className = "copy-line";
    button.textContent = "Copy";
    button.dataset.copyFrom = "quote";
    quote.appendChild(button);
  });

  // A line to paste: its button copies it.
  document.querySelectorAll(".copy-line").forEach(function (button) {
    button.addEventListener("click", function () {
      if (!navigator.clipboard) return;
      var text = button.dataset.copyFrom === "quote"
        ? button.closest("blockquote").innerText.replace(/\s*Copy(ied)?\s*$/, "").trim()
        : button.dataset.copy;
      navigator.clipboard.writeText(text).then(function () {
        button.textContent = "\u2713 Copied";
        setTimeout(function () { button.textContent = "Copy"; }, 1400);
      }, function () {});
    });
  });

  var still = matchMedia("(prefers-reduced-motion: reduce)").matches
    || (navigator.connection && navigator.connection.saveData);

  // The hero's film plays muted when motion is welcome; otherwise its frames stay.
  document.querySelectorAll("video[data-autoplay]").forEach(function (video) {
    if (still) return;
    video.addEventListener("playing", function () { video.classList.add("on"); });
    video.preload = "auto";
    var tried = video.play();
    if (tried && tried.catch) tried.catch(function () {});
  });

  // On a touch screen there is no pointing: a tile plays while it is well in view.
  if ("IntersectionObserver" in window && !still && matchMedia("(hover: none)").matches) {
    var shown = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        var v = entry.target;
        if (entry.intersectionRatio > 0.6) { var p = v.play(); if (p && p.catch) p.catch(function () {}); }
        else v.pause();
      });
    }, { threshold: [0, 0.6, 1] });
    document.querySelectorAll("[data-hover]").forEach(function (v) { shown.observe(v); });
  }

  // A showcase tile plays its clip while pointed at or focused.
  document.querySelectorAll("[data-hover]").forEach(function (video) {
    var tile = video.closest("a") || video;
    function start() {
      if (still) return;
      var tried = video.play();
      if (tried && tried.catch) tried.catch(function () {});
    }
    function stop() { video.pause(); }
    tile.addEventListener("mouseenter", start);
    tile.addEventListener("focus", start);
    tile.addEventListener("mouseleave", stop);
    tile.addEventListener("blur", stop);
  });

  // A film's poster (`data-poster`) is fetched as it comes near the screen, not with the page.
  var posters = document.querySelectorAll("video[data-poster]");
  function poster(video) { video.poster = video.getAttribute("data-poster"); video.removeAttribute("data-poster"); }
  if ("IntersectionObserver" in window) {
    var near = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) { if (entry.isIntersecting) { poster(entry.target); near.unobserve(entry.target); } });
    }, { rootMargin: "800px 0px" });
    posters.forEach(function (video) { near.observe(video); });
  } else posters.forEach(poster);

  // A film plays by itself, muted, looped and inline, while it is on screen, and rests when
  // it is not, so only the films in view are fetched and decoded. It is told autoplay and
  // muted here, as it starts, since a film fetched with preload="none" waits for a play().
  if ("IntersectionObserver" in window && !still) {
    var scenes = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        var video = entry.target;
        if (entry.isIntersecting && !video.closest(".loading, .playing")) {
          video.muted = true;
          video.autoplay = true;
          video.preload = "auto";
          var tried = video.play();
          if (tried && tried.catch) tried.catch(function () {});
        } else {
          video.autoplay = false;
          video.pause();
        }
      });
    }, { threshold: 0.25 });
    document.querySelectorAll("video[data-scene]").forEach(function (video) { scenes.observe(video); });
  }

  // A demo in a page: a still until it is pressed, then its recorded run plays, with the step it
  // is at. One plays at a time; pressing the film pauses and goes on. Nothing loads before.
  var demos = document.querySelectorAll("figure.demo");
  demos.forEach(function (fig) {
    var go = fig.querySelector(".demo-go"), at = fig.querySelector(".demo-at");
    var steps = +fig.dataset.steps || 0, rate = +fig.dataset.rate || 60, first = +fig.dataset.from || 1, video = null;
    function others() {
      demos.forEach(function (o) { var v = o !== fig && o.querySelector("video"); if (v) v.pause(); });
    }
    function tick() {
      if (!video || !steps) return;
      var step = Math.min(first + steps - 1, first + Math.floor(video.currentTime * rate));
      at.textContent = "step " + step.toLocaleString("en");
    }
    go.addEventListener("click", function () {
      others();
      if (!video) {
        video = document.createElement("video");
        video.muted = true; video.loop = true; video.playsInline = true;
        video.poster = go.querySelector("img").currentSrc || go.querySelector("img").src;
        video.src = fig.dataset.film;
        video.setAttribute("aria-label", go.getAttribute("aria-label").replace("Watch", "Pause or play"));
        go.replaceWith(video);
        fig.classList.add("on");
        video.addEventListener("timeupdate", tick);
        video.addEventListener("click", function () { if (video.paused) { others(); video.play(); } else video.pause(); });
      }
      var p = video.play(); if (p && p.catch) p.catch(function () {});
    });
  });

  // The terminal and the replay lanes play once they come into view.
  var watched = document.querySelectorAll(".terminal, .lanes");
  if ("IntersectionObserver" in window) {
    var seen = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        if (entry.isIntersecting) {
          entry.target.classList.add("seen");
          seen.unobserve(entry.target);
        }
      });
    }, { threshold: 0.35 });
    watched.forEach(function (el) { seen.observe(el); });
  } else {
    watched.forEach(function (el) { el.classList.add("seen"); });
  }

  // The playable game loads only when its button is pressed.
  document.querySelectorAll(".demo-start").forEach(function (link) {
    link.addEventListener("click", function (event) {
      event.preventDefault();
      var frame = document.createElement("iframe");
      frame.src = link.getAttribute("href");
      frame.title = "Cinder, playing in this page";
      frame.allow = "fullscreen; gamepad; autoplay";
      link.replaceWith(frame);
      frame.focus();
    });
  });

  var input = document.querySelector(".search input");
  var list = document.querySelector(".results");
  var chosen = 0;

  function load(then) {
    if (window.CW_SEARCH) return then();
    var script = document.createElement("script");
    script.src = root + "search-index.js";
    script.onload = then;
    document.head.appendChild(script);
  }

  // A word of a query matches where a word of the page starts ("phys" finds "physics"), in
  // the title most, then a heading, the page's line about itself, then its text. Little
  // words are left out, a plural is also its singular, and a few words readers bring from
  // elsewhere also find the site's own (collision: contact). Every word must match; the
  // changelog and the protocol's pages weigh less than the guides.
  var LITTLE = " a an the to of in on for and or with how do does i my me is it its can what from by at as be ";
  var ALSO = { collision: "contact collider", collisions: "contact collider", collide: "contact collider",
    hot: "live", shader: "wgsl material", shaders: "wgsl material", particle: "speck", particles: "speck", save: "snapshot", saving: "snapshot", tilemap: "tile", music: "audio", sound: "audio",
    controller: "gamepad", mobile: "phone", android: "phone", ios: "iphone", publish: "export",
    deploy: "export", ship: "export", gui: "ui", hud: "ui", menu: "ui", prefab: "template", node: "thing",
    gameobject: "thing", entity: "thing", component: "part", raycast: "ray", pathfinding: "path" };
  function flat(s) { return " " + s.toLowerCase().replace(/[^a-z0-9#+]+/g, " ") + " "; }
  function queryWords(q) {
    var all = q.toLowerCase().split(/[^a-z0-9#+.]+/).filter(Boolean);
    var kept = all.filter(function (w) { return LITTLE.indexOf(" " + w + " ") < 0; });
    return kept.length ? kept : all;
  }
  function prepare(entry) {
    if (!entry.f) entry.f = { t: flat(entry.t), h: flat(entry.h.map(function (h) { return h[0]; }).join(" ")), d: flat(entry.d || ""), x: flat(entry.x) };
    return entry.f;
  }
  // A word on every page ("game") says less than a word on a few ("save"): each counts by
  // how few pages have it.
  var rare = {};
  function rarity(w, all) {
    if (!(w in rare)) {
      var n = 0;
      all.forEach(function (e) { var f = prepare(e); if ((f.t + f.h + f.d + f.x).indexOf(" " + w) >= 0) n++; });
      rare[w] = Math.log(1 + all.length / (1 + n));
    }
    return rare[w];
  }
  function score(entry, words, all) {
    var f = prepare(entry), total = 0;
    for (var i = 0; i < words.length; i++) {
      var w = words[i].replace(/\.+$/, ""), best = 0;
      var ways = [[w, 1], [w.length > 3 && /s$/.test(w) ? w.slice(0, -1) : "", 1]].concat((ALSO[w] || "").split(" ").map(function (v) { return [v, 0.7]; }));
      for (var j = 0; j < ways.length; j++) {
        var v = ways[j][0], s = 0;
        if (!v) continue;
        if (f.t.indexOf(" " + v) >= 0) s += 12;
        if (f.h.indexOf(" " + v) >= 0) s += 5;
        if (f.d.indexOf(" " + v) >= 0) s += 3;
        if (f.x.indexOf(" " + v) >= 0) s += 1;
        best = Math.max(best, s * ways[j][1]);
      }
      if (!best) return 0;
      total += best * rarity(w, all);
    }
    if (f.t === flat(words.join(" "))) total *= 1.5;
    var u = entry.u;
    return total * (/^changelog/.test(u) ? 0.35 : /^reference\/protocol\//.test(u) ? 0.6 : /^(reference|agents)\//.test(u) ? 0.85 : /^(start|walk)\//.test(u) ? 1.2 : 1);
  }

  function heading(entry, words) {
    for (var i = 0; i < entry.h.length; i++) {
      var h = entry.h[i][0].toLowerCase();
      if (words.every(function (w) { return h.indexOf(w) >= 0; })) return entry.h[i];
    }
    return null;
  }

  function show() {
    var words = queryWords(input.value);
    list.innerHTML = "";
    if (!words.length) { list.hidden = true; return; }
    var found = window.CW_SEARCH
      .map(function (e) { return { e: e, s: score(e, words, window.CW_SEARCH) }; })
      .filter(function (r) { return r.s > 0; })
      .sort(function (a, b) { return b.s - a.s || a.e.t.localeCompare(b.e.t); })
      .slice(0, 12);
    if (!found.length) {
      list.innerHTML = '<li class="none">Nothing found. Try one word, or the reference pages.</li>';
    }
    found.forEach(function (r, i) {
      var h = heading(r.e, words);
      var a = document.createElement("a");
      var u = r.e.u === "index" ? "" : r.e.u.replace(/(^|\/)index$/, "$1");
      a.href = (root + u || "./") + (h ? "#" + h[1] : "");
      var b = document.createElement("b");
      b.textContent = r.e.t + (h ? " › " + h[0] : "");
      var small = document.createElement("small");
      small.textContent = r.e.s;
      a.appendChild(b);
      a.appendChild(small);
      var li = document.createElement("li");
      li.appendChild(a);
      list.appendChild(li);
      if (i === 0) a.className = "on";
    });
    chosen = 0;
    list.hidden = false;
  }

  input.addEventListener("focus", function () { load(function () {}); });
  input.addEventListener("input", function () { load(show); });
  input.addEventListener("keydown", function (event) {
    var links = list.querySelectorAll("a");
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      if (!links.length) return;
      event.preventDefault();
      links[chosen].className = "";
      chosen = (chosen + (event.key === "ArrowDown" ? 1 : links.length - 1)) % links.length;
      links[chosen].className = "on";
      links[chosen].scrollIntoView({ block: "nearest" });
    } else if (event.key === "Enter" && links.length) {
      location.href = links[chosen].href;
    } else if (event.key === "Escape") {
      list.hidden = true;
      input.blur();
      if (top.classList.contains("finding")) { finding(false); findOpen.focus(); }
    }
  });
  document.addEventListener("keydown", function (event) {
    if (event.key === "/" && document.activeElement !== input) {
      event.preventDefault();
      input.focus();
    }
  });
  document.addEventListener("click", function (event) {
    if (!event.target.closest(".search")) list.hidden = true;
  });
})();

// A game playing live in the page (docs/site/parts/live-*.html): the engine's own web
// export in a frame of the same site, started when the figure comes into view (or by its
// button when motion is reduced), stepped by the page one step a frame through the
// player's `frost.advance`, and started again from step 0 after `data-loop` steps. Each
// step's checksum is shown, and from the second time round the page says whether it is
// the one the same step had before. Paused off-screen. No WebGPU and no WebGL2: the
// picture stays, with a line that says why.
(function () {
  var figures = document.querySelectorAll("figure.live[data-live]");
  if (!figures.length) return;
  var still = window.matchMedia && matchMedia("(prefers-reduced-motion: reduce)").matches;
  function canDraw() {
    if (navigator.gpu) return true;
    try { return !!document.createElement("canvas").getContext("webgl2"); } catch (e) { return false; }
  }
  function pad(n) { var s = String(n); while (s.length < 3) s = "0" + s; return s; }
  figures.forEach(function (figure) {
    var box = figure.querySelector(".live-box"), go = figure.querySelector(".live-go");
    var stepEl = figure.querySelector(".live-step"), sumEl = figure.querySelector(".live-sum"), sameEl = figure.querySelector(".live-same");
    var loop = Number(figure.getAttribute("data-loop")) || 360;
    var frame = null, player = null, seen = {}, round = 0, inView = false, raf = 0, started = false;
    function show(at) {
      stepEl.textContent = pad(at.step);
      sumEl.textContent = at.checksum;
      if (round > 0 && seen[at.step]) {
        var same = seen[at.step] === at.checksum;
        sameEl.textContent = same ? "same as last time" : "differs";
        sameEl.className = "live-same " + (same ? "yes" : "no");
      }
      seen[at.step] = at.checksum;
    }
    function tick() {
      raf = 0;
      if (!player || !inView || document.hidden) return;
      try {
        var at = player.advance(1);
        if (at.step >= loop) { at = player.reset(); round++; }
        show(at);
      } catch (e) { return; }
      raf = requestAnimationFrame(tick);
    }
    function run() { if (!raf && player && inView && !document.hidden) raf = requestAnimationFrame(tick); }
    function start() {
      if (started) return;
      started = true;
      if (go) go.hidden = true;
      if (!canDraw()) { figure.classList.add("no-player"); return; }
      frame = document.createElement("iframe");
      frame.className = "live-frame";
      frame.title = "The game, running in this page";
      frame.setAttribute("tabindex", "-1");
      frame.src = figure.getAttribute("data-live");
      box.appendChild(frame);
      var tries = 0;
      (function wait() {
        var w = null;
        try { w = frame.contentWindow && frame.contentWindow.frost; } catch (e) {}
        if (w && w.started) {
          try { w.drive(true); show(w.reset()); } catch (e) { return; }
          player = w;
          figure.classList.add("playing");
          run();
          return;
        }
        if (++tries < 400) setTimeout(wait, 50);
      })();
    }
    if ("IntersectionObserver" in window) {
      new IntersectionObserver(function (entries) {
        inView = entries[0].isIntersecting;
        if (inView && !still) start();
        run();
      }, { threshold: 0.3 }).observe(figure);
    } else { inView = true; }
    document.addEventListener("visibilitychange", run);
    if (go) {
      go.hidden = !still;
      go.addEventListener("click", function () { inView = true; start(); });
    }
  });
})();

// One loop at each stage (the Fusion page): a band joins a group's lines from pane to pane,
// and pointing at a group dims the others.
for (const fig of document.querySelectorAll(".fz-stages")) {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("aria-hidden", "true");
  fig.prepend(svg);
  const panes = [...fig.querySelectorAll(".code")];
  const span = (pane, g) => {
    const rows = [...pane.querySelectorAll(`.g[data-g="${g}"]`)].map((row) => row.getBoundingClientRect());
    return rows.length ? [Math.min(...rows.map((r) => r.top)), Math.max(...rows.map((r) => r.bottom))] : null;
  };
  const draw = () => {
    const box = fig.getBoundingClientRect();
    svg.replaceChildren();
    for (let n = 0; n + 1 < panes.length; n++) {
      const a = panes[n].getBoundingClientRect(), b = panes[n + 1].getBoundingClientRect();
      if (b.left <= a.right) return;
      const x0 = a.right - box.left, x1 = b.left - box.left, mid = (x0 + x1) / 2;
      for (const g of [1, 2, 3, 4]) {
        const from = span(panes[n], g), to = span(panes[n + 1], g);
        if (!from || !to) continue;
        const [t0, b0, t1, b1] = [from[0], from[1], to[0], to[1]].map((y) => y - box.top);
        const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
        path.setAttribute("d", `M${x0},${t0} C${mid},${t0} ${mid},${t1} ${x1},${t1} L${x1},${b1} C${mid},${b1} ${mid},${b0} ${x0},${b0} Z`);
        path.style.setProperty("--c", `var(--g${g})`);
        path.dataset.g = g;
        svg.append(path);
      }
    }
  };
  const point = (g) => {
    for (const part of fig.querySelectorAll("[data-g]")) part.classList.toggle("dim", !!g && part.dataset.g !== g);
  };
  fig.addEventListener("pointerover", (event) => point(event.target.closest?.(".g")?.dataset.g));
  fig.addEventListener("pointerleave", () => point(null));
  new ResizeObserver(draw).observe(fig);
  document.fonts?.ready.then(draw);
  draw();
}
