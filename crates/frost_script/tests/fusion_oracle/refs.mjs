// Test only: `refs.cs` as Fusion's module, on the numbers RunRefs.cs gives the same
// script under .NET, hashed the same way after each step: `node refs.mjs bundle.wasm`.
// A step that stops says the line it stopped on.
import { readFileSync } from "node:fs";
const memory = new WebAssembly.Memory({ initial: 400 });
const sim = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(process.argv[2])), { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) sim.frost_chunk(which, k); } } }).exports;
const takes = readFileSync(process.argv[2] + ".takes", "utf8").trim().split("\n").map((line) => line.split(": "))
  .find(([name]) => name === "bundle_step")[1].split(", ").map((take) => take.split(" "));
// Above the module's own memory, the step's arena and its static fields.
const MOST = 1001, AT = 9 << 20, GAME = 10 << 20, NONE = 11 << 20;
const names = ["x", "vx", "w", "h", "color", "layer"];
const place = Object.fromEntries(names.map((name, at) => [name, AT + 4 * MOST * at]));
const floats = (name) => new Float32Array(memory.buffer, place[name], MOST);
const wholes = (name) => new Int32Array(memory.buffer, place[name], MOST);
const [x, vx, w, h, color, layer] = [floats("x"), floats("vx"), floats("w"), floats("h"), wholes("color"), wholes("layer")];
const words = new Uint32Array(memory.buffer), view = new DataView(memory.buffer);
let h1 = 0, h2 = 0;
const word = (v) => { h1 = Math.imul(h1 ^ v, 16777619) >>> 0; h2 = (Math.imul(h2 ^ v, 2246822519) + 374761393) >>> 0; };
const single = (v) => word((v & 0x7f800000) === 0x7f800000 && (v & 0x007fffff) !== 0 ? 0x7fc00000 : v);
const hex = (n) => (n >>> 0).toString(16).padStart(8, "0");
for (const [bodies, rects] of [[0, 0], [1, 1], [5, 3], [6, 2], [64, 64], [MOST, 700]]) {
  for (let i = 0; i < MOST; i++) {
    x[i] = (i * 37 % 640) * 0.5; vx[i] = (i % 13 - 6) * 30;
    w[i] = i; h[i] = 2 * i; color[i] = i * 7; layer[i] = i;
  }
  new Uint8Array(memory.buffer, GAME, 64).fill(0);
  // The world's three lists are not this script's to read: no rows of them, at a place of zeros.
  const given = takes.map(([what, part, field]) => what === "value" ? Math.fround(1 / 60) : what === "state" ? GAME
    : what === "rows" ? (part === "body" ? bodies : rects) : what === "length" ? 0 : place[field] ?? NONE);
  for (let step = 0; step < 8; step++) {
    let stopped = "";
    try { sim.bundle_step(...given); } catch (trap) {
      if (!(trap instanceof WebAssembly.RuntimeError)) throw trap;
      stopped = ` stop ${sim.frost_stopped()}`;
    }
    [h1, h2] = [2166136261, 0];
    for (let i = 0; i < MOST; i++) {
      for (const name of ["x", "vx", "w", "h"]) single(words[(place[name] >> 2) + i]);
      word(words[(place.color >> 2) + i]); word(words[(place.layer >> 2) + i]);
    }
    word(view.getUint32(GAME, true));
    single(view.getUint32(GAME + 4, true));
    console.log(`bundle ${bodies} ${rects} step ${step}: ${hex(h1)}${hex(h2)}${stopped}`);
  }
}
