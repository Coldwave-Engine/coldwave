// Test only: `reach.cs` as Fusion's module, each way in called as `heap.mjs` calls one,
// with the stand-in for the engine that `RunReach.cs` has for .NET's library: it writes
// down every call it is handed (its number, the script's line and its texts) and answers
// text made of what it was asked, as much of it as the call has room for, and how long
// all of it is: `node reach.mjs reach.wasm NAME,ARG ...`.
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
    const given = [];
    for (let at = 0; at < many; at++) {
      const length = view.getInt32(lengths + 4 * at, true);
      let text = "";
      for (let k = 0; k < length; k++) text += String.fromCharCode(view.getUint16(texts + 2 * (units + k), true));
      given.push(text);
      said += " " + quoted(text);
      units += length;
    }
    asked.push(said);
    const answer = (at, value) => view.setFloat64(numbers + 8 * at, value, true);
    const first = view.getFloat64(numbers, true);
    let text = null;
    if (op === 3) {
      text = given[0] === "Long" ? Array.from({ length: Number(given[1]) }, (_, at) => String.fromCharCode(97 + (at % 26))).join("")
        : `${given[0]}.${given[1]}:${first}é😀"`;
    } else if (op === 64) {
      text = ["", "PadA", "Left\nSpace\nPadB", Array.from({ length: 70 }, (_, at) => "Key" + String(at).padStart(2, "0")).join("\n")][Math.trunc(first)] ?? "Escape\n\nQ";
    } else if (op === 8) answer(0, given[0].charCodeAt(given[0].length - 1) - 48);
    else if (op === 9) {
      const which = Math.trunc(first);
      [which + 1, 1, which + 2, which * 3, (which % 4) - 1, which * 1.5].forEach((value, at) => answer(at, value));
      text = which % 4 === 3 ? "said " + given[0] + which + (which === 7 ? "-".repeat(300) : "") : "not text";
    } else {
      answer(0, units);
      answer(1, 1);
    }
    if (text === null) return 0;
    for (let at = 0; at < text.length && at < room; at++) view.setUint16(back + 2 * at, text.charCodeAt(at), true);
    return text.length;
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
    console.log(`${call} stop ${instance.exports.frost_stopped() & ~(1 << 27 | 1 << 25)}`);
  }
}
