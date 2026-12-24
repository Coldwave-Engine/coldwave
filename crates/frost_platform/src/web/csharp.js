// A game in C#: a prototype. The game's scripts run in a .NET runtime loaded beside the
// player (dotnet/_framework/, as `dotnet publish` wrote it), which has a memory of its
// own. The player asks through one door, `frost.cs` (frost_script's `dotnet.rs`'s `page` says
// what each of its twelve words is), and this copies what a step is lent into the
// runtime's memory, calls the runtime, and copies back what a script may have written.
// The script's calls of the engine come out through the module `engine` and go to the
// player with their buffers copied the other way.
//
// Only .NET's public page API is used: `dotnet.create()`, `getAssemblyExports`,
// `setModuleImports` and `localHeapViewU8`. Nothing here names the runtime under it.
//
// A call that reads the world's columns (`READS`) must find what the step's spans wrote
// so far, as it does on a desktop, where the spans are the world's own memory: before
// such a call the columns are copied back.
  frost.loadCsharp = async function () {
    var began = performance.now();
    var loaded = await import(new URL("dotnet/_framework/dotnet.js", location.href).href);
    var runtime = await loaded["dotnet"]["create"]();
    var cs = (await runtime["getAssemblyExports"]("Scripts"))["Coldwave"]["Shipped"]["Exports"];
    var heap = function () { return runtime["localHeapViewU8"](); };
    // A script saved under `frost dev --web`, compiled for this runtime: loaded beside the
    // game's (`Web.cs`'s `Load`, in a development page only), its number or -1.
    frost.csLoad = function (name, stamp, assembly) {
      var began = performance.now(), number = cs["Load"](assembly, name, stamp);
      if (number < 0) console.error("frost_dev: " + name + " was not loaded: " + cs["Failure"]());
      else console.log("frost_dev: loaded " + name + " in " + (performance.now() - began).toFixed(1) + " ms");
      return number;
    };
    // Get, Placed, GroundAt, Bone, ScreenProject and ScreenRay, by their numbers in `Calls`.
    var READS = { 3: 1, 26: 1, 51: 1, 58: 1, 59: 1, 60: 1 }, live = null;
    var stats = frost.csharp = { ready: performance.now() - began, steps: 0, copy: 0, run: 0, calls: 0, bytes: 0 };
    runtime["setModuleImports"]("engine", {
      // The script API's one function: its numbers, texts and lengths go to the player's
      // memory, and the numbers and the text of the answer come back.
      "call": function (op, numbers, texts, lengths, many, back, space, line) {
        if (live && READS[op]) live();
        var M = heap(), units = 0, at;
        var counts = new Int32Array(M.buffer, lengths, many);
        for (at = 0; at < many; at++) units += counts[at];
        var base = Module["_frost_cs_room"](128 + many * 4 + units * 2 + space * 2), P = Module["HEAPU8"];
        var pLengths = base + 128, pTexts = pLengths + many * 4, pBack = pTexts + units * 2;
        P.set(M.subarray(numbers, numbers + 128), base);
        if (many) P.set(M.subarray(lengths, lengths + many * 4), pLengths);
        if (units) P.set(M.subarray(texts, texts + units * 2), pTexts);
        var said = Module["_frost_cs_call"](op, base, pTexts, pLengths, many, back ? pBack : 0, space, line);
        P = Module["HEAPU8"];
        M = heap();
        M.set(P.subarray(base, base + 128), numbers);
        if (back && said > 0) M.set(P.subarray(pBack, pBack + Math.min(said, space) * 2), back);
        stats.calls++;
        return said;
      },
      // ABI v2's reads by a handle. They see what the step's spans wrote so far, as above.
      "read": function (which, place, uses, handle, value) {
        // A handle names one field (`frost_core`'s `world/keys.rs`), so only that column need be
        // the world's again, and none when the step was not lent it. Whether a thing has a
        // component is nothing a step's spans can change.
        if (live && which !== 2 && lent[handle & 65535] !== undefined) live(lent[handle & 65535] + 4 * ((handle >> 16) & 8191));
        var at = Module["_frost_cs_room"](8), said = Module["_frost_cs_read"](which, place, uses, handle, at);
        if (value && said === 0) heap().set(Module["HEAPU8"].subarray(at, at + 8), value);
        stats.calls++;
        return said;
      },
      // The step's queued writes, records and text, in one copy.
      "writes": function (records, bytes, count, text, units) {
        var at = Module["_frost_cs_room"](bytes + units * 2), P = Module["HEAPU8"], M = heap();
        P.set(M.subarray(records, records + bytes), at);
        if (units) P.set(M.subarray(text, text + units * 2), at + bytes);
        stats.calls++;
        return Module["_frost_cs_writes"](at, count, at + bytes, units);
      },
      "math": function (which, x, y) { return Module["_frost_cs_math"](which, x, y); }
    });

    var kept = [], plan = [], lent = {}, utf8 = new TextEncoder();
    // How many numbers a script keeps: one for each line of what it says it keeps.
    function numbers(script) {
      if (kept[script] === undefined) {
        var fields = cs["Keeps"](script);
        kept[script] = fields ? fields.split("\n").length : 0;
      }
      return kept[script];
    }
    // As much as there is room for, and how long all of it is.
    function text(value, to, space) {
      var bytes = utf8.encode(value);
      Module["HEAPU8"].set(bytes.subarray(0, space), to);
      return bytes.length;
    }
    // A script's numbers, there and back around `run`.
    function state(script, at, run) {
      var bytes = numbers(script) * 8, base = cs["Room"](bytes + 8);
      heap().set(Module["HEAPU8"].subarray(at, at + bytes), base);
      var answer = run(base);
      Module["HEAPU8"].set(heap().subarray(base, base + bytes), at);
      return answer;
    }
    // One step. `plan` is four numbers for each list lent: where it is in the player,
    // its bytes, its kind (1 written back, 0 read, 2 the world's uses, lent once) and
    // where it is in the runtime.
    function step(w, dt) {
      var P = Module["HEAPU8"], p32 = new Int32Array(P.buffer);
      var script = w[1], columns = w[2] >> 2, counts = w[3], slots = w[4], held = w[5], at = w[7] >> 2;
      var count = p32[at++], pointers = count, size = 0, c, f, k, uses = 0;
      plan.length = 0;
      lent = {};
      var firsts = [];
      for (c = 0; c < count; c++) {
        var fields = p32[at++], rows = p32[(counts >> 2) + 2 * c], bySlot = p32[(counts >> 2) + 2 * c + 1];
        var list = p32[columns + c] >> 2;
        firsts.push(plan.length);
        for (f = 0; f < fields; f++) {
          var from = p32[list + f];
          plan.push(from, from ? rows * p32[at + f] : 0, 1, 0);
        }
        at += fields;
        plan.push(p32[list + fields], rows * 4, 0, 0, p32[list + fields + 1], bySlot * 4, 0, 0);
        plan.push(p32[list + fields + 2], slots * 4, 2, 0);
        pointers += fields + 3;
      }
      // After the sizes: each component's number, as a handle has it.
      for (c = 0; c < count; c++) lent[p32[at++]] = firsts[c];
      for (k = 0; k < plan.length; k += 4) if (plan[k + 2] !== 2 || !uses++) size += (plan[k + 1] + 7) & ~7;
      var many = numbers(script), head = (pointers * 4 + count * 8 + 7) & ~7;
      var began = performance.now();
      var base = cs["Room"](head + many * 8 + size), M = heap(), m32 = new Int32Array(M.buffer);
      var lists = (base >> 2) + count, data = base + head + many * 8;
      uses = 0;
      k = 0;
      at = (w[7] >> 2) + 1;
      for (c = 0; c < count; c++) {
        m32[(base >> 2) + c] = lists << 2;
        for (f = p32[at] + 3, at += p32[at] + 1; f > 0; f--, k += 4) {
          if (!plan[k]) { m32[lists++] = 0; continue; }
          if (plan[k + 2] === 2 && uses) { plan[k + 3] = 0; m32[lists++] = uses; continue; }
          plan[k + 3] = data;
          m32[lists++] = data;
          if (plan[k + 2] === 2) uses = data;
          data += (plan[k + 1] + 7) & ~7;
        }
      }
      function copyIn() {
        for (var k = 0; k < plan.length; k += 4) if (plan[k + 3]) M.set(P.subarray(plan[k], plan[k] + plan[k + 1]), plan[k + 3]);
        M.set(P.subarray(counts, counts + count * 8), base + pointers * 4);
        M.set(P.subarray(held, held + many * 8), base + head);
      }
      // All that a script may have written, or the one column at `only` in the plan.
      function copyBack(only) {
        P = Module["HEAPU8"];
        M = heap();
        if (only !== undefined) {
          if (plan[only + 2] === 1 && plan[only + 1]) P.set(M.subarray(plan[only + 3], plan[only + 3] + plan[only + 1]), plan[only]);
          return;
        }
        for (var k = 0; k < plan.length; k += 4) if (plan[k + 2] === 1 && plan[k + 1]) P.set(M.subarray(plan[k + 3], plan[k + 3] + plan[k + 1]), plan[k]);
        P.set(M.subarray(base + head, base + head + many * 8), held);
      }
      copyIn();
      var before = performance.now();
      live = copyBack;
      var answer = cs["Step"](script, base, base + pointers * 4, slots, base + head, dt);
      live = null;
      var ran = performance.now();
      copyBack();
      stats.steps++;
      stats.copy += before - began + performance.now() - ran;
      stats.run += ran - before;
      stats.bytes += size + many * 8;
      return answer;
    }
    frost.cs = function (at) {
      var P = Module["HEAPU8"], w = new Uint32Array(P.buffer, at, 12), answer = -1;
      switch (w[0]) {
        case 0: answer = cs["Start"](); break;
        case 1: answer = cs["Named"](new TextDecoder().decode(P.subarray(w[1], w[1] + w[2]))); break;
        case 2: answer = text(cs["Stamp"](w[1]), w[2], w[3]); break;
        case 3: answer = text(cs["Wants"](w[1]), w[2], w[3]); break;
        case 4: answer = text(cs["Keeps"](w[1]), w[2], w[3]); break;
        case 5: answer = text(cs["Failure"](), w[2], w[3]); break;
        case 6: var fresh = w[1]; answer = state(fresh, w[2], function (base) { return cs["Fresh"](fresh, base); }); break;
        case 7: answer = step(w, new Float32Array(P.buffer, at + 24, 1)[0]); break;
        case 8:
          var name = new TextDecoder("utf-16le").decode(P.subarray(w[3], w[3] + w[4] * 2));
          var script = w[1];
          answer = state(script, w[2], function (base) { return cs["Scene"](script, base, name); });
          break;
        case 9: answer = cs["Restore"](w[1]); break;
        case 10: answer = cs["Drain"](w[1]); break;
      }
      new Int32Array(Module["HEAPU8"].buffer, at + 44, 1)[0] = answer;
    };
    // What the page measured, as one line a test prints: times in milliseconds, the copying
    // around the steps apart from the steps themselves.
    frost.csLine = function () {
      return "frost_csharp: steps " + stats.steps + " ready_ms " + stats.ready.toFixed(1) + " run_ms " + stats.run.toFixed(1) +
        " copy_ms " + stats.copy.toFixed(1) + " bytes " + stats.bytes + " calls " + stats.calls +
        " dotnet_heap " + heap().length + " player_heap " + Module["HEAPU8"].length;
    };
  };
