// Coldwave, the front page. Plain script, no build. Each block stands alone and does
// nothing if its elements are missing, so a band can be removed without touching this file.

(() => {
  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const play = (video) => video.play().catch(() => {});

  // ------------------------------------------------------------------ the header's menu
  // In a narrow window the row of links is a menu: a tap or a key opens and closes it,
  // Escape closes it and gives the button the focus back, and so does following a link.
  const top = $(".top"), menu = top && $(".top-menu", top);
  if (menu) {
    const set = (open) => { top.classList.toggle("open", open); menu.setAttribute("aria-expanded", open); };
    menu.addEventListener("click", () => set(!top.classList.contains("open")));
    document.addEventListener("keydown", (e) => { if (e.key === "Escape" && top.classList.contains("open")) { set(false); menu.focus(); } });
    $(".doors", top).addEventListener("click", (e) => { if (e.target.closest("a")) set(false); });
  }

  // ------------------------------------------------------------------ the hero's film
  // A pick gets a video of its own, laid over the one showing, and fades in only once it
  // has a picture to show: the old place stays whole underneath, so there is no dip to
  // black. With reduced motion nothing plays and a place is its still picture.
  // (The address is `data-film`: the build strips every `data-src` from the page.)
  const film = $("#hero-film");
  if (film) {
    const places = $$(".place");
    let current = $("video", film);
    let coming = null;
    let seen = true;
    if (!still) play(current);

    places.forEach((button) => {
      button.addEventListener("click", () => {
        if (button.getAttribute("aria-pressed") === "true") return;
        places.forEach((b) => b.setAttribute("aria-pressed", b === button));
        coming?.remove(); // an earlier pick that never got its picture
        const video = coming = document.createElement("video");
        video.muted = video.loop = video.playsInline = true;
        video.setAttribute("aria-label", current.getAttribute("aria-label"));
        video.poster = button.dataset.poster;
        video.src = button.dataset.film;
        film.append(video);

        let slow = 0;
        const reveal = () => {
          if (coming !== video) return;
          clearTimeout(slow);
          coming = null;
          current = video;
          // The places under it go once it covers them: when its fade has ended.
          const clear = () => { while (video.previousElementSibling) video.previousElementSibling.remove(); };
          video.addEventListener("transitionend", clear, { once: true });
          void video.offsetWidth; // so that the fade starts from nothing
          video.classList.add("on");
          if (still) clear(); // no fade, so no end of one
        };
        if (still || !seen) { reveal(); return; }
        video.addEventListener("playing", reveal, { once: true });
        video.play().catch(reveal);
        slow = setTimeout(reveal, 2500); // a slow line: show the still picture meanwhile
      });
    });

    if (!still && "IntersectionObserver" in window) {
      new IntersectionObserver(([entry]) => {
        seen = entry.isIntersecting;
        seen ? play(current) : $$("video", film).forEach((v) => v.pause());
      }, { threshold: 0.05 }).observe(film);
    }
  }

  // ------------------------------------------------------------------ tabs
  const tabs = (list, onPick) => {
    const all = $$('[role="tab"]', list);
    const pick = (tab, byHand) => {
      all.forEach((t) => {
        const on = t === tab;
        t.setAttribute("aria-selected", on);
        t.tabIndex = on ? 0 : -1;
      });
      onPick(tab, byHand);
    };
    all.forEach((tab, i) => {
      tab.addEventListener("click", () => pick(tab, true));
      tab.addEventListener("keydown", (e) => {
        if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
        e.preventDefault();
        const next = all[(i + (e.key === "ArrowRight" ? 1 : all.length - 1)) % all.length];
        next.focus();
        pick(next, true);
      });
    });
    return { all, pick };
  };

  // The install line: for you, or for your agent.
  const cmdTabs = $("#cmd-tabs");
  if (cmdTabs) {
    const notes = {
      "tab-you": 'macOS on Apple silicon, or <a href="https://docs.coldwave.sh/start/install">build it from source</a>.',
      "tab-agent": "Paste it into Claude Code, Codex or Cursor.",
    };
    tabs(cmdTabs, (tab) => {
      $("#cmd-text").textContent = tab.dataset.cmd;
      $("#cmdline").setAttribute("aria-labelledby", tab.id);
      $("#cmd-note").innerHTML = notes[tab.id];
      if (!still) [$("#cmd-text"), $("#cmd-note")].forEach((el) => el.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 320, easing: "ease-out" }));
    });
  }

  // The code tile: Luau, or C#.
  $$(".tile.code .seg").forEach((list) => {
    const set = tabs(list, (tab) => {
      set.all.forEach((t) => {
        const pane = document.getElementById(t.getAttribute("aria-controls"));
        if (pane) pane.hidden = t !== tab;
      });
    });
  });

  // How it works: three steps on one desk. It walks through them by itself while it is on
  // screen, until someone picks a step.
  const how = $("#how-tabs");
  if (how) {
    let timer = 0;
    let hands = false;
    const show = (tab) => {
      set.all.forEach((t) => {
        const desk = document.getElementById(t.getAttribute("aria-controls"));
        const on = t === tab;
        desk.hidden = !on;
        desk.classList.remove("play");
        $$("video", desk).forEach((video) => {
          if (on && !still) { video.currentTime = 0; play(video); } else video.pause();
        });
        if (on && !still) { void desk.offsetWidth; desk.classList.add("play"); }
      });
    };
    const stop = () => { clearInterval(timer); timer = 0; how.classList.remove("auto"); };
    const set = tabs(how, (tab, byHand) => {
      if (byHand) { hands = true; stop(); }
      show(tab);
    });
    const pair = $$("video.pair");
    if (pair.length === 2) pair[0].addEventListener("ended", () => pair.forEach((v) => { v.currentTime = 0; play(v); }));
    if (!still && "IntersectionObserver" in window) {
      new IntersectionObserver(([entry]) => {
        if (hands) return;
        if (entry.isIntersecting && !timer) {
          how.classList.add("auto");
          show(set.all.find((t) => t.getAttribute("aria-selected") === "true"));
          timer = setInterval(() => {
            const at = set.all.findIndex((t) => t.getAttribute("aria-selected") === "true");
            set.pick(set.all[(at + 1) % set.all.length], false);
          }, 9000);
        } else if (!entry.isIntersecting) stop();
      }, { threshold: 0.25 }).observe(how);
    }
  }

  // ------------------------------------------------------------------ small things
  // Copy buttons: the icon turns into a tick for a moment. The clipboard may be refused in
  // a frame: then the command is selected instead.
  $$(".copy").forEach((button) => {
    const label = button.getAttribute("aria-label");
    let timer = 0;
    button.addEventListener("click", async () => {
      const source = $(button.dataset.copy);
      if (!source) return;
      let said = "Copied";
      try {
        await navigator.clipboard.writeText(source.textContent.trim());
        button.classList.add("done");
      } catch {
        getSelection().selectAllChildren(source);
        said = "Selected";
      }
      button.setAttribute("aria-label", said);
      clearTimeout(timer);
      timer = setTimeout(() => { button.classList.remove("done"); button.setAttribute("aria-label", label); }, 1600);
    });
  });

  // Films in the reel play only while they are on screen.
  if (!still && "IntersectionObserver" in window) {
    const watch = new IntersectionObserver((entries) => {
      entries.forEach(({ target, isIntersecting }) => (isIntersecting ? play(target) : target.pause()));
    }, { threshold: 0.4 });
    $$("video.loop").forEach((video) => watch.observe(video));
  }

  // The reel: a native scroller, with buttons and the arrow keys.
  const reel = $("#reel");
  if (reel) {
    const by = (dir) => {
      const card = $(".card", reel);
      const stride = card ? card.getBoundingClientRect().width + 16 : reel.clientWidth * 0.8;
      reel.scrollBy({ left: dir * stride, behavior: still ? "auto" : "smooth" });
    };
    $("#reel-prev")?.addEventListener("click", () => by(-1));
    $("#reel-next")?.addEventListener("click", () => by(1));
    reel.addEventListener("keydown", (e) => {
      if (e.key === "ArrowRight") { e.preventDefault(); by(1); }
      if (e.key === "ArrowLeft") { e.preventDefault(); by(-1); }
    });
  }

  // The table on a phone shows Coldwave against one engine: these buttons pick which.
  const vsPick = $("#vs-pick");
  if (vsPick) {
    const buttons = $$("button", vsPick);
    buttons.forEach((button) => button.addEventListener("click", () => {
      buttons.forEach((b) => b.setAttribute("aria-pressed", b === button));
      $("#vs").dataset.col = button.dataset.col;
    }));
  }

  // The compare slider: one range input over two pictures.
  const range = $("#compare-range");
  if (range) {
    const set = () => $("#compare").style.setProperty("--pos", range.value + "%");
    range.addEventListener("input", set);
    set();
  }

  // A little colour for the code tile: comments, strings, numbers, keywords.
  const words = {
    luau: "local function end if then and or not return for in do while else elseif nil true false",
    cs: "using public static class const void double float int if else for return new var bool true false",
  };
  const esc = (text) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  $$("pre[data-lang]").forEach((pre) => {
    const lang = pre.dataset.lang;
    const keys = new Set(words[lang].split(" "));
    const comment = lang === "luau" ? "--[^\\n]*" : "//[^\\n]*";
    const token = new RegExp(`(${comment})|("(?:[^"\\\\]|\\\\.)*")|\\b(\\d+(?:\\.\\d+)?)\\b|\\b([A-Za-z_]\\w*)\\b`, "g");
    const source = pre.textContent;
    let out = "";
    let last = 0;
    for (const m of source.matchAll(token)) {
      out += esc(source.slice(last, m.index));
      const [all, c, s, n, word] = m;
      if (c) out += `<span class="tk-c">${esc(c)}</span>`;
      else if (s) out += `<span class="tk-s">${esc(s)}</span>`;
      else if (n) out += `<span class="tk-n">${n}</span>`;
      else if (keys.has(word)) out += `<span class="tk-k">${word}</span>`;
      else out += esc(all);
      last = m.index + all.length;
    }
    pre.innerHTML = out + esc(source.slice(last));
  });

  // The wall of commands: the ones a first hour uses stay lit.
  const first = new Set(["new", "dev", "check", "test", "export", "mcp"]);
  $$("#cmds li").forEach((li) => li.classList.toggle("hot", first.has(li.textContent)));
})();
