// The third game in a stand-in player's memory: the module is lent two columns and the
// state by address. The data and the checksum are the oracle's (csharp/tier2/shared.rs).
import { readFileSync } from "node:fs";
const bytes = readFileSync(process.argv[2]);
const module = new WebAssembly.Module(bytes);
const memory = new WebAssembly.Memory({ initial: 64 });
const sim = new WebAssembly.Instance(module, { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) sim.frost_chunk(which, k); } } }).exports;
const N = 100000, X = 1 << 20, VX = X + 4 * N, GAME = 2 << 20;
const x = new Float32Array(memory.buffer, X, N), vx = new Float32Array(memory.buffer, VX, N);
const view = new DataView(memory.buffer);
const fill = () => {
  for (let i = 0; i < N; i++) { x[i] = i % 320; vx[i] = ((i % 7) - 3) * 20; }
  view.setInt32(GAME, 0, true); view.setFloat64(GAME + 8, 0, true);
};
const angles = () => { for (let i = 0; i < N; i++) { x[i] = 0; vx[i] = Math.fround(Math.fround((i % 1000) * Math.fround(0.0125)) - 6.25); } };
const dt = Math.fround(1 / 60);
fill();
for (let step = 0; step < 600; step++) sim[process.argv[3] ?? "Sim.Step"](dt, GAME, X, VX, N);
let hash = 0xcbf29ce484222325n;
const all = new Uint8Array(memory.buffer);
const eat = (from, count) => { for (let i = from; i < from + count; i++) hash = BigInt.asUintN(64, (hash ^ BigInt(all[i])) * 0x100000001b3n); };
eat(X, 4 * N); eat(VX, 4 * N); eat(GAME, 4); eat(GAME + 8, 8);
console.log(`checksum after 600 steps: ${hash.toString(16).padStart(16, "0")} (turns ${view.getInt32(GAME, true)})`);
