// The page's own scripts run by Node against a made-up line, for the order of the
// download: `loading.mjs FOLDER`, whose pages and files `web_node.rs` wrote. One tick is a
// round trip; the player's WebAssembly and a later pack come 100 bytes a tick. No socket, no
// real sleep, no graphics, and a stand-in for the player.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { createContext, runInContext } from "node:vm";
import { constants, gunzipSync } from "node:zlib";
import assert from "node:assert/strict";

const root = process.argv[2];
const pack = "game/game.pack", second = "game/game.2.pack", later = "game/later.1.pack", art = "game/art/far%20%233.png";
const wasm = "gl/frost_player.wasm", glue = "gl/frost_player.js";
const zipped = wasm + ".gz";
// Unpacks as the bytes come, in the turn that brought them. Node's own does it on another
// thread, which the clock below would not wait for: late by 5 ms, the page looked finished.
function DecompressionStream() {
  let packed = Buffer.alloc(0), given = 0;
  return new TransformStream({ transform(chunk, out) {
    packed = Buffer.concat([packed, chunk]);
    const whole = gunzipSync(packed, { finishFlush: constants.Z_SYNC_FLUSH });
    if (whole.length > given) out.enqueue(new Uint8Array(whole.subarray(given)));
    given = whole.length;
  } });
}
const turn = () => new Promise((done) => setImmediate(done));

// Plays a page with one thing wrong with its line, and says what it asked for and when.
// `encoded`: the host compresses the player's file by itself, and says so.
async function play(page, { fault = "", hold = false, encoded = false } = {}) {
  let tick = 0, whole = Infinity, started = Infinity, compiled = 0;
  const handed = [], ended = {};
  const requests = [], said = [], told = [], warned = [], jobs = new Map(), noop = () => {};
  const after = (ticks, run) => (jobs.set(run, tick + ticks), run);
  const ask = (url, how) => requests.push({ url, how, tick });

  function fetch(url, { priority } = {}) {
    ask(url, priority);
    const held = readFileSync(join(root, decodeURIComponent(url)));
    const chunks = [wasm, zipped, later].includes(url) ? Math.ceil(held.length / 100) : 1;
    return new Promise((resolve, reject) => {
      if (fault === "lost " + url) return after(1, () => reject(new TypeError("Failed to fetch")));
      if (fault === "missing " + url) return after(1, () => resolve(new Response("not here", { status: 404 })));
      // A host that answers for a file it has not with a page of its own.
      if (fault === "page " + url) return after(1, () => resolve(new Response("<!doctype html>", { headers: { "Content-Type": "text/html; charset=utf-8" } })));
      let gone = false;
      const body = new ReadableStream({
        start(out) {
          let sent = 0;
          after(1, function send() {
            if (gone) return;
            out.enqueue(new Uint8Array(chunks > 1 ? held.subarray(sent * 100, sent * 100 + 100) : held));
            if (fault === "broken " + url) return out.error(new TypeError("network error"));
            if (++sent < chunks) return after(fault === "slow " + url ? 100 : 1, send);
            ended[url] = tick;
            if (url === wasm || url === zipped) whole = tick;
            out.close();
          });
        },
        cancel() { gone = true; },
      });
      const headers = { "Content-Length": String(held.length) };
      if (encoded && url === wasm) headers["Content-Encoding"] = "br";
      after(1, () => resolve(new Response(body, { headers })));
    });
  }
  // The preload of the player's script, and the script itself, which comes from it.
  function added(element) {
    if (element.tag === "link") {
      ask(element.href, "preload");
      after(fault === "slow " + glue ? 25 : 1, () => element.onload());
    }
    if (element.tag === "script") after(1, () => {
      const Module = context.Module;
      Object.assign(Module, { HEAPU8: new Uint8Array(256), ccall: (name, _, __, given) => {
        if (name === "player_file") handed.push([given[0], tick]);
        return 0;
      } });
      Module.instantiateWasm({}, () => {
        started = tick;
        Module.onRuntimeInitialized();
        Module.postRun();
        Module.print("frost_player: first picture at step 0");
      });
      element.onload();
    });
    return element;
  }
  const made = (tag) => ({
    tag, style: { setProperty(name, value) { this[name] = value; } }, dataset: {}, classList: { add: noop, remove: noop, toggle: noop }, contains: () => true,
    appendChild: added, addEventListener: noop, setAttribute: noop, remove: noop, focus: noop, append: noop,
    querySelector: made, querySelectorAll: () => [], getBoundingClientRect: () => ({}),
    getContext: () => ({ getParameter: () => 4096, fenceSync: noop, flush: noop, clientWaitSync: () => 1, deleteSync: noop }),
    set id(name) { known[name] = this; if (name === "sorry") said.push(tick); },
  });
  const known = { canvas: made("canvas"), loader: made("loader") };
  const context = createContext({
    fetch, Response, TransformStream, DecompressionStream, TextDecoder, TextEncoder, URLSearchParams, URL, WebGL2RenderingContext: { prototype: {} }, navigator: {},
    document: { head: made("head"), body: made("body"), createElement: made, getElementById: (id) => known[id] || null,
                addEventListener: noop, hasFocus: () => true },
    console: { log: noop, error: noop, warn: (line) => warned.push(line) }, location: { search: "?size=320x180" + (hold ? "&hold=1" : ""), href: "https://game.test/" },
    setTimeout: (run) => after(1, run), clearTimeout: (run) => jobs.delete(run), requestAnimationFrame: noop,
    matchMedia: () => made("media"), addEventListener: noop,
    CustomEvent: class { constructor(type, { detail }) { Object.assign(this, { type, detail }); } },
    dispatchEvent: ({ type, detail }) => type === "loading" && told.push({ ...detail, loaded: known.loader.style["--loaded"] }), performance: { now: () => tick },
    WebAssembly: { validate: () => true, Memory: WebAssembly.Memory, instantiate: async () => ({ exports: {} }),
                   compileStreaming: async (reply) => { compiled = (await reply.arrayBuffer()).byteLength; return {}; } },
  });
  context.window = context.self = context;
  for (const [, script] of readFileSync(join(root, page + ".html"), "utf8").matchAll(/<script>([\s\S]*?)<\/script>/g)) {
    runInContext(script, context);
  }
  for (; tick < 5000; tick++) {
    for (let n = 0; n < 8; n++) await turn();
    if (!jobs.size) break;
    for (const [run, when] of [...jobs]) if (when <= tick) { jobs.delete(run); run(); }
  }
  const first = (url) => requests.find((request) => request.url === url);
  const { received, expected } = context.frost;
  return { requests, whole, started, said, warned, first, later: context.frost.later, compiled, handed, ended, received, expected, told, loader: known.loader };
}
// A page that failed throws, as it should, where nothing waits for it.
process.on("unhandledRejection", (error) => { if (error instanceof assert.AssertionError) throw error; });

// What a loader is told: the bytes only grow, never past what was expected, and the last of
// it is `end`; the stages come in their order, each said to the element as well.
function stages(page, end) {
  const order = ["fetching", "starting", end], last = page.told.at(-1);
  let before = { arrived: 0, loaded: 0, stage: "fetching" };
  for (const now of page.told) {
    assert.ok(now.arrived >= before.arrived && now.arrived <= now.expected, JSON.stringify([before, now]));
    assert.ok(now.loaded >= before.loaded && now.loaded <= 1, JSON.stringify([before, now]));
    assert.ok(order.indexOf(now.stage) >= order.indexOf(before.stage), JSON.stringify([before, now]));
    assert.equal(now.reason !== null, now.stage === "failed", JSON.stringify(now));
    before = now;
  }
  assert.equal(page.loader.dataset.stage, end);
  assert.equal(page.told.filter((now) => now.stage === end).length, 1, "it ends once");
  assert.equal(last.stage, end);
  return last;
}
const asked = (page) => page.requests.map((request) => [request.url, request.how, request.tick]).sort();
// Every byte that was expected arrived, to a fraction of one, and the player whole.
const counted = (page) => assert.ok(Math.abs(page.received - page.expected) < 0.01 && page.compiled === 1000,
  `${page.received} of ${page.expected}, ${page.compiled}`);

// Nothing later: one request each for the pack's pieces, the player and its script, all at
// once; and for the player gzipped, from a host that says nothing of compressing it.
const small = await play("plain");
const start = [[pack, "high", 0], [second, "high", 0], [glue, "preload", 0], [wasm, "high", 0]];
assert.deepEqual(asked(small), [...start, [zipped, "high", 2]].sort());
assert.ok(small.started < Infinity && !small.said.length);
counted(small);
const done = stages(small, "done");
assert.deepEqual([done.arrived, done.loaded], [done.expected, 1]);
assert.ok(small.told.some((now) => now.stage === "starting"), "every byte here, and no picture yet");
const compressing = await play("plain", { encoded: true });
assert.deepEqual(asked(compressing), start.sort());
counted(compressing);
stages(compressing, "done");
assert.ok(!small.warned.length && !compressing.warned.length);
// From a host that has not the gzipped one either: the plain one, asked for once more, and
// a word on the console.
for (const fault of ["missing ", "page "]) {
  const plain = await play("plain", { fault: fault + zipped });
  assert.deepEqual(asked(plain), [...start, [zipped, "high", 2], [wasm, "high", 4]].sort());
  assert.ok(plain.started < Infinity && !plain.said.length);
  assert.equal(plain.warned.length, 1);
  assert.match(plain.warned[0], /does not serve gl\/frost_player\.wasm\.gz \((404|200)\)/);
  counted(plain);
  stages(plain, "done");
}
assert.ok(compressing.told.filter((now) => now.loaded > 0 && now.loaded < 1).length > 5, "it grows as the bytes come");

// With files that wait, in a pack: the same, and it only when the player's last byte is
// here, whether the player, its script or the pack is the slowest.
for (const slow of ["", zipped, glue, pack]) for (const hold of [false, true]) {
  const large = await play("later", { fault: slow && "slow " + slow, hold });
  assert.deepEqual(large.requests.filter((request) => request.tick === 0).map((request) => request.url).sort(), [pack, second, glue, wasm].sort());
  assert.equal(large.requests.length, 6, "nothing twice");
  assert.ok(large.first(later).tick >= large.whole, JSON.stringify(large));
  if (slow === glue) assert.ok(large.first(later).tick >= 25);
  assert.equal(large.first(later).how, "low");
  assert.equal(large.later.arrived, 2);
  assert.equal(large.later.files, 2);
  assert.ok(large.started < Infinity && !large.said.length);
  if (hold) assert.ok(large.started > large.first(later).tick, "a held step has every file");
  counted(large);
}
// A file of a pack is the game's as its last byte comes, with the rest of its pack on the way.
const slowly = await play("later", { fault: "slow " + later });
assert.deepEqual(slowly.handed.map(([name]) => name), ["art/far #3.png", "far.wav"]);
assert.ok(slowly.handed[0][1] < slowly.ended[later], JSON.stringify([slowly.handed, slowly.ended]));
// Loose, a file under its own name, as before.
const loose = await play("loose");
assert.ok(loose.first(art).tick >= loose.whole && loose.first(art).how === "low");
assert.equal(loose.later.arrived, 1);

// What is lost, missing or half there: the page says so once; a later file, the game plays on.
for (const how of ["lost ", "missing ", "broken "]) {
  for (const url of [pack, second, wasm, zipped]) {
    // A player's file that breaks off is never read when the host does not compress it, and
    // without the gzipped one the plain one is taken (above).
    if (["broken " + wasm, "missing " + zipped].includes(how + url)) continue;
    const ended = await play("later", { fault: how + url });
    assert.equal(ended.said.length, 1, how + url);
    assert.equal(ended.started, Infinity);
    assert.ok(stages(ended, "failed").reason.length > 10);
    if (url === wasm || url === zipped) assert.equal(ended.first(later), undefined, "no later file for a page that failed");
  }
  const ended = await play("later", { fault: how + later });
  assert.ok(ended.started < Infinity && !ended.said.length);
  assert.equal(ended.later.failed, 2);
}
console.log("the player, its script and the pack at once; the later files after the player's last byte");
