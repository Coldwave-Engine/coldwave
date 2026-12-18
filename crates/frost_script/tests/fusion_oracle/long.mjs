// A `long` divided: `node long.mjs long.wasm` prints each answer, or the line it stopped on.
import { readFileSync } from "node:fs";
const memory = new WebAssembly.Memory({ initial: 1 });
const made = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(process.argv[2])), { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) made.frost_chunk(which, k); } } }).exports;
const MIN = -(2n ** 63n);
const said = [];
for (const [name, a, b] of [
  ["div", -7n, 2n], ["rem", -7n, 2n], ["div", MIN, 1n], ["rem", 9000000000000000007n, -1n],
  ["udiv", 2n ** 64n - 1n, 3n], ["udiv", 2n ** 63n, 2n ** 64n - 1n],
  ["div", 1n, 0n], ["rem", 1n, 0n], ["udiv", 1n, 0n], ["div", MIN, -1n], ["rem", MIN, -1n],
]) {
  try {
    said.push(`${name} ${BigInt.asIntN(64, made[name](a, b))}`);
  } catch {
    said.push(`${name} stops at ${made.frost_stopped()}`);
  }
}
console.log(said.join(", "));
