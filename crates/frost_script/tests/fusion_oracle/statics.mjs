// Test only: calls a module's ways in one after another, each `NAME,ARG,ARG...`, and prints
// what each gave back (64 bits as a `ulong`), or the line a stop named (the arena's mark
// kept as it is).
import { readFileSync } from "node:fs";
const [file, ...calls] = process.argv.slice(2);
// The module's own 64 KiB, the step's arena, the statics area after it and its room.
const memory = new WebAssembly.Memory({ initial: 400 });
const { instance } = await WebAssembly.instantiate(readFileSync(file), { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) instance.exports.frost_chunk(which, k); } } });
for (const call of calls) {
  const [name, ...given] = call.split(",");
  try {
    const got = instance.exports[name](...given.map(Number));
    // Sixty-four bits come as a BigInt with a sign: written as a `ulong`, as C# writes one.
    console.log(`${call} = ${typeof got === "bigint" ? BigInt.asUintN(64, got) : got}`);
  } catch (error) {
    if (!(error instanceof WebAssembly.RuntimeError)) throw error;
    console.log(`${call} stop ${instance.exports.frost_stopped()}`);
  }
}
