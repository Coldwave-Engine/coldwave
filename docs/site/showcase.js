// The Showcase's cards (scripts/site_lib/showcase.py makes them from docs/site/showcase.toml).
// Filters, over the cards of the groups placed after them (`.sc-filtered`; a group none of
// whose cards passes is hidden with its heading and words): chips by group (any chip of a group lets a card through; a card needs every group
// with a chip pressed) and a search, applied at once, cards fading in and sliding to their
// places (not with reduced motion); the address keeps them as #playable+2d, in the chips'
// order, so a filtered view can be linked, and Back and a pasted address set them. Without
// this script every card is shown and the filters are not. A film's card plays its small
// film, muted, while it is pointed at or focused; never with reduced motion or a data saver.
// A compare's slider moves its line.
(function () {
  var still = matchMedia("(prefers-reduced-motion: reduce)").matches || (navigator.connection && navigator.connection.saveData);

  // ---- A film's card plays while pointed at; its film is fetched only then.
  function clip(button) {
    var video = button.querySelector("video");
    if (!video) {
      video = document.createElement("video");
      video.muted = true; video.loop = true; video.playsInline = true; video.preload = "auto";
      video.setAttribute("aria-hidden", "true");
      video.src = button.dataset.clip;
      video.addEventListener("playing", function () { video.classList.add("on"); });
      button.insertBefore(video, button.querySelector(".cw-mark"));
    }
    return video;
  }
  function play(button) { if (still) return; var p = clip(button).play(); if (p && p.catch) p.catch(function () {}); }
  function rest(button) { var v = button.querySelector("video"); if (v) { v.pause(); v.classList.remove("on"); } }
  var films = document.querySelectorAll(".sc-media[data-clip]");
  films.forEach(function (b) {
    b.addEventListener("mouseenter", function () { play(b); });
    b.addEventListener("focus", function () { play(b); });
    b.addEventListener("mouseleave", function () { rest(b); });
    b.addEventListener("blur", function () { rest(b); });
  });
  // A touch screen has no pointing: its cards rest on their posters, and a tap opens the film,
  // so a phone scrolling past fetches no film.

  // ---- A compare: the range is the line; a pair's button shows another pair.
  document.querySelectorAll(".cmp").forEach(function (box) {
    var range = box.querySelector(".cmp-range");
    if (!range) return; // a picture with no line: nothing to move
    range.addEventListener("input", function () { box.style.setProperty("--at", range.value + "%"); });
    var pairs = box.parentElement.querySelectorAll(".sc-pair");
    pairs.forEach(function (b) {
      b.addEventListener("click", function () {
        pairs.forEach(function (o) { o.setAttribute("aria-pressed", String(o === b)); });
        box.querySelector(".cmp-before").src = b.dataset.before;
        box.querySelector(".cmp-after").src = b.dataset.after;
        range.setAttribute("aria-label", range.getAttribute("aria-label").replace(/, [^,]*\. The left/, ", " + b.textContent + ". The left"));
      });
    });
  });

  // ---- A split: the two films of one run start together under the compare's line.
  document.querySelectorAll(".sc-split").forEach(function (box) {
    var films = box.querySelectorAll("video"), go = box.querySelector(".sc-split-go");
    if (!films.length || !go) return;
    go.addEventListener("click", function () {
      box.classList.add("playing");
      films.forEach(function (v) { v.preload = "auto"; v.currentTime = 0; var p = v.play(); if (p && p.catch) p.catch(function () {}); });
      var range = box.querySelector(".cmp-range");
      if (range) range.focus();
    });
    films[0].addEventListener("ended", function () { box.classList.remove("playing"); });
  });

  // ---- A small group shows its first row until its "Show all" is pressed; a filter or a
  // search shows every card that passes, and an address that names a card shows its group.
  var folds = Array.prototype.slice.call(document.querySelectorAll(".sc-all-of")).filter(function (row) {
    var button = row.querySelector(".sc-show");
    return button && document.getElementById(button.getAttribute("aria-controls"));
  });
  folds.forEach(function (row) {
    var button = row.querySelector(".sc-show"), grid = document.getElementById(button.getAttribute("aria-controls"));
    row.hidden = false;
    grid.classList.add("sc-fold");
    button.addEventListener("click", function () {
      var open = grid.classList.toggle("sc-fold") === false;
      button.setAttribute("aria-expanded", String(open));
      button.textContent = open ? "Show fewer" : "Show all " + button.dataset.n;
      if (!open) grid.scrollIntoView({ block: "nearest" });
    });
  });
  function unfold(filtered) {
    folds.forEach(function (row) {
      var button = row.querySelector(".sc-show"), grid = document.getElementById(button.getAttribute("aria-controls"));
      if (filtered) grid.classList.remove("sc-fold");
      else if (button.getAttribute("aria-expanded") !== "true") grid.classList.add("sc-fold");
      // A group whose cards all fit in the row shown needs no control.
      var cut = Array.prototype.some.call(grid.children, function (li) { return !li.hidden && getComputedStyle(li).display === "none"; });
      row.hidden = !!filtered || grid.hidden || (!cut && button.getAttribute("aria-expanded") !== "true");
    });
  }
  addEventListener("resize", function () { unfold(document.querySelector(".sc-clear") && !document.querySelector(".sc-clear").hidden); });
  // An address that names a card in a folded group, or a heading inside a closed
  // disclosure, opens it and goes there.
  function reveal() {
    var id = decodeURIComponent(location.hash.slice(1)), el = id && document.getElementById(id);
    if (!el) return;
    var grid = el.closest(".sc-fold");
    if (grid) { var b = document.querySelector('.sc-show[aria-controls="' + grid.id + '"]'); if (b) b.click(); }
    var box = el.closest("details");
    if (box && !box.open) box.open = true;
    if (grid || box) el.scrollIntoView();
  }
  reveal();
  window.addEventListener("hashchange", reveal);

  // ---- The filters.
  var all = document.querySelector(".sc-all");
  if (!all) return;
  var bar = all.querySelector(".sc-filters");
  // The filters need their whole bar: without one of its parts the cards stay as they are.
  if (!bar || !bar.querySelector(".sc-search") || !bar.querySelector(".sc-shown") || !bar.querySelector(".sc-clear")
      || !all.querySelector(".sc-none") || !all.querySelector(".sc-clear-all")) return;
  var grids = Array.prototype.slice.call(document.querySelectorAll(".sc-grid.sc-filtered"));
  // A group's heading and words: the elements before its cards, back to a heading.
  var heads = grids.map(function (g) {
    var list = [], el = g.previousElementSibling;
    while (el && !el.classList.contains("sc-all") && !el.classList.contains("sc-grid")) {
      list.push(el);
      if (/^H[2-4]$/.test(el.tagName)) break;
      el = el.previousElementSibling;
    }
    return list;
  });
  var chips = Array.prototype.slice.call(bar.querySelectorAll(".sc-chip"));
  var search = bar.querySelector(".sc-search"), shown = bar.querySelector(".sc-shown");
  var clear = bar.querySelector(".sc-clear"), none = all.querySelector(".sc-none");
  var names = chips.map(function (c) { return c.dataset.f; });
  var items = [];
  grids.forEach(function (g) {
    Array.prototype.forEach.call(g.children, function (li) {
      items.push({ el: li, tags: li.dataset.tags.split(" "), text: li.textContent.toLowerCase().replace(/\s+/g, " ") });
    });
  });
  var groups = Array.prototype.map.call(bar.querySelectorAll(".sc-group"), function (g) {
    return Array.prototype.map.call(g.querySelectorAll(".sc-chip"), function (c) { return c.dataset.f; });
  });
  var on = {};
  bar.hidden = false;

  function words() { return search.value.toLowerCase().trim().split(/\s+/).filter(Boolean); }
  // Whether an item passes every group but `skip` (a group's chips are counted as if it were open).
  function passes(it, skip, w) {
    for (var g = 0; g < groups.length; g++) {
      if (g === skip) continue;
      var pressed = groups[g].filter(function (f) { return on[f]; });
      if (pressed.length && !pressed.some(function (f) { return it.tags.indexOf(f) >= 0; })) return false;
    }
    return w.every(function (x) { return it.text.indexOf(x) >= 0; });
  }
  function address() {
    var list = names.filter(function (f) { return on[f]; });
    var url = location.pathname + location.search + (list.length ? "#" + list.join("+") : "");
    if (url !== location.pathname + location.search + location.hash) history.replaceState(history.state, "", url);
  }
  function apply(animate) {
    var w = words(), before = new Map(), count = 0;
    var moving = animate && !still;
    if (moving) items.forEach(function (it) { if (!it.el.hidden) before.set(it.el, it.el.getBoundingClientRect()); });
    items.forEach(function (it) {
      var show = passes(it, -1, w);
      if (show) count++;
      if (!show && !it.el.hidden) {
        var stop = it.el.querySelector(".play.playing .play-stop");
        if (stop) stop.click();
        it.el.querySelectorAll("video").forEach(function (v) { v.pause(); });
      }
      it.el.hidden = !show;
    });
    grids.forEach(function (g, n) {
      var empty = !Array.prototype.some.call(g.children, function (li) { return !li.hidden; });
      g.hidden = empty;
      heads[n].forEach(function (el) { el.hidden = empty; });
    });
    groups.forEach(function (fs, g) {
      fs.forEach(function (f) {
        var chip = chips[names.indexOf(f)];
        var n = items.filter(function (it) { return it.tags.indexOf(f) >= 0 && passes(it, g, w); }).length;
        chip.querySelector(".sc-n").textContent = n;
        chip.setAttribute("aria-pressed", String(!!on[f]));
        chip.classList.toggle("sc-empty", !n && !on[f]);
        chip.setAttribute("aria-label", chip.firstChild.textContent.trim() + ", " + n + (on[f] ? ", on" : ""));
      });
    });
    var filtered = names.some(function (f) { return on[f]; }) || w.length;
    unfold(filtered);
    shown.textContent = filtered ? count + " of " + items.length + " shown" : items.length + " shown";
    clear.hidden = !filtered;
    none.hidden = count > 0;
    if (!moving) return;
    // Those that stayed slide from where they were; those that came fade in.
    items.forEach(function (it) {
      if (it.el.hidden) return;
      var was = before.get(it.el), el = it.el;
      el.classList.remove("sc-going");
      if (was) {
        var now = el.getBoundingClientRect(), dx = was.left - now.left, dy = was.top - now.top;
        if (!dx && !dy) return;
        el.style.transform = "translate(" + dx + "px," + dy + "px)";
      } else el.classList.add("sc-come");
    });
    void all.offsetWidth;
    items.forEach(function (it) {
      if (it.el.hidden) return;
      it.el.classList.add("sc-going");
      it.el.classList.remove("sc-come");
      it.el.style.transform = "";
    });
  }
  grids.forEach(function (grid) {
    grid.addEventListener("transitionend", function (e) { if (e.target.parentElement === grid) e.target.classList.remove("sc-going"); });
  });

  // An address of filter names only (#playable+2d) sets them; any other (a heading, a
  // film's #watch-) is left to its own.
  function fromAddress() {
    var parts = decodeURIComponent(location.hash.slice(1)).split("+").filter(Boolean);
    if (location.hash && !parts.every(function (f) { return names.indexOf(f) >= 0; })) return false;
    on = {};
    parts.forEach(function (f) { on[f] = true; });
    return true;
  }
  chips.forEach(function (chip) {
    chip.addEventListener("click", function () {
      on[chip.dataset.f] = !on[chip.dataset.f];
      apply(true);
      address();
    });
  });
  search.addEventListener("input", function () { apply(true); });
  search.addEventListener("keydown", function (e) { if (e.key === "Escape" && search.value) { e.stopPropagation(); search.value = ""; apply(true); } });
  function reset() { on = {}; search.value = ""; apply(true); address(); }
  clear.addEventListener("click", reset);
  all.querySelector(".sc-clear-all").addEventListener("click", function () { reset(); chips[0].focus(); });
  window.addEventListener("hashchange", function () { if (fromAddress()) apply(true); });
  window.addEventListener("popstate", function () { if (fromAddress()) apply(true); });
  // A shared link to a filtered view opens at the cards.
  if (fromAddress() && location.hash) all.scrollIntoView();
  apply(false);
  // On a phone the chips are a strip that scrolls: the first chip pressed is brought into it.
  var first = chips.filter(function (c) { return on[c.dataset.f]; })[0], strip = bar.querySelector(".sc-chips");
  if (first) requestAnimationFrame(function () {
    if (strip.scrollWidth > strip.clientWidth) strip.scrollLeft += first.getBoundingClientRect().left - strip.getBoundingClientRect().left - 24;
  });
})();
