// Simulation harness for the emitted demo module. No renderer, Rust player, or .NET.
// The JS companion reproduces setup.luau's seeded kick preparation. Report that cost
// separately from the door, and include it in the total. This is not a web-player FPS.
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { performance } from 'node:perf_hooks';
import { loadavg } from 'node:os';
const [folder, countText = '1000', stepsText = '360'] = process.argv.slice(2);
const count = Number(countText), steps = Number(stepsText), warm = 30;
const description = readFileSync(folder + '/motion.cs', 'utf8');
const lines = description.split('\n');
const schema = new Map(lines.filter(l => l.startsWith('schema ')).map(l => { const [, name, ...fields] = l.split(' '); return [name, fields]; }));
const wants = lines.find(l => l.startsWith('wants ')).slice(6).trim().split(' ');
const memory = new WebAssembly.Memory({ initial: Math.ceil((count * 128 + 1048576) / 65536) });
const context = { frost: {}, WebAssembly, DataView, files: [readFileSync(folder + '/compiled.wasm')], names: ['compiled.wasm'] };
vm.runInNewContext(readFileSync(new URL('../../crates/frost_platform/src/web/fusion.js', import.meta.url), 'utf8').replace('__FUSION_ENGINE__', ''), context);
await context.frost.loadFusion({exports: {memory}});
let next = 65536;
const take = bytes => { const at = next; next = (next + bytes + 15) & ~15; return at; };
const view = new DataView(memory.buffer), parts = {};
const word = (at, value) => view.setUint32(at, value, true);
for (const name of wants) {
  const rows = name === 'Transform' ? count + 3 : name === 'Bunny' ? count : 1;
  const pointers = [], fields = {};
  for (const field of schema.get(name)) {
    const [key, kind] = field.split(':');
    const Type = {f32: Float32Array, f64: Float64Array, i32: Int32Array, u32: Uint32Array, bool: Uint8Array}[kind];
    const at = take(rows * (Type?.BYTES_PER_ELEMENT || 0));
    pointers.push(at); fields[key] = Type ? new Type(memory.buffer, at, rows) : null;
  }
  const slots = take(rows * 4), bySlot = take((count + 4) * 4), uses = take((count + 4) * 4);
  const by = new Int32Array(memory.buffer, bySlot, count + 4); by.fill(-1);
  for (let row = 0; row < rows; row++) {
    const slot = name === 'Bunny' ? row + 4 : name === 'Transform' ? row + 1 : 0;
    word(slots + row * 4, slot); by[slot] = row;
  }
  pointers.push(slots, bySlot, uses);
  const table = take(pointers.length * 4); pointers.forEach((p, i) => word(table + i * 4, p));
  parts[name] = { rows, fields, table };
}
const table = take(wants.length * 4), counts = take(wants.length * 8), state = take(8), loan = take(32);
wants.forEach((name, i) => { word(table + i * 4, parts[name].table); word(counts + i * 8, parts[name].rows); word(counts + i * 8 + 4, count + 4); });
[0, table, counts, state, 0, count + 4, 2, 0].forEach((v, i) => word(loan + i * 4, v));
view.setFloat32(loan + 16, 1 / 60, true);
const dt = Math.fround(1 / 60), bunny = parts.Bunny.fields, transform = parts.Transform.fields;
let rng = 17n;
const mask = (1n << 64n) - 1n;
function bits() {
  rng = (rng + 0x9e3779b97f4a7c15n) & mask;
  let z = rng;
  z = ((z ^ (z >> 30n)) * 0xbf58476d1ce4e5b9n) & mask;
  z = ((z ^ (z >> 27n)) * 0x94d049bb133111ebn) & mask;
  return z ^ (z >> 31n);
}
const random = () => Number(bits() >> 40n) / 16777216;
for (let i = 0; i < count; i++) {
  transform.x[i + 3] = 16 + random() * 928;
  transform.y[i + 3] = 160 + random() * 280;
  bits(); // the tint draw consumes one SplitMix64 value, just as below(5) does
  bunny.vx[i] = (random() - 0.5) * 500;
  bunny.vy[i] = random() * 300;
}
const totals = [], doors = [], load = loadavg();
for (let step = 0; step < steps; step++) {
  const start = performance.now();
  for (let i = 0; i < count; i++) {
    const vy = bunny.vy[i] - 980 * dt, y = transform.y[i + 3] + vy * dt;
    bunny.kick[i] = y < 30 && random() > 0.5 ? random() * 360 : -1;
  }
  const call = performance.now(); context.frost.fusion(loan); const end = performance.now();
  if (view.getInt32(loan + 28, true)) throw new Error('Fusion stopped');
  if (step >= warm) { totals.push(end - start); doors.push(end - call); }
}
let hash = 0xcbf29ce484222325n;
for (const column of [transform.x.subarray(3), transform.y.subarray(3), bunny.vx, bunny.vy]) {
  for (const byte of new Uint8Array(column.buffer, column.byteOffset, column.byteLength)) hash = ((hash ^ BigInt(byte)) * 0x100000001b3n) & mask;
}
const spread = values => { values.sort((a,b) => a-b); return {median_ms: values[Math.floor(values.length/2)], p99_ms: values[Math.floor(values.length*.99)]}; };
console.log(JSON.stringify({count, steps, warm, load, total: spread(totals), door: spread(doors), motion_hash: hash.toString(16).padStart(16,'0'), rng: rng.toString(16)}));
