// The node twin of `tests/fusion_oracle/replay.c`: a tape of an exported game's Fusion
// calls (`FROST_FUSION_TAPE`) played through the module a page runs, each call held to the
// bytes the tape says it left, and each step timed as `replay.c` times it.
//   node replay.mjs game.wasm TAPE REPEATS
// Where the loan's words are is the tape's own, call by call; a tape made before it said so
// is refused.
// A module that asks the engine is not played: a tape keeps none of the engine's answers.
import { openSync, readSync, closeSync, readFileSync } from "node:fs";
const [moduleFile, tapeFile, repeatsText = "0"] = process.argv.slice(2);
const repeats = Number(repeatsText);
let loan = 0;
const module = new WebAssembly.Module(readFileSync(moduleFile));
if (WebAssembly.Module.imports(module).some((one) => one.module !== "env")) {
  console.error("the module asks the engine");
  process.exit(2);
}
const tape = openSync(tapeFile, "r");
const head = Buffer.alloc(16);
const took = new Map();
let calls = 0, steps = 0, wrong = 0, memory = null;
// As the native door does: a new instance a call, on the memory the tape kept.
const call = (bytes) => {
  new Uint8Array(memory.buffer).set(bytes);
  const door = new WebAssembly.Instance(module, { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) door.frost_chunk(which, k, 0); } } }).exports;
  const view = new DataView(memory.buffer);
  const operation = view.getUint32(loan + 24, true);
  const began = process.hrtime.bigint();
  let answer = 1;
  try {
    if (operation === 0) answer = door.frost_count();
    if (operation === 1) answer = door.frost_fresh(view.getUint32(loan, true), view.getUint32(loan + 12, true));
    if (operation === 2) answer = door.frost_step(loan);
    if (operation === 3) answer = 3;
  } catch (error) {
    if (!(error instanceof WebAssembly.RuntimeError)) throw error;
    answer = -(door.frost_stopped() || 1);
  }
  const ended = process.hrtime.bigint();
  view.setInt32(loan + 28, answer, true);
  return Number(ended - began);
};
while (readSync(tape, head, 0, 16, null) === 16) {
  // "TAP2", where the loan is, the memory's size (the player's `fusion_room.rs`, `TAPED`).
  if (head.toString("latin1", 0, 4) !== "TAP2") {
    console.error(`${tapeFile} is a tape that does not say where each call's loan is (made by a \`frost\` before 16 Dec 2026): make it again with this one`);
    process.exit(2);
  }
  loan = head.readUInt32LE(4);
  const size = Number(head.readBigUInt64LE(8));
  const before = Buffer.alloc(size), after = Buffer.alloc(size);
  if (readSync(tape, before, 0, size, null) !== size || readSync(tape, after, 0, size, null) !== size) {
    console.error(`the tape ends inside call ${calls}`);
    process.exit(2);
  }
  // Whole pages, as a page has them: the tape's bytes are the first of them.
  const pages = Math.ceil(size / 65536);
  if (!memory || memory.buffer.byteLength !== pages * 65536) memory = new WebAssembly.Memory({ initial: pages, maximum: pages });
  const operation = before.readUInt32LE(loan + 24), script = before.readUInt32LE(loan);
  if (operation === 2) {
    steps++;
    for (let repeat = 0; repeat < repeats; repeat++) {
      if (!took.has(script)) took.set(script, []);
      took.get(script).push(call(before));
    }
  }
  call(before);
  if (Buffer.compare(Buffer.from(memory.buffer, 0, size), after) !== 0) {
    if (wrong++ < 5) console.error(`call ${calls} (operation ${operation}) differs`);
  }
  calls++;
}
closeSync(tape);
for (const [script, times] of [...took].sort((a, b) => a[0] - b[0])) {
  times.sort((a, b) => a - b);
  console.log(`script ${script}: ${times[times.length >> 1]} ns a step (${times.length} calls)`);
}
console.log(`${calls} calls (${steps} steps): ${wrong} calls differ`);
process.exit(wrong ? 1 : 0);
