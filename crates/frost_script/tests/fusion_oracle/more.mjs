// Test only: `more.cs` as Fusion's module, each way in called as `heap.mjs` calls one, with a
// stand-in for the engine that writes down every call it is handed (its number, the
// script's line and its texts) and answers how many characters the texts had together, as
// `RunMore.cs` does for .NET's library: `node more.mjs more.wasm NAME,ARG ...`.
import { readFileSync } from "node:fs";
const [file, ...calls] = process.argv.slice(2);
// The module's own 64 KiB, the step's arena, the statics area with its heap and its room.
const memory = new WebAssembly.Memory({ initial: 400 });
const view = new DataView(memory.buffer);
let asked = [];
const quoted = (text) => `"${Array.from({ length: text.length }, (_, at) => text.charCodeAt(at)).map((unit) =>
  unit === 0x22 || unit === 0x5c ? "\\" + String.fromCharCode(unit) : unit < 0x7f && unit >= 0x20 ? String.fromCharCode(unit) : "\\u" + unit.toString(16).padStart(4, "0")).join("")}"`;
const engine = {
  call(op, numbers, texts, lengths, many, back, room, line) {
    op &= 0xffff; // the call, without its site above it (`csharp/calls/sites.rs`)
    let said = `${op}:${line}`, units = 0;
    for (let at = 0; at < many; at++) {
      const length = view.getInt32(lengths + 4 * at, true);
      let text = "";
      for (let k = 0; k < length; k++) text += String.fromCharCode(view.getUint16(texts + 2 * (units + k), true));
      said += " " + quoted(text);
      units += length;
    }
    // The numbers of a turn or of a ground asked for, and an answer made of them.
    const takes = { 28: 3, 29: 3, 30: 8, 31: 9, 32: 7, 51: 2 }[op] ?? 0;
    let sum = 0;
    for (let at = 0; at < takes; at++) {
      said += " " + view.getFloat64(numbers + 8 * at, true);
      sum += view.getFloat64(numbers + 8 * at, true);
    }
    asked.push(said);
    const answer = (at, value) => view.setFloat64(numbers + 8 * at, value, true);
    if (op === 51) {
      // No ground where x is not above zero; else a thing, a height, a normal and layers.
      const found = view.getFloat64(numbers, true) > 0, z = view.getFloat64(numbers + 8, true);
      for (let at = 0; at < 11; at++) answer(at, !found ? 0 : [3, 1, sum, 0, 1, 0, Math.min(4, z)][at] ?? at - 6.5);
    } else if (takes > 0) for (let at = 0; at < 4; at++) answer(at, sum * (at + 1) + op);
    else {
      answer(0, units);
      answer(1, 1);
    }
    return 0;
  },
  math: (which, x, y) => x / 2 + y + which,
};
const { instance } = await WebAssembly.instantiate(readFileSync(file), { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) instance.exports.frost_chunk(which, k); } }, engine });
for (const call of calls) {
  const [name, ...given] = call.split(",");
  asked = [];
  try {
    const got = instance.exports[name](...given.map(Number));
    console.log(`${call} = ${typeof got === "bigint" ? BigInt.asUintN(64, got) : got}${asked.map((one) => " | " + one).join("")}`);
  } catch (error) {
    if (!(error instanceof WebAssembly.RuntimeError)) throw error;
    // A stop that says something has a mark on its line (`fusion::SAID`); the line is held here.
    console.log(`${call} stop ${instance.exports.frost_stopped() & ~(1 << 27 | 1 << 25)}`);
  }
}
