// Test only: `looked.cs` as Fusion's module in node, on the worlds `RunLooked.cs` makes under
// .NET, hashed the same way: `node looked.mjs looked.wasm`. A step that stops says its line.
import { readFileSync } from "node:fs";
const memory = new WebAssembly.Memory({ initial: 176 });
const ex = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(process.argv[2])), { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) ex.frost_chunk(which, k); } } }).exports;
const takes = Object.fromEntries(readFileSync(process.argv[2] + ".takes", "utf8").trim().split("\n").map((line) => {
  const [name, list] = line.split(": ");
  return [name, list.split(", ").map((take) => take.split(" "))];
}));
const BASE = 9 << 20, BLOCK = 4096, COUNTS = [0, 1, 3, 4, 5, 7, 8, 9, 17, 64, 1001];
const AWKWARD = [0x7fc00000, 0x80000000, 0, 0x41800000, 0x446c0000, 0x44030000, 0x7f7fffff, 0xff7fffff,
  0x7f800000, 0xff800000, 0x00000001, 0x80000001, 0x3f800000, 0xbf800000, 0x4f000000, 0xcf000001];
const FIELDS = ["vx", "vy", "seen", "slotofrow", "rowofslot", "usesofslot"], XS = ["x", "y", "hits"];
const words = new Uint32Array(memory.buffer);
const m = Array.from({ length: 12 }, (_, at) => words.subarray((BASE >> 2) + at * BLOCK, (BASE >> 2) + (at + 1) * BLOCK));
const scratch = new Float32Array(1), bits = new Uint32Array(scratch.buffer);
const number = (i, which, world) => {
  const pick = (i * 7 + which * 13 + world * 5) % 48;
  if (pick < AWKWARD.length) return AWKWARD[pick];
  const h = (Math.imul(i, 2654435761 | 0) + Math.imul(which, 40503) + Math.imul(world, 977)) >>> 0;
  scratch[0] = (((h >>> 20) % 2000) - 500) * 0.5;
  return bits[0];
};
const make = (count, world) => {
  let slots = 2 * count + 7;
  while (slots % 3 === 0 || slots % 5 === 0) slots++;
  const at = (r) => Math.min(r, Math.max(count - 1, 0)), slot = (r) => (r * 5 + 3) % slots;
  let missing = world >= 1 && world <= 4 ? slot(at(4 + world - 1)) : world === 5 ? slot(at(count - 1)) : world === 13 ? slot(at(6)) : -1;
  if (count === 0) missing = -1;
  for (const list of m) list.fill(0);
  for (let s = 0; s < slots; s++) { m[4][s] = 0xffffffff; m[10][s] = 0xffffffff; m[5][s] = s % 3 + 1; m[11][s] = s % 3 + 1; }
  for (let r = 0; r < count; r++) { m[3][r] = slot(r); m[4][slot(r)] = r; }
  let rows = 0;
  const place = (s) => { if (s !== missing && m[10][s] === 0xffffffff) { m[9][rows] = s; m[10][s] = rows; rows++; } };
  const lead = world >= 11 ? [0, 3, 1, 2, 0][world - 11] : -1;
  if (lead >= 0) {
    for (let t = 0, n = 0; t < slots; t++) { const s = (t * 3 + 1) % slots; if (n < lead && m[4][s] === 0xffffffff) { place(s); n++; } }
    for (let r = 0; r < count; r++) place(slot(r));
  }
  for (let t = 0; t < slots; t++) place((t * 3 + 1) % slots);
  if (count > 0 && world === 6) m[3][at(5)] = slots + 5;
  if (count > 0 && world === 7) m[10][slot(at(6))] = rows + 2;
  if (count > 1 && world === 8) m[3][at(6)] = slot(at(5));
  if (count > 0 && world === 9) m[11][slot(at(7))] += 1;
  if (count > 0 && world === 14) m[11][slot(at(5))] += 1;
  if (count > 1 && world === 15) m[3][at(6)] = slot(at(5));
  if (count > 5 && world === 10) [m[4][slot(4)], m[4][slot(5)]] = [m[4][slot(5)], m[4][slot(4)]];
  for (let i = 0; i < count; i++) { m[0][i] = number(i, 0, world); m[1][i] = number(i, 1, world); m[2][i] = (i * 3 - 7) >>> 0; }
  for (let i = 0; i < rows; i++) { m[6][i] = number(i, 2, world); m[7][i] = number(i, 3, world); m[8][i] = (i * 5 - 11) >>> 0; }
  return [rows, slots];
};
let h1 = 0, h2 = 0;
const word = (w) => { h1 = Math.imul(h1 ^ w, 16777619) >>> 0; h2 = (Math.imul(h2 ^ w, 2246822519) + 374761393) >>> 0; };
const single = (w) => word((w & 0x7f800000) === 0x7f800000 && (w & 0x007fffff) !== 0 ? 0x7fc00000 : w);
const hex = (n) => (n >>> 0).toString(16).padStart(8, "0");
for (const name of ["looked_slots", "looked_things", "looked_same", "looked_held", "looked_boids", "looked_spoilt"]) {
  [h1, h2] = [2166136261, 0];
  let stops = 0, lines = 0;
  for (const count of COUNTS)
    for (let world = 0; world < 16; world++) {
      const [rows, slots] = make(count, world);
      const address = (part, field) => BASE + 4 * BLOCK * ((part === "critter" ? 0 : 6) + (part === "critter" ? FIELDS : [...XS, ...FIELDS.slice(3)]).indexOf(field));
      const given = takes[name].map(([what, part, field]) => what === "value" ? Math.fround(1 / 60) : what === "rows" ? (part === "critter" ? count : rows)
        : what === "length" ? slots : address(part, field));
      let stopped = false;
      try { for (let step = 0; step < 2; step++) ex[name](...given); } catch (trap) {
        if (!(trap instanceof WebAssembly.RuntimeError)) throw trap;
        stopped = true; lines = (Math.imul(lines, 31) + ex.frost_stopped()) >>> 0;
      }
      if (stopped) stops++;
      for (let i = 0; i < count; i++) { single(m[0][i]); single(m[1][i]); word(m[2][i]); }
      for (let i = 0; i < rows; i++) { single(m[6][i]); single(m[7][i]); word(m[8][i]); }
      word(stopped ? 1 : 0);
    }
  console.log(`${name}: ${hex(h1)}${hex(h2)} stops=${stops} lines=${hex(lines)}`);
}
