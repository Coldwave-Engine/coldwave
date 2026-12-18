// Test only: `heap.mjs` for a module whose stops may say something: calls its ways in one
// after another and prints what each gave back, or `stop LINE` and, when the stop says
// something, its words, read out of the module's memory as a player reads them.
import { readFileSync } from "node:fs";
const [file, ...calls] = process.argv.slice(2);
const SAID = 1 << 27, REFUSED = 1 << 25, SAID_AT = 40, ELEMENTS = 8;
// The module's own 64 KiB, the step's arena, the statics area after it and its room.
const memory = new WebAssembly.Memory({ initial: 400 });
// A stand-in for the engine, for a module that asks: it refuses a call given a text of no
// letters, and answers any other with 7 and 3.
const engine = {
  call(op, numbers, texts, lengths, many) {
    op &= 0xffff; // the call, without its site above it (`csharp/calls/sites.rs`)
    const view = new DataView(memory.buffer);
    if (many > 0 && view.getInt32(lengths, true) === 0) return -1;
    view.setFloat64(numbers, 7, true);
    view.setFloat64(numbers + 8, 3, true);
    return 0;
  },
  math: (which, x) => x,
};
const { instance } = await WebAssembly.instantiate(readFileSync(file), { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) instance.exports.frost_chunk(which, k); } }, engine });
for (const call of calls) {
  const [name, ...given] = call.split(",");
  try {
    const got = instance.exports[name](...given.map(Number));
    console.log(`${call} = ${typeof got === "bigint" ? BigInt.asUintN(64, got) : got}`);
  } catch (error) {
    if (!(error instanceof WebAssembly.RuntimeError)) throw error;
    const line = instance.exports.frost_stopped();
    let words = "";
    if (line & SAID) {
      const view = new DataView(memory.buffer);
      const at = view.getUint32(SAID_AT, true);
      for (let unit = 0; unit < view.getInt32(at, true); unit++)
        words += String.fromCharCode(view.getUint16(at + ELEMENTS + unit * 2, true));
      words = " " + words;
    }
    console.log(`${call} stop ${line & ~(SAID | REFUSED)}${words}`);
  }
}
