
(async function () {
  var options = new URLSearchParams(location.search);
  var canvas = document.getElementById("canvas");
  var project = "game.toml";
  var names = ["game.toml", "scene.toml", "setup.luau", "swirl.cs", "art/dot.png", "compiled.wasm"];
  var lines = [];
  var sizes = { "gpu": [2420946, 25636], "gl": [4543339, 37713] };
  var frost = window.frost = { backend: null, lines: lines, started: false, received: 0, expected: 0 };
  var loader = document.getElementById("loader");
  var started;
  frost.ready = new Promise(function (done) { started = done; });

  function arrived(bytes) {
    frost.received += bytes;
    if (loader && frost.expected) {
      loader.querySelector("u").style.width = Math.min(100, 100 * frost.received / frost.expected) + "%";
    }
  }
  function failed(error) {
    if (loader) loader.querySelector("span").textContent = "this game could not be loaded";
    throw error;
  }

  var fixed = /^(\d+)x(\d+)$/.exec(options.get("size") || "");
  if (fixed) {
    canvas.style.width = fixed[1] + "px";
    canvas.style.height = fixed[2] + "px";
  }

  var files = await Promise.all(names.map(function (name) {
    return fetch("game/" + name).then(function (reply) {
      if (!reply.ok) throw new Error("game/" + name + ": " + reply.status);
      return reply.arrayBuffer();
    });
  })).catch(failed);


  frost.loadFusion = async function (player) {
    var memory = Object.values(player.exports).find(function (value) { return value instanceof WebAssembly.Memory; });
    if (!memory) throw new Error("Fusion: the player did not export its memory; export again");
    var made = await WebAssembly.instantiate(files[names.indexOf("compiled.wasm")], { env: { memory: memory } });
    var door = made.instance.exports, view;
    if (!door.frost_count || !door.frost_fresh || !door.frost_step || !door.frost_stopped) throw new Error("Fusion: the module has no script door; export again");
    frost.fusion = function (at) {
      if (!view || view.buffer !== memory.buffer) view = new DataView(memory.buffer);
      var operation = view.getUint32(at + 24, true), answer = 1;
      try {
        if (operation === 0) answer = door.frost_count();
        if (operation === 1) answer = door.frost_fresh(view.getUint32(at, true), view.getUint32(at + 12, true));
        if (operation === 2) answer = door.frost_step(at);
      } catch (error) {
        if (!(error instanceof WebAssembly.RuntimeError)) throw error;
        answer = -(door.frost_stopped() || 1);
      }
      view.setInt32(at + 28, answer, true);
    };
  };

  var device = null;
  if (options.get("backend") !== "gl") {
    try {
      var adapter = navigator.gpu && await navigator.gpu.requestAdapter();
      if (adapter) device = await adapter.requestDevice();
    } catch (error) { device = null; }
  }
  frost.backend = device ? "gpu" : "gl";
  var wasm = sizes[frost.backend][0], rest = sizes[frost.backend][1];
  frost.expected = wasm + rest;
  var game = files.reduce(function (sum, file) { return sum + file.byteLength; }, 0);
  arrived(game);
  if (options.get("backend") === "gpu" && !device) {
    document.title = "No WebGPU in this browser";
    throw new Error("?backend=gpu was asked for, and this browser gave no WebGPU device");
  }

  var frame = [960, 540], fill = false, under = false;
  if (under) document.body.className = "under";
  var probe = document.createElement("div");
  probe.id = "safe";
  document.body.appendChild(probe);
  function insets() {
    var style = getComputedStyle(probe), box = canvas.getBoundingClientRect();
    var pad = function (side) { return parseFloat(style["padding" + side]) || 0; };
    var ratio = window.devicePixelRatio || 1;
    var into = function (inset, gap) { return Math.max(0, Math.round((inset - gap) * ratio)); };
    return [into(pad("Left"), box.left), into(pad("Top"), box.top),
            into(pad("Right"), window.innerWidth - box.right), into(pad("Bottom"), window.innerHeight - box.bottom)];
  }
  function room() {
    var style = getComputedStyle(document.body);
    var pad = function (side) { return parseFloat(style["padding" + side]) || 0; };
    return [Math.max(1, document.body.clientWidth - pad("Left") - pad("Right")),
            Math.max(1, document.body.clientHeight - pad("Top") - pad("Bottom"))];
  }
  function size() {
    if (!fixed) {
      var area = room();
      var scale = Math.min(area[0] / frame[0], area[1] / frame[1]);
      canvas.style.width = Math.max(1, Math.floor(fill ? area[0] : frame[0] * scale)) + "px";
      canvas.style.height = Math.max(1, Math.floor(fill ? area[1] : frame[1] * scale)) + "px";
    }
    var ratio = window.devicePixelRatio || 1;
    canvas.width = Math.max(1, Math.round(canvas.clientWidth * ratio));
    canvas.height = Math.max(1, Math.round(canvas.clientHeight * ratio));
    if (frost.started && under) Module["ccall"]("player_safe", null, ["number", "number", "number", "number"], insets());
    if (frost.started) Module["ccall"]("player_resize", null, ["number", "number"], [canvas.width, canvas.height]);
  }

  function report(line) {
    var path = options.get("report");
    if (!path || path[0] !== "/" || line.indexOf("frost_player: holding at step ") !== 0) return;
    canvas.toBlob(function (picture) {
      var headers = { "X-Frost-Backend": frost.backend, "X-Frost-Lines": encodeURIComponent(lines.join("\n")),
                      "X-Frost-Download": frost.received + " of " + frost.expected + (document.getElementById("loader") ? " loader" : "") };
      if (frost.heard) headers["X-Frost-Sounds"] = frost.heard();
      fetch(path, { method: "POST", body: picture, headers: headers });
    }, "image/png");
  }

  var Module = window.Module = {
    "canvas": canvas,
    "page": frost,
    "preinitializedWebGPUDevice": device,
    "arguments": [project].concat(options.has("hold") ? ["--hold", options.get("hold")] : [],
      options.get("splash") === "0" ? ["--no-splash"] : []),
    "print": function (line) { lines.push(line); console.log(line); report(line); },
    "printErr": function (line) { lines.push(line); console.error(line); },
    "instantiateWasm": function (imports, done) {
      fetch(frost.backend + "/frost_player.wasm").then(function (reply) {
        if (!reply.ok) throw new Error(frost.backend + "/frost_player.wasm: " + reply.status);
        var sent = Number(reply.headers.get("Content-Length")) || wasm;
        if (loader) loader.querySelector("span").textContent = Math.round((sent + rest) / 1024) + " KB";
        var counted = reply.body.pipeThrough(new TransformStream({
          transform: function (chunk, out) { arrived(chunk.length); out.enqueue(chunk); }
        }));
        var response = new Response(counted, { headers: { "Content-Type": "application/wasm" } });
        return WebAssembly.instantiateStreaming(response, imports);
      }).then(async function (made) {
        if (frost.loadFusion) await frost.loadFusion(made.instance);
        done(made.instance, made.module);
      }).catch(failed);
      return {};
    },
    "postRun": function () {
      started(frost);
      requestAnimationFrame(function () {
        if (!loader) return;
        loader.style.pointerEvents = "none";
        loader.style.opacity = 0;
        setTimeout(function () { loader.remove(); loader = null; }, 300);
      });
    },
    "onRuntimeInitialized": function () {
      if (frost.saves) frost.saves();
      frost.started = true;
      activity();
      size();
    }
  };
  frost.readFile = function (pointer, count) {
    var name = new TextDecoder().decode(Module["HEAPU8"].subarray(pointer, pointer + count));
    var at = names.indexOf(name);
    if (at >= 0) hand(name, new Uint8Array(files[at]));
  };
  frost.file = function (name, text) {
    var bytes = typeof text === "string" ? new TextEncoder().encode(text) : text, at = names.indexOf(name);
    if (at < 0) { at = names.length; names.push(name); }
    files[at] = bytes.buffer;
    hand(name, bytes);
  };
  frost.time = function (rate) { Module["ccall"]("player_time", null, ["number", "number"], [rate, 0]); };
  frost.step = function (steps) { Module["ccall"]("player_time", null, ["number", "number"], [-1, steps || 1]); };
  function answer(name, value) {
    var said = Module["ccall"](name, "string", value === undefined ? [] : ["number"], value === undefined ? [] : [value]);
    if (said[0] === "!") throw new Error(said.slice(1));
    var at = said.indexOf(" ");
    return { "step": Number(said.slice(0, at)), "checksum": said.slice(at + 1) };
  }
  frost.checksum = function () { return Module["ccall"]("player_checksum", "string", [], []); };
  frost.drive = function (on) { return answer("player_drive", on === false ? 0 : 1); };
  frost.advance = function (steps) { return answer("player_step", steps === undefined ? 1 : steps); };
  frost.replay = function (steps) { return answer("player_step_recorded", steps === undefined ? 1 : steps); };
  frost.reset = function () { return answer("player_reset"); };
  frost.seek = function (step) { return answer("player_seek", step); };
  function hand(name, bytes, to) {
    var room = Module["ccall"]("player_file_room", "number", ["number"], [bytes.length]);
    Module["HEAPU8"].set(bytes, room);
    Module["ccall"](to || "player_file", null, ["string"], [name]);
  }

  window.addEventListener("resize", size);
  window.addEventListener("orientationchange", size);
  if (window.visualViewport) window.visualViewport.addEventListener("resize", size);
  (function dense() {
    var query = matchMedia("(resolution: " + (window.devicePixelRatio || 1) + "dppx)");
    query.addEventListener("change", function () { size(); dense(); }, { once: true });
  })();
  function key(down) {
    return function (event) {
      var modifier = /^(Shift|Control|Alt|Meta)/.test(event.code);
      if (!frost.started || (!modifier && (event.metaKey || event.ctrlKey || event.altKey))) return;
      var known = Module["ccall"]("player_key", "number", ["string", "number"], [event.code, down]);
      if (known && !/^F[0-9]+$/.test(event.code)) event.preventDefault();
    };
  }
  window.addEventListener("keydown", key(1));
  window.addEventListener("keyup", key(0));
  var buttons = ["MouseLeft", "MouseMiddle", "MouseRight"], finger = null, fingers = {};
  function pointer(down) {
    return function (event) {
      if (!frost.started) return;
      var touch = event.pointerType === "touch";
      var box = canvas.getBoundingClientRect();
      var x = (event.clientX - box.left) / box.width, y = (event.clientY - box.top) / box.height;
      if (touch && (down !== null || fingers[event.pointerId])) {
        var on = down === null ? 1 : down;
        if (on) fingers[event.pointerId] = true; else delete fingers[event.pointerId];
        Module["ccall"]("player_finger", null, ["number", "number", "number", "number"], [event.pointerId, x, y, on]);
        try { if (on) canvas.setPointerCapture(event.pointerId); } catch (gone) {}
      }
      if (touch && finger !== null && finger !== event.pointerId) return;
      if (!touch && down === null && (event.movementX || event.movementY)) {
        var across = canvas.width / box.width, up = canvas.height / box.height;
        Module["ccall"]("player_motion", null, ["number", "number"], [event.movementX * across, event.movementY * up]);
      }
      if (locked()) return asked(event, down);
      Module["ccall"]("player_pointer", null, ["number", "number"], [x, y]);
      if (down === null) return;
      if (touch) finger = down ? event.pointerId : null;
      var button = buttons[event.button];
      if (button) Module["ccall"]("player_key", "number", ["string", "number"], [button, down]);
      event.preventDefault();
      try { if (down) canvas.setPointerCapture(event.pointerId); } catch (gone) {}
    };
  }
  var capturing = false;
  function locked() { return document.pointerLockElement === canvas; }
  function lock() {
    if (!capturing || locked() || !canvas.requestPointerLock) return;
    try {
      var asking = canvas.requestPointerLock({ unadjustedMovement: true });
      if (asking && asking.catch) asking.catch(function () { try { canvas.requestPointerLock(); } catch (no) {} });
    } catch (refused) {}
  }
  function asked(event, down) {
    if (down === null) return;
    var button = buttons[event.button];
    if (button) Module["ccall"]("player_key", "number", ["string", "number"], [button, down]);
    event.preventDefault();
  }
  frost.capture = function (on) {
    capturing = !!on;
    if (!capturing && locked()) document.exitPointerLock();
  };
  document.addEventListener("pointerlockchange", function () {
    if (frost.started) Module["ccall"]("player_captured", null, ["number"], [locked() ? 1 : 0]);
  });
  canvas.addEventListener("pointerdown", lock);
  window.addEventListener("keydown", lock);
  canvas.addEventListener("wheel", function (event) {
    if (!frost.started) return;
    var per = event.deltaMode === 1 ? 1 : event.deltaMode === 2 ? 3 : 0.01;
    Module["ccall"]("player_wheel", null, ["number", "number"], [event.deltaX * per, -event.deltaY * per]);
    event.preventDefault();
  }, { passive: false });
  canvas.addEventListener("pointermove", pointer(null));
  canvas.addEventListener("pointerdown", pointer(1));
  canvas.addEventListener("pointerup", pointer(0));
  canvas.addEventListener("pointercancel", pointer(0));
  canvas.addEventListener("contextmenu", function (event) { event.preventDefault(); });
  var padding = false;
  function pads() {
    var found = navigator.getGamepads ? navigator.getGamepads() : [];
    for (var at = 0; at < 4; at++) {
      var pad = found[at], bits = 0, axes = [0, 0, 0, 0];
      if (pad && pad.connected && pad.mapping === "standard") {
        for (var n = 0; n < 16 && n < pad.buttons.length; n++) if (pad.buttons[n].pressed) bits |= 1 << n;
        for (var a = 0; a < 4 && a < pad.axes.length; a++) axes[a] = pad.axes[a];
      }
      if (frost.started) Module["ccall"]("player_pad", null, ["number", "number", "number", "number", "number", "number"], [at, bits].concat(axes));
    }
    requestAnimationFrame(pads);
  }
  window.addEventListener("gamepadconnected", function () {
    if (!padding) requestAnimationFrame(pads);
    padding = true;
  });
  function activity() {
    if (frost.started) Module["ccall"]("player_active", null, ["number"], [document.hasFocus() && !document.hidden ? 1 : 0]);
  }
  window.addEventListener("focus", activity);
  window.addEventListener("blur", activity);
  document.addEventListener("visibilitychange", activity);
  window.addEventListener("blur", function () {
    finger = null;
    if (frost.started) Module["ccall"]("player_key", "number", ["string", "number"], ["", 0]);
  });

  var script = document.createElement("script");
  script.src = frost.backend + "/frost_player.js";
  script.onload = function () { arrived(rest - game); };
  script.onerror = function () { failed(new Error(script.src + " did not load")); };
  document.body.appendChild(script);
})();
