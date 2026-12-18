// `rules.cs` compiled by Fusion, on the seeds RunRules.cs gives it under .NET, printed the
// same way: `node rules.mjs rules.wasm`.
import { readFileSync } from "node:fs";
const memory = new WebAssembly.Memory({ initial: 64 });
const rules = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(process.argv[2])), { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) rules.frost_chunk(which, k); } } }).exports;
const hex = (n) => (n >>> 0).toString(16).padStart(8, "0");
let all = 2166136261;
for (let seed = -3; seed < 200; seed++) all = Math.imul(all ^ rules.plan_check(seed), 16777619) >>> 0;
console.log(`rules: ${hex(all)}, first ${hex(rules.plan_check(0))} ${hex(rules.plan_check(1))}`);
