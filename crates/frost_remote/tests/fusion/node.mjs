// A native test lends serialized world columns to the exact page door. No .NET here.
// Input/output are binary bytes in JSON, so even negative zero keeps its bits.
import { appendFileSync, readFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
import vm from 'node:vm';
const [moduleFile, pageFile, ...descriptions] = process.argv.slice(2);
const heapLog = process.env.FROST_FUSION_HEAP_LOG;
const memory = new WebAssembly.Memory({initial: 200});
const scripts = descriptions.map(file => {
  const text = readFileSync(file, 'utf8');
  const value = key => text.split('\n').find(l => l.startsWith(key)).slice(key.length).trim();
  const statics = text.split('\n').find(l => l.startsWith('statics '));
  return { entry: Number(value('compiled ')), wants: value('wants ').split(/\s+/).filter(Boolean), keeps: value('keeps ').split(/\s+/).filter(Boolean), arena: text.split('\n').some(l => l.startsWith('arena ')), statics: statics ? Number(statics.slice(8)) : 0, saves: text.split('\n').includes('saves'), counters: text.split('\n').filter(l => l.startsWith('counter ')).length, known: null };
});
// A module with static fields keeps them, and what they hold, in an area right after the
// step's arena, from step to step, and the area's room after it: all taken once, below what
// each step is lent. A page makes the area larger as its heap fills; here it begins with a
// heap of 64 MiB in place of 4, which no game of these tests fills.
const statics = Math.max(0, ...scripts.map(script => script.statics));
const area = (statics >= (4 << 20) ? statics - (4 << 20) + (64 << 20) : statics + 15) & ~15;
const roomAt = 65536 + (8 << 20) + area, roomEnd = roomAt + 2 * area;
const floor = statics ? roomEnd : 65536;
const context = { frost: {}, WebAssembly, DataView, files: [readFileSync(moduleFile)], names: ['compiled.wasm'] };
// The page fills this mark with the engine's answers for a module that asks; these modules ask nothing.
vm.runInNewContext(readFileSync(pageFile, 'utf8').replace('__FUSION_ENGINE__', ''), context);
await context.frost.loadFusion({exports: {memory}});
// A growing player's views detach. Exercise that before every run through the door.
memory.grow(1 + Math.max(0, Math.ceil((floor - memory.buffer.byteLength) / 65536)));
// What a script's static fields hold, as the world keeps it (`lent.rs`, `statics_text`):
// a whole number written out, `nan`, or `x` and the sixteen digits of its bits.
const bits = new DataView(new ArrayBuffer(8));
const written = numbers => Array.from(numbers, x => Number.isNaN(x) ? 'nan' : Number.isInteger(x) && Math.abs(x) < 2 ** 53 && !Object.is(x, -0) ? String(x) : (bits.setFloat64(0, x), 'x' + bits.getBigUint64(0).toString(16).padStart(16, '0'))).join(' ');
const read = text => text.split(' ').filter(Boolean).map(w => w === 'nan' ? NaN : w[0] === 'x' ? (bits.setBigUint64(0, BigInt('0x' + w.slice(1))), bits.getFloat64(0)) : Number(w));
const lines = createInterface({input: process.stdin});
for await (const line of lines) {
  const request = JSON.parse(line);
  let next = floor;
  const take = bytes => { const at = next; next = (next + bytes + 15) & ~15; if (next > memory.buffer.byteLength) memory.grow(Math.ceil((next - memory.buffer.byteLength) / 65536)); return at; };
  const put = bytes => { const at = take(bytes.length); new Uint8Array(memory.buffer, at, bytes.length).set(bytes); return at; };
  const word = (at, n) => new DataView(memory.buffer).setUint32(at, n, true);
  // A step of a script after the last: the door's own (`fusion/emit/door.rs`). The module's
  // classes begin (`count`), a script's static fields are handed out (`count + 1 + at`),
  // the statics area is emptied (`2 * count + 1`) or a script's are put back from numbers
  // at the top of the arena (`2 * count + 2 + at`).
  const count = scripts.length, arenaEnd = 65536 + (8 << 20);
  // The loan's words 11 and 12 are where the area's room is, and the area says how large it is.
  const lend = loan => { word(loan + 40, 0); word(loan + 44, roomAt); word(loan + 48, roomEnd); if (statics) word(arenaEnd + 8, area); };
  const door = (script, one = 0, two = 0, wants = 0) => {
    const loan = take(64);
    [script, one, two, 0, 0, 0, 2, 0xffffffff, 65536, arenaEnd].forEach((n, i) => word(loan + i * 4, n));
    lend(loan);
    context.frost.fusion(loan);
    const view = new DataView(memory.buffer), result = view.getInt32(loan + 28, true);
    if (result !== wants) throw new Error(`the door's step ${script} answered ${result}`);
    return [view.getUint32(loan + 4, true), view.getUint32(loan + 8, true)];
  };
  // After the run, where each of the library's counters is in it (`fusion/kept.rs`): not the world's.
  const handed = at => { const [where, many] = door(count + 1 + at); return written(new Float64Array(memory.buffer.slice(where, where + (many - scripts[at].counters) * 8))); };
  // The world keeps other static fields than the module has: it was put back to another moment.
  const saving = scripts.map((script, at) => script.saves ? at : -1).filter(at => at >= 0);
  if (!request.fresh && saving.some(at => (request.statics[at] ?? null) !== scripts[at].known)) {
    if (saving.every(at => request.statics[at] != null)) door(2 * count + 1);
    else { new Uint8Array(memory.buffer, arenaEnd, area).fill(0); door(count, 0, 0, 1); }
    for (const at of saving) {
      if (request.statics[at] != null) {
        const numbers = read(request.statics[at]), where = (roomEnd - numbers.length * 8) & ~7;
        new Float64Array(memory.buffer, where, numbers.length).set(numbers);
        door(2 * count + 2 + at, where, numbers.length);
      }
      scripts[at].known = handed(at);
    }
  }
  const parts = {};
  for (const [name, part] of Object.entries(request.parts || {})) {
    const columns = part.columns.map(put), table = take(columns.length * 4);
    columns.forEach((at, i) => word(table + i * 4, at));
    parts[name] = { ...part, columns, table };
  }
  const kept = [];
  for (let i = 0; i < scripts.length; i++) {
    const script = scripts[i], state = request.fresh ? take(script.keeps.length * 8) : put(request.kept[i]);
    const table = take(script.wants.length * 4), counts = take(script.wants.length * 8), loan = take(64);
    // A module with the step's arena is told where it is in words 8 and 9, as the player tells it.
    const arena = statics ? 65536 : script.arena && !request.fresh ? take(8 << 20) : 0;
    word(loan + 32, arena); word(loan + 36, arena ? arena + (8 << 20) : 0);
    if (!request.fresh) script.wants.forEach((name, i) => { word(table + i * 4, parts[name].table); word(counts + i * 8, parts[name].rows); word(counts + i * 8 + 4, parts[name].slots); });
    [script.entry, table, counts, state, request.dt || 0, request.slots || 0, request.fresh ? 1 : 2, 0xffffffff].forEach((n, i) => word(loan + i * 4, n));
    lend(loan);
    const began = performance.now();
    context.frost.fusion(loan);
    const result = new DataView(memory.buffer).getInt32(loan + 28, true);
    if (result) throw new Error(`script ${i} stopped: ${result}`);
    // For a person measuring the collector: how much of the persistent heap is used after
    // each step, and how long the step took, one line a step into the file named.
    if (heapLog && statics && !request.fresh) appendFileSync(heapLog, `${new DataView(memory.buffer).getUint32(arenaEnd + 4, true) - arenaEnd} ${(performance.now() - began).toFixed(4)}\n`);
    kept.push(Array.from(new Uint8Array(memory.buffer, state, script.keeps.length * 8)));
    if (script.saves) script.known = handed(i);
  }
  const output = {};
  for (const [name, part] of Object.entries(parts)) output[name] = part.columns.map((at, i) => Array.from(new Uint8Array(memory.buffer, at, request.parts[name].columns[i].length)));
  console.log(JSON.stringify({parts: output, kept, statics: scripts.map(script => script.known)}));
}
