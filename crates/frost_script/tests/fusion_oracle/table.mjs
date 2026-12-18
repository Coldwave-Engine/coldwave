// Test only: `table.cs` as Fusion's module, each way in called as `flow.mjs` calls one
// (a stop's words read out of the module's memory as a player reads them), with the
// stand-in for the engine that `RunTable.cs` has for .NET's library: it answers `Data.Get`
// of a name with that file of `tables.txt`, as much of it as the call has room for and how
// long all of it is, refuses a name with no file there, and writes down every call it is
// handed: `node table.mjs table.wasm tables.txt NAME,ARG ...`.
import { readFileSync } from "node:fs";
const [file, tables, ...calls] = process.argv.slice(2);
const SAID = 1 << 27, REFUSED = 1 << 25, SAID_AT = 40, ELEMENTS = 8;
// A field of `tables.txt` as the characters it stands for.
const plain = (field) => field.replace(/\\(u[0-9a-f]{4}|.)/g, (_, mark) =>
  mark[0] === "u" ? String.fromCharCode(parseInt(mark.slice(1), 16)) : mark === "z" ? "" : mark === "t" ? "\t" : mark === "n" ? "\n" : mark);
const files = new Map();
let name = "", entries = [];
for (const line of [...readFileSync(tables, "utf8").split("\n").slice(0, -1), "== "]) {
  if (line.startsWith("#")) continue;
  if (!line.startsWith("== ")) {
    entries.push(line.split("\t").map(plain).join("\u001f"));
    continue;
  }
  if (name !== "") files.set(name, entries.join("\u001e"));
  [name, entries] = [line.slice(3), []];
}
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
    if (op !== 50) return 0;
    const text = files.get(given[0]);
    if (text === undefined) return -1;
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
    console.log(`${call} = ${got}${asked.map((one) => " | " + one).join("")}`);
  } catch (error) {
    if (!(error instanceof WebAssembly.RuntimeError)) throw error;
    const line = instance.exports.frost_stopped();
    let words = "";
    if (line & SAID) {
      const at = view.getUint32(SAID_AT, true);
      for (let unit = 0; unit < view.getInt32(at, true); unit++)
        words += String.fromCharCode(view.getUint16(at + ELEMENTS + unit * 2, true));
      words = " " + words;
    }
    console.log(`${call} stop ${line & ~(SAID | REFUSED)}${words}`);
  }
}
