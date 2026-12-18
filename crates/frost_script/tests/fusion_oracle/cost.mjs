// Test only, for a person: what a collection of the persistent heap costs in node.
// `node cost.mjs EVERY.wasm HALF.wasm NEVER.wasm`: the three are one program
// (`collect.cs`'s `Big`) that collects before every call, as a game's does (when more
// than half of the heap is used), and never.
import { readFileSync } from "node:fs";
const files = process.argv.slice(2);
const AREA = 65536 + (8 << 20);
const load = async (file) => {
  const memory = new WebAssembly.Memory({ initial: 400 });
  const { instance } = await WebAssembly.instantiate(readFileSync(file), { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) instance.exports.frost_chunk(which, k); } } });
  return { ...instance.exports, used: () => new DataView(memory.buffer).getUint32(AREA + 4, true) - AREA };
};
// The time of one call, in nanoseconds: the least of five runs of `calls` calls, and all five.
const timed = (touch, calls) => {
  const runs = [];
  for (let run = 0; run < 5; run++) {
    const began = performance.now();
    for (let i = 0; i < calls; i++) touch();
    runs.push(((performance.now() - began) * 1e6) / calls);
  }
  return runs;
};
const said = (runs) => `${Math.min(...runs).toFixed(1)} ns (five runs: ${runs.map((ns) => ns.toFixed(1)).join(", ")})`;
for (const books of [0, 100, 1000, 4000, 12000]) {
  const [every, half, never] = await Promise.all(files.map(load));
  for (const one of [every, half, never]) if (books) one.big_fill(books);
  every.big_touch();
  const live = every.used();
  for (const one of [every, half, never]) for (let i = 0; i < 2000; i++) one.big_touch();
  const calls = Math.max(200, Math.min(200000, Math.floor(4e8 / (live + 2000))));
  console.log(`${books} books, ${live} bytes live after a collection`);
  console.log(`  a call that collects:  ${said(timed(every.big_touch, calls))}`);
  console.log(`  a call, as a game's:   ${said(timed(half.big_touch, live > (1 << 19) ? calls : 5000000))}`);
  console.log(`  a call, no collector:  ${said(timed(never.big_touch, 5000000))}`);
}
