// Light or dark, and Luau or C#, before the page paints: the reader's stored choice, else
// dark, the site's first look; else Luau. ?lang=cs in the address chooses C# and is kept. Kept
// in this browser only.
(function () {
  var d = document.documentElement, t = null;
  d.className = "js";
  try { t = localStorage.getItem("cw-theme"); } catch (e) {}
  // A page marked data-night (the front page) is dark whatever was chosen; the choice is kept.
  if (t !== "light" || d.hasAttribute("data-night")) t = "dark";
  d.dataset.theme = t;
  var lang = null, asked = /[?&]lang=(cs|luau)\b/.exec(location.search);
  try { lang = asked ? asked[1] : localStorage.getItem("cw-lang"); if (asked) localStorage.setItem("cw-lang", lang); } catch (e) {}
  d.dataset.lang = lang === "cs" ? "cs" : "luau";
})();
