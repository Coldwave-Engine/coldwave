// Test only: `calls.cs` as Fusion's module, with a stand-in for the engine that writes
// down every call it is asked (which, its line, its fourteen numbers, its texts) and
// answers numbers made from the call's own: `node calls.mjs calls.wasm`. Three steps, one
// of them refused by the stand-in, which must stop the step on the line that asked.
import { readFileSync } from "node:fs";
// The module's own 64 KiB, the step's arena (a sine of a huge number takes its digits of
// 2/pi from it) and a page more, where the columns and what is kept are.
const memory = new WebAssembly.Memory({ initial: 130 });
const view = new DataView(memory.buffer);
const lines = [];
let asked = 0, refuse = -1;
const show = (x) => Object.is(x, -0) ? "-0" : String(x);
const engine = {
  call(op, numbers, texts, lengths, many, back, room, line) {
    op &= 0xffff; // the call, without its site above it (`csharp/calls/sites.rs`)
    const given = [];
    for (let at = 0; at < 14; at++) given.push(view.getFloat64(numbers + 8 * at, true));
    while (given.length && given[given.length - 1] === 0) given.pop();
    const said = [];
    for (let at = 0, unit = texts; at < many; at++) {
      const length = view.getInt32(lengths + 4 * at, true);
      let text = "";
      for (let k = 0; k < length; k++, unit += 2) text += String.fromCharCode(view.getUint16(unit, true));
      said.push(JSON.stringify(text));
    }
    lines.push(`call ${op} line ${line} [${given.map(show).join(" ")}] ${said.join(" ")} back ${back} room ${room}`);
    if (asked++ === refuse) return -1;
    // What the engine answers: every number of the buffer, made from the call.
    for (let at = 0; at < 14; at++) view.setFloat64(numbers + 8 * at, ((op * 7 + at * 3 + asked) % 5) + at / 4, true);
    return 0;
  },
  math(which, x, y) {
    lines.push(`math ${which} ${show(x)} ${show(y)}`);
    return x / 2 + y + which;
  },
};
const sim = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(process.argv[2])), { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) sim.frost_chunk(which, k); } }, engine }).exports;
const takes = readFileSync(process.argv[2] + ".takes", "utf8").trim().split("\n").map((line) => line.split(": "))
  .find(([name]) => name === "asks_step")[1].split(", ").map((take) => take.split(" "));
const ROWS = 5, X = 129 << 16, VX = X + 4096, GAME = X + 8192;
const x = new Float32Array(memory.buffer, X, ROWS), vx = new Float32Array(memory.buffer, VX, ROWS);
for (let i = 0; i < ROWS; i++) { x[i] = i; vx[i] = 10 * i; }
const given = takes.map(([what, part, field]) => what === "value" ? 0.25 : what === "state" ? GAME : what === "rows" ? ROWS : field === "x" ? X : VX);
for (const [step, refused] of [[1, -1], [2, 20], [3, -1]]) {
  [asked, refuse] = [0, refused];
  let stopped = "";
  try { sim.asks_step(...given); } catch (trap) {
    if (!(trap instanceof WebAssembly.RuntimeError)) throw trap;
    stopped = ` stop ${sim.frost_stopped() & ~(1 << 25)}`;
  }
  lines.push(`step ${step}${stopped}: turns ${view.getInt32(GAME, true)} hero ${view.getInt32(GAME + 4, true)} ${view.getInt32(GAME + 8, true)} drawn ${view.getFloat64(GAME + 16, true)} x ${Array.from(x).join(" ")}`);
}
console.log(lines.join("\n"));
