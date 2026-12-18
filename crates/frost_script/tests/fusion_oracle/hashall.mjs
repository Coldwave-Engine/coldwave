// The everything-script's module on the numbers games/RunAll.cs gives the same script
// under .NET, hashed the same way: `node hashall.mjs out/all.wasm`. Another script's
// entries are named after the module (`lanes.cs`, with `RunLanes.cs`).
import { readFileSync } from "node:fs";
const memory = new WebAssembly.Memory({ initial: 64 });
const all = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(process.argv[2])), { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) all.frost_chunk(which, k); } } }).exports;
const takes = Object.fromEntries(readFileSync(process.argv[2] + ".takes", "utf8").trim().split("\n").map((line) => {
  const [name, list] = line.split(": ");
  return [name, list.split(", ").map((take) => take.split(" "))];
}));
const X = 1 << 20, GAME = 2 << 20, MOST = 4099, VX = X + 4 * MOST;
const awkward = [0, -0, 1, -1, 0.5, 319.99, 320, 320.01, -0.001, 1e-38, 1e-45, -1e-45, 3.4e38, -3.4e38, Infinity, -Infinity, NaN,
  999999, 1000000, 1000001, -999999, -1000000, 1e9, Math.PI, -Math.PI, Math.PI / 2, 1e-7, 16777216, 2147483648, -2147483649, 4294967296];
let seed = 12345;
const random = () => { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return seed / 4294967296; };
const x = new Float32Array(memory.buffer, X, MOST), vx = new Float32Array(memory.buffer, VX, MOST);
const words = new Uint32Array(memory.buffer), view = new DataView(memory.buffer);
const fill = (round) => {
  for (let i = 0; i < MOST; i++) {
    const pick = (i * 7 + round * 13) % (awkward.length * 3);
    x[i] = pick < awkward.length ? awkward[pick] : (random() - 0.5) * 2 ** ((i + round) % 40 - 10);
    const other = (i * 11 + round * 5) % (awkward.length * 3);
    vx[i] = other < awkward.length ? awkward[other] : (random() - 0.5) * 2 ** ((i * 3 + round) % 30 - 8);
  }
  new Uint8Array(memory.buffer, GAME, 64).fill(0);
};
let h1 = 0, h2 = 0;
const word = (w) => { h1 = Math.imul(h1 ^ w, 16777619) >>> 0; h2 = (Math.imul(h2 ^ w, 2246822519) + 374761393) >>> 0; };
const single = (w) => word((w & 0x7f800000) === 0x7f800000 && (w & 0x007fffff) !== 0 ? 0x7fc00000 : w);
const hex = (n) => (n >>> 0).toString(16).padStart(8, "0");
for (const name of process.argv.length > 3 ? process.argv.slice(3) : ["all_ints", "all_floats", "all_structs", "all_stops"]) {
  [h1, h2] = [2166136261, 0];
  let stops = 0;
  for (const rows of [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 15, 16, 17, 63, 1001, MOST])
    for (let round = 0; round < 6; round++)
      for (const dt of [Math.fround(1 / 60), 0, -1, 1e30, 2]) {
        fill(round);
        const given = takes[name].map(([what, , field]) => (what === "value" ? dt : what === "state" ? GAME : what === "rows" ? rows : field === "x" ? X : VX));
        let stopped = false;
        try { for (let step = 0; step < 3; step++) all[name](...given); } catch (trap) { stopped = true; }
        if (stopped) stops++;
        for (let at = X >> 2; at < (X >> 2) + 2 * MOST; at++) single(words[at]);
        word(view.getUint32(GAME, true));
        const travelled = view.getFloat64(GAME + 8, true);
        if (Number.isNaN(travelled)) { word(0); word(0x7ff80000); } else { word(view.getUint32(GAME + 8, true)); word(view.getUint32(GAME + 12, true)); }
        word(view.getUint32(GAME + 16, true));
        word(view.getUint8(GAME + 20));
        single(view.getUint32(GAME + 24, true));
        word(stopped ? 1 : 0);
      }
  console.log(`${name}: ${hex(h1)}${hex(h2)} (${stops} runs stop)`);
}
