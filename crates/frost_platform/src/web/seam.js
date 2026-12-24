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
  // The code of the room the game plays in, empty for none.
  seam_room__deps: ["$UTF8ToString"],
  seam_room: function (code, length) {
    var page = Module["page"] || globalThis["frost"];
    if (page && page["room"]) page["room"](UTF8ToString(code, length));
  },
  // What the game said to its page (`page.say`): a name and its value as JSON.
  seam_say__deps: ["$UTF8ToString"],
  seam_say: function (name, length, at, count) {
    var page = Module["page"] || globalThis["frost"];
    if (page && page["said"]) page["said"](UTF8ToString(name, length), UTF8ToString(at, count));
  },
  // Lines of datagrams to a relay, by number from 0: each the browser's WebSocket, a
  // binary message a datagram. Nothing of the page's is needed, so any page plays through
  // a relay. A line the network cut is opened again, sooner first, for as long as the game
  // keeps it: what came or went meanwhile is lost, which is all the game sees of it.
  $seamLines: [],
  $seamLine__deps: ["$seamLines"],
  $seamLine: function (line) {
    var socket;
    try {
      socket = line.socket = new WebSocket(line.address);
    } catch (error) {
      // An address this page may not open: `ws:` from a page that came by `https:`.
      console.error(String(error));
      return;
    }
    socket.binaryType = "arraybuffer";
    socket.onopen = function () {
      line.cuts = 0;
    };
    socket.onmessage = function (message) {
      // What a page that is hidden does not take in is dropped, the oldest first.
      if (line.came.length > 255) line.came.shift();
      line.came.push(new Uint8Array(message.data));
    };
    socket.onclose = function () {
      if (line.socket != socket) return;
      line.socket = null;
      setTimeout(function () {
        if (!line.closed && !line.socket) seamLine(line);
      }, Math.min(250 << line.cuts++, 4000));
    };
  },
  seam_line_open__deps: ["$seamLine", "$UTF8ToString"],
  seam_line_open: function (address, length) {
    var line = { address: UTF8ToString(address, length), came: [], cuts: 0, socket: null, closed: false };
    seamLine(line);
    return seamLines.push(line) - 1;
  },
  // 1 when it went. A line that is behind takes no more: old datagrams are worth nothing.
  seam_line_send__deps: ["$seamLines"],
  seam_line_send: function (line, at, length) {
    var socket = seamLines[line].socket;
    if (!socket || socket.readyState != 1 || socket.bufferedAmount > 16384) return 0;
    // A copy: a threaded player's memory is shared, and a WebSocket takes none that is.
    socket.send(HEAPU8.slice(at >>> 0, (at >>> 0) + length));
    return 1;
  },
  // The next datagram, written at `at` where there is room for it: its length, or -1.
  seam_line_next__deps: ["$seamLines"],
  seam_line_next: function (line, at, room) {
    var came = seamLines[line].came.shift();
    if (!came) return -1;
    if (came.length > room) return 0;
    HEAPU8.set(came, at >>> 0);
    return came.length;
  },
  // Opened anew now, whatever the browser thinks of the old one.
  seam_line_again__deps: ["$seamLine", "$seamLines"],
  seam_line_again: function (number) {
    var line = seamLines[number], old = line.socket;
    if (!old) return;
    seamLine(line);
    old.close();
  },
  seam_line_close__deps: ["$seamLines"],
  seam_line_close: function (number) {
    var line = seamLines[number];
    line.closed = true;
    line.came = [];
    if (line.socket) line.socket.close();
  },
  // One of the game's files, asked for by its name (`length` bytes at `name`): the page
  // hands it over at once through `player_file_room` and `player_file`.
  seam_read_file: function (name, length) {
    var page = Module["page"] || globalThis["frost"];
    if (page && page["readFile"]) page["readFile"](name >>> 0, length >>> 0);
  },
});
