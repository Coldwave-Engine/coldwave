// Test only, for a person: one of `speed.cs`'s methods called over and over in node.
// `node speed.mjs MODULE NAME N REPS CALLS` prints the sum of what the calls gave, as a
// whole number of 32 bits; `speed.rs` runs it under `/usr/bin/time -l`.
import { readFileSync } from "node:fs";
const [file, name, n, reps, calls] = process.argv.slice(2);
// The module's own 64 KiB, the step's arena, the statics area after it and its room.
const memory = new WebAssembly.Memory({ initial: 400 });
const { instance } = await WebAssembly.instantiate(readFileSync(file), { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) instance.exports.frost_chunk(which, k); } } });
const method = instance.exports[name];
let sum = 0;
for (let call = 0; call < Number(calls); call++) sum = (sum + method(Number(n), Number(reps))) | 0;
console.log(sum);
