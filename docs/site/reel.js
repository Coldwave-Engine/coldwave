// The reel's player. Without this script every "Watch the reel" is a plain link to the
// video file. With it, the reel opens over a dimmed page in a frame of the video's own
// shape: X, Escape, a click outside or the browser's Back closes it, and closing stops the
// video and its download. Space or K plays and pauses, the arrows seek, F is full screen,
// M is sound. When it ends, an end card offers Replay and the docs. On a phone it goes
// over the whole screen with a large close. Each film has its own address (#watch-caravan): a
// shared link opens it, and Back returns to the page.
(function () {
  var openers = document.querySelectorAll("[data-reel]");
  if (!openers.length || !document.createElement("video").canPlayType) return;
  // Each opener names its video (href), and may name a WebM (data-webm) and a poster
  // (data-poster); the reel's own link finds video/reel.webm and video/reel-poster.webp.
  var file = "", webm = "", poster = "";
  var still = document.querySelector(".reel-poster img");
  var aspect = 16 / 9;

  function icon(path) { return '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="' + path + '"/></svg>'; }
  var PLAY = "M8 5.5v13l11-6.5z", PAUSE = "M7 5h3.5v14H7zM13.5 5H17v14h-3.5z";
  var SOUND = "M4 9.5h3.5L12 5.5v13l-4.5-4H4zM15 8.5a5 5 0 0 1 0 7M17.5 6a8.5 8.5 0 0 1 0 12";
  var MUTED = "M4 9.5h3.5L12 5.5v13l-4.5-4H4zM15.5 9.5l5 5M20.5 9.5l-5 5";
  var FULL = "M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5", CLOSE = "M6 6l12 12M18 6L6 18";

  var box = document.createElement("div");
  box.className = "player";
  box.hidden = true;
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-modal", "true");
  box.setAttribute("aria-label", "The reel");
  box.innerHTML =
    '<div class="player-frame">' +
      '<video playsinline muted preload="none"></video>' +
      '<div class="player-end" hidden><p>Coldwave</p><div class="player-end-actions">' +
        '<button type="button" class="button primary player-replay">Replay</button>' +
        '<a class="button" href="' + (document.body.dataset.root || "") + 'docs/">Read the docs</a></div></div>' +
      '<div class="player-bar">' +
        '<button type="button" class="player-btn player-play" aria-label="Play (K)">' + icon(PLAY) + '</button>' +
        '<input type="range" class="player-seek" min="0" max="1000" value="0" step="1" aria-label="Seek">' +
        '<span class="player-time">0:00 / 0:00</span>' +
        '<button type="button" class="player-btn player-mute" aria-label="Sound on (M)">' + icon(MUTED) + '</button>' +
        '<button type="button" class="player-btn player-full" aria-label="Full screen (F)">' + icon(FULL) + '</button>' +
      '</div>' +
    '</div>' +
    '<button type="button" class="player-btn player-close" aria-label="Close (Esc)">' + icon(CLOSE) + '</button>';
  document.body.appendChild(box);

  var frame = box.querySelector(".player-frame"), video = box.querySelector("video");
  var playBtn = box.querySelector(".player-play"), seek = box.querySelector(".player-seek");
  var time = box.querySelector(".player-time"), muteBtn = box.querySelector(".player-mute");
  var fullBtn = box.querySelector(".player-full"), closeBtn = box.querySelector(".player-close");
  var end = box.querySelector(".player-end"), replay = box.querySelector(".player-replay");
  var opener = null, idle = 0, pushed = false, fromLink = false;
  // A film's address: #watch- and its file's name (#watch-caravan), or data-reel-name.
  function mark(a) { return "watch-" + (a.dataset.reelName || (a.getAttribute("href") || a.dataset.href).split("/").pop().replace(/\.\w+$/, "")); }
  var phone = matchMedia("(pointer: coarse) and (max-width: 900px), (pointer: coarse) and (max-height: 500px)");

  function fit() {
    var w = Math.min(window.innerWidth * 0.92, window.innerHeight * 0.86 * aspect, 1600);
    frame.style.width = Math.round(w) + "px";
    frame.style.aspectRatio = String(aspect);
  }
  function clock(s) { s = Math.max(0, Math.floor(s || 0)); return Math.floor(s / 60) + ":" + ("0" + s % 60).slice(-2); }
  function paint() {
    playBtn.innerHTML = icon(video.paused ? PLAY : PAUSE);
    playBtn.setAttribute("aria-label", video.paused ? "Play (K)" : "Pause (K)");
    muteBtn.innerHTML = icon(video.muted ? MUTED : SOUND);
    muteBtn.setAttribute("aria-label", video.muted ? "Sound on (M)" : "Sound off (M)");
    var d = video.duration || 0;
    seek.value = d ? Math.round(video.currentTime / d * 1000) : 0;
    seek.style.setProperty("--done", (d ? video.currentTime / d * 100 : 0) + "%");
    time.textContent = clock(video.currentTime) + " / " + clock(d);
  }
  function wake() {
    box.classList.remove("idle");
    clearTimeout(idle);
    idle = setTimeout(function () { if (!video.paused) box.classList.add("idle"); }, 2500);
  }
  function play() { end.hidden = true; var p = video.play(); if (p && p.catch) p.catch(function () {}); }
  function toggle() { if (video.paused) play(); else video.pause(); }
  function fullscreen() {
    if (document.fullscreenElement) { document.exitFullscreen(); return; }
    if (frame.requestFullscreen) frame.requestFullscreen().catch(function () {});
    else if (video.webkitEnterFullscreen) video.webkitEnterFullscreen();
  }

  function open(from) {
    opener = from;
    file = (from.getAttribute("href") || from.dataset.href);
    // A phone is sent a smaller file of the same whole film, when there is one.
    if (phone.matches) file = from.dataset.phone || file;
    var reel = /video\/reel\.mp4$/.test(file);
    webm = from.dataset.webm || (reel ? file.replace(/\.mp4$/, ".webm") : "");
    poster = from.dataset.poster || (reel ? file.replace(/\.mp4$/, "-poster.webp") : "");
    aspect = reel && still && still.width && still.height ? still.width / still.height : 16 / 9;
    muteBtn.hidden = from.dataset.sound === "none";
    box.setAttribute("aria-label", from.dataset.title || (from.textContent || "").trim() || "The reel");
    box.classList.toggle("phone", phone.matches);
    fit();
    box.hidden = false;
    document.documentElement.classList.add("player-open");
    if (!pushed && !fromLink) { history.pushState({ reel: true }, "", "#" + mark(from)); pushed = true; }
    video.poster = poster;
    video.muted = true;
    video.src = webm && video.canPlayType('video/webm; codecs="vp9"') ? webm : file;
    play();
    closeBtn.focus();
    wake();
  }
  function shut() {
    if (box.hidden) return;
    video.pause();
    video.removeAttribute("src");
    video.load(); // stops the download
    end.hidden = true;
    box.hidden = true;
    document.documentElement.classList.remove("player-open");
    if (document.fullscreenElement) document.exitFullscreen().catch(function () {});
    paint();
    if (opener) opener.focus();
  }
  function close() {
    if (pushed && history.state && history.state.reel) history.back(); // popstate shuts it
    else {
      // Opened from a shared link: the page stays, without the film's address.
      if (fromLink) { fromLink = false; history.replaceState(history.state, "", location.pathname + location.search); }
      pushed = false; shut();
    }
  }
  window.addEventListener("popstate", function () {
    var a = linked();
    if (a) {
      pushed = !!(history.state && history.state.reel); fromLink = !pushed;
      if (box.hidden || opener !== a) open(a);
    } else { pushed = false; fromLink = false; shut(); }
  });
  function linked() {
    var h = location.hash.slice(1);
    return h && Array.prototype.find.call(openers, function (a) { return mark(a) === h; });
  }

  openers.forEach(function (a) {
    a.addEventListener("click", function (e) {
      if (e.metaKey || e.ctrlKey || e.shiftKey || e.button) return;
      e.preventDefault();
      open(a);
    });
  });
  closeBtn.addEventListener("click", close);
  box.addEventListener("click", function (e) { if (e.target === box) close(); });
  playBtn.addEventListener("click", toggle);
  video.addEventListener("click", toggle);
  muteBtn.addEventListener("click", function () { video.muted = !video.muted; paint(); });
  fullBtn.addEventListener("click", fullscreen);
  seek.addEventListener("input", function () { if (video.duration) { video.currentTime = seek.value / 1000 * video.duration; end.hidden = true; } });
  replay.addEventListener("click", function () { video.currentTime = 0; play(); playBtn.focus(); });
  ["play", "pause", "timeupdate", "durationchange", "volumechange"].forEach(function (n) { video.addEventListener(n, paint); });
  video.addEventListener("loadedmetadata", function () {
    if (video.videoWidth && video.videoHeight) { aspect = video.videoWidth / video.videoHeight; fit(); }
  });
  // A WebM the browser cannot play, or cannot fetch, gives way to the MP4.
  video.addEventListener("error", function () {
    if (!box.hidden && file && /\.webm$/.test(video.currentSrc || "")) { video.src = file; play(); }
  });
  video.addEventListener("ended", function () { end.hidden = false; box.classList.remove("idle"); replay.focus(); });
  document.addEventListener("fullscreenchange", function () {
    box.classList.toggle("full", !!document.fullscreenElement);
  });
  box.addEventListener("pointermove", wake);
  box.addEventListener("focusin", wake);
  window.addEventListener("resize", function () { if (!box.hidden) fit(); });

  document.addEventListener("keydown", function (e) {
    if (box.hidden) return;
    var key = e.key, tag = (e.target.tagName || "").toLowerCase();
    if (key === "Escape") { e.preventDefault(); close(); return; }
    if (key === "Tab") { // keep focus inside the player
      var stops = Array.prototype.filter.call(box.querySelectorAll("button, a, input"), function (el) { return el.offsetParent !== null; });
      var first = stops[0], last = stops[stops.length - 1];
      if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
      else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
      return;
    }
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    if ((key === " " && tag !== "button" && tag !== "a") || key === "k" || key === "K") { e.preventDefault(); toggle(); }
    else if ((key === "ArrowRight" || key === "ArrowLeft") && tag !== "input") {
      e.preventDefault();
      video.currentTime = Math.max(0, Math.min(video.duration || 0, video.currentTime + (key === "ArrowRight" ? 5 : -5)));
    }
    else if (key === "f" || key === "F") { e.preventDefault(); fullscreen(); }
    else if (key === "m" || key === "M") { e.preventDefault(); video.muted = !video.muted; paint(); }
    wake();
  });
  // A shared link to a film opens it over its page.
  var first = linked();
  if (first) { fromLink = true; open(first); }
})();
