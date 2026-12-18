// Test only: calls a module's ways in one after another, as `statics.mjs` does, and
// `lk_loop,N` as `RunCollect.cs` has it: the review's three methods N times, each answer
// folded in. A stop names the call of the loop it came at.
import { readFileSync } from "node:fs";
const [file, ...calls] = process.argv.slice(2);
const memory = new WebAssembly.Memory({ initial: 400 });
const { instance } = await WebAssembly.instantiate(readFileSync(file), { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) instance.exports.frost_chunk(which, k); } } });
const { lk_rename, lk_hud, lk_mode, frost_stopped } = instance.exports;
let turn = 0;
for (const call of calls) {
  const [name, ...given] = call.split(",");
  let at = 0;
  try {
    if (name === "lk_loop") {
      let sum = 0;
      for (; at < Number(given[0]); at++) {
        turn++;
        sum = (Math.imul(sum, 31) + lk_rename(turn)) | 0;
        sum = (Math.imul(sum, 31) + lk_hud()) | 0;
        sum = (Math.imul(sum, 31) + lk_mode()) | 0;
      }
      console.log(`${call} = ${sum}`);
    } else {
      console.log(`${call} = ${instance.exports[name](...given.map(Number))}`);
    }
  } catch (error) {
    if (!(error instanceof WebAssembly.RuntimeError)) throw error;
    console.log(`${call} stop ${frost_stopped()} at ${at}`);
  }
}
