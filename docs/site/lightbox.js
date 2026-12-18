// The lightbox: a click on a picture (a figure in a page, a picture's card on the Showcase) opens it
// large over a dimmed page, zooming from where it sat (a fade with reduced motion). Its caption sits
// under it; ← and → (buttons, arrow keys, a swipe) move through its set: a page's figures are one
// set, each Showcase card's pictures another. X, Escape, a click outside or Back closes it, and
// focus goes back to the picture. A picture with a film offers Watch, which opens the film. The
// large picture is the page's own file (a card's `data-large`), fetched only when the lightbox
// opens.
(function () {
  var article = document.querySelector("main article") || document.querySelector("main"); // the landing has no article
  if (!article) return;
  var still = matchMedia("(prefers-reduced-motion: reduce)");

  // The sets, each a list of { el, thumb, src, video, title, line, cmd, watch }.
  var sets = [];
  function add(list) { if (list.length) { list.forEach(function (it) { it.set = list; }); sets.push(list); } }
  document.querySelectorAll(".shelf").forEach(function (ul) {
    add(Array.prototype.filter.call(ul.querySelectorAll("li:not(.demo-live):not(.has-film)"), function (li) {
      return li.querySelector("video, img"); // an item with no picture has nothing to open
    }).map(function (li) {
      var media = li.querySelector("video, img");
      var cmd = li.querySelector("code"), name = li.querySelector("b");
      return { el: li, thumb: media, src: media.poster || media.currentSrc || media.src,
               video: media.tagName === "VIDEO" ? media.getAttribute("src") : "",
               title: name ? name.textContent : "", line: li.dataset.line || "", cmd: cmd ? cmd.textContent : "" };
    }));
  });
  add(Array.prototype.map.call(article.querySelectorAll("img.made-pic"), function (img) {
    var pane = img.closest(".made-pane"), reel = pane && pane.querySelector("[data-reel]");
    var name = pane && document.getElementById(pane.getAttribute("aria-labelledby"));
    return { el: img, thumb: img, src: img.currentSrc || img.src, title: name && name.querySelector("b") ? name.querySelector("b").textContent : "",
             line: img.alt, watch: reel };
  }));
  // A game's card: its picture, then its other pictures (kept hidden on the page), one set.
  article.querySelectorAll(".sc-card").forEach(function (card) {
    var pic = card.querySelector(".sc-pic");
    if (!pic || pic.closest("[data-reel]")) return; // a picture that opens its film
    var name = card.querySelector(".sc-name"), reel = card.querySelector("[data-reel]");
    var title = name ? name.textContent : "";
    var list = [{ el: pic, thumb: pic, src: pic.dataset.large || pic.poster || pic.currentSrc || pic.src, alt: pic.alt || pic.getAttribute("aria-label"), title: title, line: pic.alt || pic.getAttribute("aria-label"), watch: reel }];
    card.querySelectorAll(".sc-stills img").forEach(function (img) {
      list.push({ el: img, thumb: pic, src: img.getAttribute("src"), alt: img.alt, title: title, line: img.alt, watch: reel });
    });
    add(list);
  });
  add(Array.prototype.filter.call(article.querySelectorAll("figure img, img.gvid, .pane-show img"), function (img) {
    return !img.closest(".shelf, .sc-item, .reel-poster, .sc-card, figure.demo, figure.play, a, button, [data-reel]") && !img.classList.contains("film-poster")
      && !img.classList.contains("theme-light"); // a pair's light one opens through its dark one
  }).map(function (img) {
    var cap = img.closest("figure") && img.closest("figure").querySelector("figcaption");
    return { el: img, thumb: img, src: img.currentSrc || img.src, title: "", line: cap ? cap.textContent : img.alt };
  }));
  if (!sets.length) return;

  function icon(path) { return '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="' + path + '"/></svg>'; }
  var box = document.createElement("div");
  box.className = "lightbox";
  box.hidden = true;
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-modal", "true");
  box.innerHTML =
    '<figure class="lb-figure"><div class="lb-stage"><img alt=""><video muted loop playsinline preload="none" aria-hidden="true"></video></div>' +
      '<figcaption class="lb-caption"><span class="lb-count" aria-live="polite"></span><b class="lb-title"></b><span class="lb-line"></span>' +
      '<code class="lb-cmd"></code><button type="button" class="lb-copy">Copy</button>' +
      '<button type="button" class="cw-button lb-watch">Watch</button></figcaption></figure>' +
    '<button type="button" class="lb-btn lb-prev" aria-label="Previous picture (←)">' + icon("M15 5l-7 7 7 7") + '</button>' +
    '<button type="button" class="lb-btn lb-next" aria-label="Next picture (→)">' + icon("M9 5l7 7-7 7") + '</button>' +
    '<button type="button" class="lb-btn lb-close" aria-label="Close (Esc)">' + icon("M6 6l12 12M18 6L6 18") + '</button>';
  document.body.appendChild(box);
  var q = function (s) { return box.querySelector(s); };
  var stage = q(".lb-stage"), img = q(".lb-stage img"), video = q(".lb-stage video");
  var count = q(".lb-count"), title = q(".lb-title"), line = q(".lb-line"), cmd = q(".lb-cmd"), copy = q(".lb-copy");
  var watch = q(".lb-watch"), prev = q(".lb-prev"), next = q(".lb-next"), closeBtn = q(".lb-close");
  var cur = null, pushed = false, then = null;

  function show(it, zoom) {
    cur = it;
    var set = it.set, i = set.indexOf(it);
    var pair = it.el.classList && it.el.classList.contains("theme-dark") && it.el.nextElementSibling;
    img.src = pair && document.documentElement.dataset.theme === "light" ? pair.currentSrc || pair.src : it.src;
    img.alt = it.alt || it.thumb.alt || it.title || "";
    video.hidden = !it.video;
    if (it.video) {
      video.poster = it.src;
      if (video.getAttribute("src") !== it.video) video.src = it.video;
      if (!still.matches) { var p = video.play(); if (p && p.catch) p.catch(function () {}); }
    } else { video.pause(); video.removeAttribute("src"); }
    count.textContent = set.length > 1 ? (i + 1) + " / " + set.length : "";
    title.textContent = it.title; title.hidden = !it.title;
    line.textContent = it.line; line.hidden = !it.line;
    cmd.textContent = it.cmd || ""; cmd.hidden = copy.hidden = !it.cmd;
    watch.hidden = !it.watch;
    if (it.watch) watch.textContent = it.watch.textContent;
    prev.hidden = next.hidden = set.length < 2;
    box.setAttribute("aria-label", (it.title || "Picture") + (set.length > 1 ? ", " + (i + 1) + " of " + set.length : ""));
    if (zoom && !still.matches) {
      // From the picture's place on the page to its place here (FLIP).
      var from = it.thumb.getBoundingClientRect(), to = stage.getBoundingClientRect();
      if (from.width && to.width) {
        stage.style.transition = "none";
        stage.style.transformOrigin = "0 0";
        stage.style.transform = "translate(" + (from.left - to.left) + "px," + (from.top - to.top) + "px) scale(" +
          (from.width / to.width) + "," + (from.height / to.height) + ")";
        void stage.offsetWidth;
        stage.style.transition = "";
        stage.style.transform = "";
      }
    }
  }
  function open(it) {
    then = it.el;
    box.hidden = false;
    document.documentElement.classList.add("lightbox-open");
    void box.offsetWidth;
    box.classList.add("on");
    show(it, true);
    if (!pushed) { history.pushState({ lightbox: true }, ""); pushed = true; }
    closeBtn.focus();
  }
  var pending = null;
  function shut() {
    if (box.hidden) return;
    box.classList.remove("on");
    video.pause(); video.removeAttribute("src"); video.load();
    box.hidden = true;
    document.documentElement.classList.remove("lightbox-open");
    if (pending) { var w = pending; pending = null; setTimeout(function () { w.click(); }, 0); return; }
    if (then) then.focus({ preventScroll: true });
  }
  function close() {
    if (pushed && history.state && history.state.lightbox) history.back(); // popstate shuts it
    else { pushed = false; shut(); }
  }
  window.addEventListener("popstate", function () { if (pushed) { pushed = false; shut(); } });
  function step(d) {
    if (!cur) return;
    var set = cur.set;
    show(set[(set.indexOf(cur) + d + set.length) % set.length], false);
  }

  sets.forEach(function (set) {
    set.forEach(function (it) {
      var el = it.el;
      el.classList.add("lb-open");
      if (el.tagName === "IMG") {
        el.tabIndex = 0;
        el.setAttribute("role", "button");
        el.setAttribute("aria-label", "Enlarge: " + (it.title || el.alt || "picture"));
      }
      el.addEventListener("click", function (e) {
        open(it);
      });
      el.addEventListener("keydown", function (e) {
        if (e.target === el && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); open(it); }
      });
    });
  });

  closeBtn.addEventListener("click", close);
  prev.addEventListener("click", function () { step(-1); });
  next.addEventListener("click", function () { step(1); });
  box.addEventListener("click", function (e) { if (e.target === box || e.target.classList.contains("lb-figure")) close(); });
  watch.addEventListener("click", function () { pending = cur && cur.watch; close(); });
  copy.addEventListener("click", function () {
    if (!navigator.clipboard) return;
    navigator.clipboard.writeText(cmd.textContent).then(function () {
      copy.textContent = "Copied";
      setTimeout(function () { copy.textContent = "Copy"; }, 1400);
    }, function () {});
  });

  // A swipe on a phone moves through the set.
  var x0 = null, y0 = 0;
  stage.addEventListener("pointerdown", function (e) { if (e.pointerType !== "mouse") { x0 = e.clientX; y0 = e.clientY; } });
  stage.addEventListener("pointerup", function (e) {
    if (x0 === null) return;
    var dx = e.clientX - x0, dy = e.clientY - y0;
    x0 = null;
    if (Math.abs(dx) > 48 && Math.abs(dx) > Math.abs(dy) * 1.5) step(dx < 0 ? 1 : -1);
  });
  stage.addEventListener("pointercancel", function () { x0 = null; });

  document.addEventListener("keydown", function (e) {
    if (box.hidden) return;
    if (e.key === "Escape") { e.preventDefault(); close(); }
    else if (e.key === "ArrowLeft") { e.preventDefault(); step(-1); }
    else if (e.key === "ArrowRight") { e.preventDefault(); step(1); }
    else if (e.key === "Tab") { // keep focus inside
      var stops = Array.prototype.filter.call(box.querySelectorAll("button"), function (b) { return !b.hidden && b.offsetParent !== null; });
      var first = stops[0], last = stops[stops.length - 1];
      if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
      else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
      else if (!box.contains(document.activeElement)) { e.preventDefault(); first.focus(); }
    }
  });
})();
