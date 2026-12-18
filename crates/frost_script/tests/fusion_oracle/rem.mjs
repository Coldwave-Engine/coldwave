// The remainder of two floats, and of two doubles, by their bits: `node rem.mjs rem.wasm`. The engine's own
// remainder is the one place Fusion reads a float's bits (`emit/held.rs`), so it is held
// here to what makes that safe: for every not-a-number, of either sign and any payload,
// on either side, the answer is a not-a-number, and nothing else of the answer depends
// on which. Prints how many pairs were tried, or the first that broke it.
import { readFileSync } from "node:fs";
const memory = new WebAssembly.Memory({ initial: 1 });
const made = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(process.argv[2])), { env: { memory, chunks: (which, count) => { for (let k = 0; k < count; k++) made.frost_chunk(which, k); } } }).exports;
const nans = [0x7fc00000, 0xffc00000, 0x7fc01234, 0xffc01234, 0x7f800001, 0xff800001, 0x7fa00000, 0xffffffff, 0x7fffffff];
const numbers = [0x00000000, 0x80000000, 0x3f800000, 0xc0200000, 0x00000001, 0x807fffff, 0x7f7fffff, 0x7f800000, 0xff800000, 0x41c80000];
const nan = (bits) => (bits & 0x7fffffff) >>> 0 > 0x7f800000;
let tried = 0;
for (const odd of nans) {
  for (const other of [...numbers, ...nans]) {
    for (const [x, y] of [[odd, other], [other, odd]]) {
      const answer = made.rem(x | 0, y | 0) >>> 0;
      tried++;
      if (!nan(answer)) {
        console.log(`rem(${x.toString(16)}, ${y.toString(16)}) is ${answer.toString(16)}, a number`);
        process.exit(0);
      }
    }
  }
}
// And of two numbers the answer is C#'s, which a not-a-number's neighbours do not move.
const pairs = [[0x40a00000, 0x40400000, 0x40000000], [0xc0a00000, 0x40400000, 0xc0000000], [0x3f800000, 0x7f800000, 0x3f800000]];
for (const [x, y, want] of pairs) {
  const answer = made.rem(x | 0, y | 0) >>> 0;
  if (answer !== want) {
    console.log(`rem(${x.toString(16)}, ${y.toString(16)}) is ${answer.toString(16)}, not ${want.toString(16)}`);
    process.exit(0);
  }
}
// The same of two doubles, by their 64 bits.
const nans64 = [0x7ff8000000000000n, 0xfff8000000000000n, 0x7ff8000000001234n, 0xfff8000000001234n, 0x7ff0000000000001n, 0xfff0000000000001n, 0x7ff4000000000000n, 0xffffffffffffffffn, 0x7fffffffffffffffn];
const numbers64 = [0x0000000000000000n, 0x8000000000000000n, 0x3ff0000000000000n, 0xc004000000000000n, 0x0000000000000001n, 0x800fffffffffffffn, 0x7fefffffffffffffn, 0x7ff0000000000000n, 0xfff0000000000000n, 0x4039000000000000n];
const nan64 = (bits) => (bits & 0x7fffffffffffffffn) > 0x7ff0000000000000n;
const rem64 = (x, y) => BigInt.asUintN(64, made.rem64(BigInt.asIntN(64, x), BigInt.asIntN(64, y)));
let wide = 0;
for (const odd of nans64) {
  for (const other of [...numbers64, ...nans64]) {
    for (const [x, y] of [[odd, other], [other, odd]]) {
      const answer = rem64(x, y);
      wide++;
      if (!nan64(answer)) {
        console.log(`rem64(${x.toString(16)}, ${y.toString(16)}) is ${answer.toString(16)}, a number`);
        process.exit(0);
      }
    }
  }
}
// 5 % 3 is 2, -5 % 3 is -2, 1 % infinity is 1, and the least number % 3 is itself.
const pairs64 = [[0x4014000000000000n, 0x4008000000000000n, 0x4000000000000000n], [0xc014000000000000n, 0x4008000000000000n, 0xc000000000000000n],
  [0x3ff0000000000000n, 0x7ff0000000000000n, 0x3ff0000000000000n], [0x0000000000000001n, 0x4008000000000000n, 0x0000000000000001n]];
for (const [x, y, want] of pairs64) {
  const answer = rem64(x, y);
  if (answer !== want) {
    console.log(`rem64(${x.toString(16)}, ${y.toString(16)}) is ${answer.toString(16)}, not ${want.toString(16)}`);
    process.exit(0);
  }
}
console.log(`${tried} pairs of floats and ${wide} of doubles with a not-a-number: every answer a not-a-number`);
