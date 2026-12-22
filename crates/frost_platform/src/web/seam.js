// The engine's calls into the page, linked into the player (`--js-library`). Each is a
// function the program imports, so nothing of the engine's is run through `eval` and a
// page's Content-Security-Policy needs no 'unsafe-eval'. Each calls a function of the
// page's object when the page has it (a page carries only the code its game needs:
// `given` with sounds, `save` and `keeps` with saves), with numbers: a text is where its
// bytes are and how many. The page's object is `Module["page"]`; a page from before that
// is found by its global. The names are quoted so the build's minifier leaves them alone.
addToLibrary({
  // Pointer lock asked for (1) or let go (0).
  seam_capture: function (on) {
    var page = Module["page"] || globalThis["frost"];
    if (page && page["capture"]) page["capture"](on);
  },
  // Numbers handed over at once: `count` floats at `at`, and what they are about.
  seam_given__deps: ["$UTF8ToString"],
  seam_given: function (about, length, at, count) {
    var page = Module["page"] || globalThis["frost"];
    if (page && page["given"]) page["given"](UTF8ToString(about, length), at >>> 0, count >>> 0);
  },
  // A Fusion request: eight words at `at`.
  seam_fusion: function (at) {
    var page = Module["page"] || globalThis["frost"];
    if (page && page["fusion"]) page["fusion"](at >>> 0);
  },
  // A request of the page's .NET runtime: twelve words at `at`.
  seam_csharp: function (at) {
    var page = Module["page"] || globalThis["frost"];
    if (page && page["cs"]) page["cs"](at >>> 0);
  },
  // Whether the page has somewhere to keep saves. A page with no code for saves is one.
  seam_keeps: function () {
    var page = Module["page"] || globalThis["frost"];
    return page && page["keeps"] ? (page["keeps"]() ? 1 : 0) : 1;
  },
  // Keep `count` bytes of text at `at` as a slot, or forget the slot (`count` -1).
  seam_save__deps: ["$UTF8ToString"],
  seam_save: function (slot, length, at, count) {
    var page = Module["page"] || globalThis["frost"];
    return page && page["save"] ? (page["save"](UTF8ToString(slot, length), at >>> 0, count) ? 1 : 0) : 1;
  },
  // One buzz in the hand: which of the six kinds.
  seam_haptic: function (kind) {
    var page = Module["page"] || globalThis["frost"];
    if (page && page["haptic"]) page["haptic"](kind);
  },
  // The program has ended.
  seam_stopped: function () {
    var page = Module["page"] || globalThis["frost"];
    if (page && page["stopped"]) page["stopped"]();
  },
  // A frame the page asked to have timed is over, and took this many milliseconds.
  seam_framed: function (milliseconds) {
    var page = Module["page"] || globalThis["frost"];
    if (page && page["framed"]) page["framed"](milliseconds);
  },
  // One of the game's files, asked for by its name (`length` bytes at `name`): the page
  // hands it over at once through `player_file_room` and `player_file`.
  seam_read_file: function (name, length) {
    var page = Module["page"] || globalThis["frost"];
    if (page && page["readFile"]) page["readFile"](name >>> 0, length >>> 0);
  },
});
