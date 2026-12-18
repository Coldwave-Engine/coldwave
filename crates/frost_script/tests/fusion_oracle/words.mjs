// The node twin of native.c: a Fusion module on the same inputs, one line an entry with a
// hash of every word the runs left. A float that is not a number is hashed as the one
// quiet not-a-number, the world's rule after a step (`src/lent.rs`); everything else is
// the bits as they are.
//   node words.mjs A.wasm FLOATS DOUBLES   (the kept struct's float words, as masks in hex)
import { readFileSync } from "node:fs";
// Above the step's arena (64 KiB on, 8 MiB long), which a module whose step allocates declares.
const memory = new WebAssembly.Memory({ initial: 176 });
const ex = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(process.argv[2])), { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) ex.frost_chunk(which, k); } } }).exports;
const takes = readFileSync(process.argv[2] + ".takes", "utf8").trim().split("\n").map((line) => {
  const [name, list] = line.split(": ");
  return [name, list.split(", ").map((take) => take.split(" "))];
});
const floats = parseInt(process.argv[3] ?? "0", 16), doubles = parseInt(process.argv[4] ?? "0", 16);
const X = 9 << 20, GAME = 10 << 20, MOST = 4099, VX = X + 4 * MOST;
const awkward = [0, -0, 1, -1, 0.5, 319.99, 320, 320.01, -0.001, 1e-38, 1e-45, -1e-45, 3.4e38, -3.4e38, Infinity, -Infinity, NaN,
  999999, 1000000, 1000001, -999999, -1000000, 1e9, Math.PI, -Math.PI, Math.PI / 2, 1e-7, 16777216, 2147483648, -2147483649, 4294967296];
let seed = 12345;
const random = () => { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return seed / 4294967296; };
const x = new Float32Array(memory.buffer, X, MOST), vx = new Float32Array(memory.buffer, VX, MOST);
const words = new Uint32Array(memory.buffer), kept = new Float64Array(memory.buffer, GAME, 8);
const fill = (round) => {
  for (let i = 0; i < MOST; i++) {
    const pick = (i * 7 + round * 13) % (awkward.length * 3);
    x[i] = pick < awkward.length ? awkward[pick] : (random() - 0.5) * 2 ** ((i + round) % 40 - 10);
    const other = (i * 11 + round * 5) % (awkward.length * 3);
    vx[i] = other < awkward.length ? awkward[other] : (random() - 0.5) * 2 ** ((i * 3 + round) % 30 - 8);
  }
  new Uint8Array(memory.buffer, GAME, 64).fill(0);
  // The one quiet not-a-number on the way in, as the world lends it.
  for (let i = 0; i < MOST; i++) {
    if (x[i] !== x[i]) words[(X >> 2) + i] = 0x7fc00000;
    if (vx[i] !== vx[i]) words[(VX >> 2) + i] = 0x7fc00000;
  }
};
let h1 = 0, h2 = 0;
const word = (w) => { h1 = Math.imul(h1 ^ w, 16777619) >>> 0; h2 = (Math.imul(h2 ^ w, 2246822519) + 374761393) >>> 0; };
const nan = (w) => (w & 0x7f800000) === 0x7f800000 && (w & 0x007fffff) !== 0;
const hex = (n) => (n >>> 0).toString(16).padStart(8, "0");
for (const [name, list] of takes) {
  [h1, h2] = [2166136261, 0];
  let stops = 0, lines = 0;
  for (const rows of [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 15, 16, 17, 63, 1001, MOST])
    for (let round = 0; round < 6; round++)
      for (const dt of [Math.fround(1 / 60), 0, -1, 1e30, 2]) {
        fill(round);
        const given = list.map(([what, , field]) => (what === "value" ? dt : what === "state" ? GAME : what === "rows" ? rows : field === "x" ? X : VX));
        let stopped = false;
        try { for (let step = 0; step < 3; step++) ex[name](...given); } catch (trap) { stopped = true; lines = (Math.imul(lines, 31) + ex.frost_stopped()) >>> 0; }
        if (stopped) stops++;
        for (let at = X >> 2; at < (X >> 2) + 2 * MOST; at++) word(nan(words[at]) ? 0x7fc00000 : words[at]);
        for (let i = 0; i < 16; i++) {
          let w = words[(GAME >> 2) + i];
          if ((floats >> i & 1) && nan(w)) w = 0x7fc00000;
          if ((doubles >> i & 1) && (i & 1) === 0 && kept[i >> 1] !== kept[i >> 1]) { word(0); word(0x7ff80000); i++; continue; }
          word(w);
        }
        word(stopped ? 1 : 0);
      }
  console.log(`${name}: ${hex(h1)}${hex(h2)} stops=${stops} lines=${hex(lines)}`);
}
