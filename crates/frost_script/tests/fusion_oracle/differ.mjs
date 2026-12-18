// Two modules made from the same trees, one with loops four rows at a time and one with
// every loop a row at a time, must leave the same bytes: on every row count from 0 up
// (so the rows a whole four does not cover are met), and on numbers picked to be awkward.
//   node differ.mjs A.wasm B.wasm
import { readFileSync } from "node:fs";
const load = (path) => {
  const memory = new WebAssembly.Memory({ initial: 176 });
  const exports = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(path)), { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) exports.frost_chunk(which, k); } } }).exports;
  return { memory, exports, path };
};
const [a, b] = [load(process.argv[2]), load(process.argv[3])];
// What each entry takes, as the emitter wrote it down beside the first module.
const takes = Object.fromEntries(readFileSync(process.argv[2] + ".takes", "utf8").trim().split("\n").map((line) => {
  const [name, list] = line.split(": ");
  return [name, list.split(", ").map((take) => take.split(" "))];
}));
// Above the step's arena (64 KiB on, 8 MiB long), which a module whose step allocates declares.
const X = 9 << 20, GAME = 10 << 20, MOST = 4099;
const awkward = [0, -0, 1, -1, 0.5, 319.99, 320, 320.01, -0.001, 1e-38, 1e-45, -1e-45, 3.4e38, -3.4e38, Infinity, -Infinity, NaN,
  999999, 1000000, 1000001, -999999, -1000000, 1e9, Math.PI, -Math.PI, Math.PI / 2, 1e-7, 16777216, 2147483648, -2147483649, 4294967296];
let seed = 12345;
const random = () => { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return seed / 4294967296; };
const fill = (m, rows, round) => {
  const x = new Float32Array(m.memory.buffer, X, MOST), vx = new Float32Array(m.memory.buffer, X + 4 * MOST, MOST);
  for (let i = 0; i < MOST; i++) {
    const pick = (i * 7 + round * 13) % (awkward.length * 3);
    x[i] = pick < awkward.length ? awkward[pick] : (random() - 0.5) * 2 ** ((i + round) % 40 - 10);
    const other = (i * 11 + round * 5) % (awkward.length * 3);
    vx[i] = other < awkward.length ? awkward[other] : (random() - 0.5) * 2 ** ((i * 3 + round) % 30 - 8);
  }
  new Uint8Array(m.memory.buffer, GAME, 64).fill(0);
};
let checked = 0, wrong = 0, stopped = 0, nans = 0;
for (const name of Object.keys(a.exports)) {
  const f = a.exports[name], g = b.exports[name];
  if (typeof f !== "function" || name === "frost_stopped" || name === "frost_chunk") continue;
  if (!takes[name] || typeof g !== "function") throw new Error(`${name} is not in both modules, or what it takes is not written down`);
  for (const rows of [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 15, 16, 17, 63, 1001, MOST]) {
    for (let round = 0; round < 6; round++) {
      for (const dt of [Math.fround(1 / 60), 0, -1, 1e30, 2]) {
        const save = seed;
        fill(a, rows, round); seed = save; fill(b, rows, round);
        const given = takes[name].map(([what, , field]) =>
          what === "value" ? dt : what === "state" ? GAME : what === "rows" ? rows : field === "x" ? X : X + 4 * MOST);
        const call = (m, h) => h(...given);
        // A step that stops must stop in both, and leave the same bytes behind it.
        const stops = [a, b].map((m, which) => {
          try { for (let step = 0; step < 3; step++) call(m, which ? g : f); } catch (trap) { return true; }
          return false;
        });
        if (stops[0]) stopped++;
        // Word by word. Two words that are both not-a-number as floats count as the same,
        // and are counted: which not-a-number comes out of an operation is the machine's
        // and the compiler's to choose (its sign, mostly), in a module as much as anywhere.
        const wa = new Uint32Array(a.memory.buffer), wb = new Uint32Array(b.memory.buffer);
        const nan = (w) => (w & 0x7f800000) === 0x7f800000 && (w & 0x007fffff) !== 0;
        let same = stops[0] === stops[1], loose = false;
        const words = (from, count) => {
          for (let at = from >> 2; at < (from >> 2) + count && same; at++) {
            if (wa[at] === wb[at]) continue;
            if (nan(wa[at]) && nan(wb[at])) loose = true; else same = false;
          }
        };
        words(X, 2 * MOST); words(GAME, 16);
        if (same && loose) nans++;
        checked++;
        if (!same) { wrong++; if (wrong <= 5) console.log(`DIFFERENT: ${name}, ${rows} rows, round ${round}, dt ${dt}`); }
      }
    }
  }
}
console.log(`${process.argv[2]} against ${process.argv[3]}: ${checked} runs (${stopped} of them stop), ${wrong} different, ${nans} the same but for which not-a-number`);
process.exit(wrong ? 1 : 0);
