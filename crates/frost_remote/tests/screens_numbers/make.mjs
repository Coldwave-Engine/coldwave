// Writes `table.tsv` beside it: what JavaScript answers for each number conversion a
// game's screens make (the guide's "Numbers and text"), the oracle the engine's screens
// are held to by `../screens_numbers.rs`. Run with node from this folder:
//
//     node make.mjs > table.tsv
//
// The inputs are the hand-picked cases below, then those the same small random sequence
// as the test's first version made (xorshift from 0x2545f4914f6cdd1d): 32 rounds of 80
// numbers and 80 texts, each asked six ways.

const header = [
  "# What JavaScript answers for each conversion a game's screens make: the oracle of",
  "# crates/frost_remote/tests/screens_numbers.rs. Made by `node make.mjs > table.tsv`",
  `# with node ${process.version}. Columns: kind, input, argument (or -), JavaScript's text.`,
  "# A number is written as JavaScript writes it (it reads back to the same bits); a text",
  "# as it is. Kinds: string String(n), fixed n.toFixed(d), round String(Math.round(n)),",
  "# number String(Number(t)), float String(parseFloat(t)), int String(parseInt(t, r)).",
];

let state = 0x2545f4914f6cdd1dn;
const mask = (1n << 64n) - 1n;
function next() {
  state ^= (state << 13n) & mask;
  state ^= state >> 7n;
  state ^= (state << 17n) & mask;
  return state;
}
const below = (n) => Number(next() % BigInt(n));
const bits = (b) => {
  const view = new DataView(new ArrayBuffer(8));
  view.setBigUint64(0, b);
  return view.getFloat64(0);
};
function double() {
  let n;
  switch (below(7)) {
    case 0: n = below(2000001) - 1000000; break;
    case 1: n = (below(2000001) - 1000000) / 1000; break;
    case 2: n = bits(next()); break;
    case 3: n = below(1000) * 10 ** -below(12); break;
    case 4: n = (below(1000) + 0.5) * 10 ** (below(25) - 3); break;
    case 5: n = below(100000) / 8; break;
    default: n = bits(next()) % 1e6;
  }
  return Number.isFinite(n) ? n : 0;
}
const PARTS = [" ", "-", "+", "0x", "0b", "0o", "1", "7", "42", "9", ".", "e", "E", "Infinity", "f", "kg"];
function text() {
  const count = 1 + below(5);
  let out = "";
  for (let i = 0; i < count; i++) out += PARTS[below(PARTS.length)];
  return out;
}

const rows = [];
const write = (n) => (Object.is(n, -0) ? "-0" : String(n));
const ask = {
  string: (n) => String(n),
  fixed: (n, d) => n.toFixed(d),
  round: (n) => String(Math.round(n)),
  number: (t) => String(Number(t)),
  float: (t) => String(parseFloat(t)),
  int: (t, r) => String(r === undefined ? parseInt(t) : parseInt(t, r)),
};
const number = (kind, n, arg) => rows.push([kind, write(n), arg ?? "-", ask[kind](n, arg)]);
const textual = (kind, t, arg) => rows.push([kind, t, arg ?? "-", ask[kind](t, arg)]);

// Hand-picked: ties and their neighbours, large and tiny magnitudes, -0, exponent forms.
for (const n of [0, -0, 0.1 + 0.2, 100, 1e20, 1e21, 1.5e21, 1e-6, 1e-7, 123456789012345680000,
  5e-324, 1.7976931348623157e308, -1e-7, 0.000001, 4.35, 2 ** 53, 2 ** 53 + 2]) {
  number("string", n);
}
for (const [n, d] of [[1.005, 2], [2.5, 0], [0.5, 0], [1.5, 0], [-1.5, 0], [-2.5, 0], [1.45, 1],
  [8.345, 2], [1.255, 2], [0.000001, 7], [123.456, 7], [1e21, 2], [9.999e20, 2], [-0, 2],
  [-0.004, 2], [0.045, 2], [1e-10, 5], [5e-324, 3], [12345.6789, 0], [0.5, 7]]) {
  number("fixed", n, d);
}
for (const n of [2.5, -2.5, 0.5, -0.5, 0.49999999999999994, -0.49999999999999994, 1.5, -1.5,
  4503599627370495.5, -0, 1e21]) {
  number("round", n);
}
for (const t of ["", " ", " 42 ", "0x1F", "0X1f", "0b101", "0o17", "0x", "1e3", "-1e-3", "1E+2",
  "Infinity", "-Infinity", "+Infinity", ".5", "5.", "-.5", "abc", "12px", "+7", "--1", "1_000",
  "0.1e-2", "00012", "-0", "9007199254740993"]) {
  textual("number", t);
}
// Whole numbers written after a prefix, at and around 2^53, 2^64 and past what a double holds:
// each is rounded to the nearest double, a tie to the even one.
const wide = ["0x1FFFFFFFFFFFFF", "0x20000000000000", "0x20000000000001", "0x20000000000002",
  "0x20000000000003", "0x3FFFFFFFFFFFFF", "0x40000000000001", "0x40000000000002", "0x40000000000006",
  "0xFFFFFFFFFFFFFFFF", "0x10000000000000000", "0x10000000000000001", "0x1FFFFFFFFFFFFF800",
  "0x1FFFFFFFFFFFFF801", "0x1FFFFFFFFFFFFFC00", "0x0000000000000000000000001", "0x" + "F".repeat(256),
  "0x" + "F".repeat(255), "0b" + "1".repeat(54), "0b1" + "0".repeat(52) + "1", "0o" + "7".repeat(20),
  "0o1000000000000000001", "0X1f", "0B11", "0O17"];
for (const t of wide) {
  textual("number", t);
  textual("int", t.slice(2), { x: 16, X: 16, b: 2, B: 2, o: 8, O: 8 }[t[1]]);
}
for (const t of ["3.14abc", "  -.5e2x", "Infinity and", "e5", "", ".e1", "1e", "1e+", "-0",
  "  +12.5e-1kg", "0x10"]) {
  textual("float", t);
}
for (const [t, r] of [["0x1A"], ["0x1A", 16], ["1A", 16], ["101", 2], ["  -42px"], ["9007199254740993"],
  ["1e3"], ["", 10], ["z", 36], ["-0"], ["0b11"], ["12", 10]]) {
  textual("int", t, r);
}

// The random rounds.
for (let round = 0; round < 32; round++) {
  const numbers = Array.from({ length: 80 }, double);
  const words = Array.from({ length: 80 }, text);
  numbers.forEach((n, i) => {
    number("string", n);
    number("fixed", n, below(8));
    number("round", n);
    textual("number", words[i]);
    textual("float", words[i]);
    const r = [undefined, 16, 2][below(3)];
    textual("int", words[i], r);
  });
}

console.log(header.join("\n"));
for (const row of rows) console.log(row.join("\t"));
