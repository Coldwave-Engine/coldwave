// Two scripts with the same source names share a module but have separate state.
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
const memory = new WebAssembly.Memory({ initial: 64 });
const game = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(process.argv[2])), { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) game.frost_chunk(which, k); } } }).exports;
const data = new DataView(memory.buffer);
const loan = 65536, state = 65600;
assert.equal(game.frost_count(), 2);
for (let script = 0; script < 2; script++) {
  data.setFloat64(state, 99, true);
  assert.equal(game.frost_fresh(script, state), 0);
  assert.equal(data.getFloat64(state, true), 0);
  data.setUint32(loan, script, true);
  data.setUint32(loan + 12, state, true);
  assert.equal(game.frost_step(loan), 0);
  assert.equal(data.getFloat64(state, true), script + 1);
}
assert.equal(game.frost_fresh(2, state), 1);
data.setUint32(loan, 2, true);
assert.equal(game.frost_step(loan), 1);
assert.equal(game.frost_stopped(), 0);
console.log("two scripts: fresh, step, state and unknown script checked");
