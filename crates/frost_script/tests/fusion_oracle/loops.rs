//! Random loops over arrays, lists and small objects, written as C#, with indexes at and
//! past the edges: what the optimiser's proofs are about (docs/fusion-native.md, "The
//! optimiser"). One program is one static method of two `int`s that gives back an `int`,
//! every statement on a line of its own, so that a stop names where. A program is its
//! seed and nothing else: `program(seed)` writes the same text on every machine.
//!
//! Each compiled program, on every pair of `GIVEN`, gives in node what it gives under
//! .NET and stops on the line .NET throws on, with every pass of the optimiser, with
//! none, and with each left out; and as machine code. (Random arithmetic has a generator of its own on the
//! branch `netwasmoracle2`; this one stands beside it and shares nothing.)
//!
//! A body also gives the names its loops go over another value (`another`), and an operand
//! the name it belongs to (`turned`): C# goes on over what a loop began with, and reads
//! what an operand is of before the operand. The shapes that went wrong once, each alone,
//! are in `RENAMED`.

/// A linear congruential generator: the same numbers everywhere, and no crate.
struct Dice(u64);
impl Dice {
    fn next(&mut self, below: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % below
    }
    fn pick<'p>(&mut self, of: &[&'p str]) -> &'p str {
        of[self.next(of.len())]
    }
    fn one_in(&mut self, of: usize) -> bool {
        self.next(of) == 0
    }
}

/// How long a list gets: a loop up to a list's count that adds to the list ends, and with it
/// every program.
const MOST: usize = 24;

/// What a program has to go over: arrays `x0`.., lists `l0`.., spans `s0`.., a text `w`, a
/// `Crate` (an object with an array, a list and a count of its own) and a `Cell` that may
/// be none.
struct Has {
    arrays: usize,
    lists: usize,
    spans: usize,
    /// What each array was made as long as.
    sizes: Vec<&'static str>,
}

impl Has {
    fn array(&self, dice: &mut Dice) -> String {
        format!("x{}", dice.next(self.arrays))
    }
    fn list(&self, dice: &mut Dice) -> String {
        format!("l{}", dice.next(self.lists))
    }
    fn span(&self, dice: &mut Dice) -> String {
        format!("s{}", dice.next(self.spans))
    }
    /// What a `foreach` goes over: anything with elements, the text too.
    fn walked(&self, dice: &mut Dice) -> String {
        match dice.next(8) {
            0 | 1 => self.list(dice),
            2 | 3 => self.span(dice),
            4 => self.array(dice),
            5 => "crate.Rows".to_owned(),
            6 => "crate.Items".to_owned(),
            _ => "w".to_owned(),
        }
    }
    /// One of the names given another value: what a loop inside or around goes over, or not.
    fn another(&self, dice: &mut Dice) -> String {
        let (array, list, span) = (self.array(dice), self.list(dice), self.span(dice));
        match dice.next(12) {
            0 | 1 => format!("{list} = {};", self.list(dice)),
            2 | 3 => format!("{list} = new List<int> {{ t, 5, 6 }};"),
            4 => format!("(l0, {list}) = ({list}, l0);"),
            5 => format!("{array} = {};", self.array(dice)),
            6 => format!("{span} = {array};"),
            7 => format!("{span} = {};", self.span(dice)),
            8 => format!("{span} = {}.Slice({});", self.span(dice), dice.pick(&["0", "1", "m"])),
            9 => format!("crate.Rows = {list};"),
            10 => "crate = new Crate(m, n);".to_owned(),
            _ => format!("w = {};", dice.pick(&["\"\"", "\"zz\"", "\"longer than it was\""])),
        }
    }
    /// An array, a list or a span asked for something whose operand gives its name another.
    fn turned(&self, dice: &mut Dice) -> String {
        let (array, list, span) = (self.array(dice), self.list(dice), self.span(dice));
        match dice.next(8) {
            0 => format!("t += {array}[({array} = {}).Length - 1];", self.array(dice)),
            1 => format!("t += {list}[({list} = {}).Count - 1];", self.list(dice)),
            2 => format!("t += {span}[({span} = {}).Length - 1];", self.span(dice)),
            3 => format!("if ({list}.Count < {MOST}) {list}.Add(({list} = {}).Count);", self.list(dice)),
            4 => format!("{list}.RemoveAt(({list} = {}).Count - 1);", self.list(dice)),
            5 => format!("{list}[0] = ({list} = {}).Count;", self.list(dice)),
            6 => format!("{array}[0] = ({array} = {}).Length;", self.array(dice)),
            _ => format!("t += w[(w = {}).Length - 1];", dice.pick(&["\"q\"", "\"pqr\""])),
        }
    }
    /// Something with elements, and how long it says it is.
    fn gone_over(&self, dice: &mut Dice) -> (String, String) {
        match dice.next(7) {
            5 => {
                let span = self.span(dice);
                (span.clone(), format!("{span}.Length"))
            }
            6 => ("crate.Rows".to_owned(), "crate.Rows.Count".to_owned()),
            0 | 1 => {
                let array = self.array(dice);
                (array.clone(), format!("{array}.Length"))
            }
            2 => {
                let list = self.list(dice);
                (list.clone(), format!("{list}.Count"))
            }
            3 => ("crate.Items".to_owned(), "crate.Count".to_owned()),
            _ => (self.array(dice), dice.pick(&["n", "m", "n + 1", "4", "n - 1"]).to_owned()),
        }
    }
    fn index(&self, dice: &mut Dice, counter: &str) -> String {
        match dice.next(16) {
            0..=11 => counter.to_owned(),
            12 => format!("{counter} + 1"),
            13 => format!("{counter} - 1"),
            14 => dice.pick(&["0", "3", "m", "n - 1"]).to_owned(),
            _ => format!("n - 1 - {counter}"),
        }
    }
    /// An element: of what the loop goes over, more often than not, or of something else.
    fn element(&self, dice: &mut Dice, counter: &str, own: &str) -> String {
        let over = if dice.one_in(3) { self.gone_over(dice).0 } else { own.to_owned() };
        format!("{over}[{}]", self.index(dice, counter))
    }
}

/// One statement of a loop's body (or a few lines of one), with `counter` its counter.
fn statement(
    dice: &mut Dice,
    has: &Has,
    (counter, own): (&str, &str),
    deep: usize,
    made: &mut usize,
) -> Vec<String> {
    let at = dice.next(8).to_string();
    match dice.next(32) {
        0..=3 => vec![format!("t += {};", has.element(dice, counter, own))],
        4 | 5 => vec![format!("{} = t + {counter};", has.element(dice, counter, own))],
        6 => vec![format!("{} += {};", has.element(dice, counter, own), has.element(dice, counter, own))],
        7 => vec![format!("t = t * 31 + {};", has.element(dice, counter, own))],
        // The bound, the array or the list changed under the loop.
        8 => vec![format!("if ({counter} == {at}) {};", dice.pick(&["n++", "n--", "m++", "m = n"]))],
        9 => {
            let size = dice.pick(&["1", "n", "m + 1", "2"]);
            vec![format!("if ({counter} == {at}) {} = new int[{size}];", has.array(dice))]
        }
        10 => {
            let list = has.list(dice);
            let change = dice.pick(&["Add(t)", "RemoveAt(0)", "Clear()", "Add(7)"]);
            vec![format!("if ({counter} == {at} && {list}.Count < {MOST}) {list}.{change};")]
        }
        11 => vec![format!("if ({counter} == {at}) crate.Count{};", dice.pick(&["++", "--", " = m"]))],
        12 => vec![format!("if ({counter} == {at}) crate.Items = {};", has.array(dice))],
        // An object that may be none, and one that takes another's place.
        13 => vec![format!("t += cell.A + {counter};")],
        14 => vec![format!(
            "if ({counter} == {at}) cell = {};",
            dice.pick(&["null", "cell.Next", "new Cell(t, 2)", "new Cell(1, t)", "new Cell(n, m)"])
        )],
        15 => vec!["cell.B += t;".to_owned()],
        // A small object made and dropped in the turn, by one name or by two.
        16 | 17 => {
            *made += 1;
            let name = if dice.one_in(4) { "c".to_owned() } else { format!("c{made}") };
            // In a block of its own, so that two in one body may have one name.
            let mut lines = vec!["{".to_owned(), format!("var {name} = new Cell({counter}, t);")];
            if dice.one_in(2) {
                lines.push(format!("{name}.Bump({counter});"));
            }
            if dice.one_in(3) {
                lines.push(format!("var d{made} = {name};"));
                lines.push(format!("d{made}.A += 2;"));
            }
            if dice.one_in(5) {
                lines.push(format!("{name}.Next = cell;"));
            }
            if dice.one_in(6) {
                lines.push(format!("if ({counter} == {at}) cell = {name};"));
            }
            lines.push(format!("t += {name}.Sum();"));
            lines.push("}".to_owned());
            lines
        }
        18 => vec![format!("t += Deep({}, {counter} & 3);", has.array(dice))],
        19 => vec!["if (t > 100000) break;".to_owned(), format!("t += {counter};")],
        // None found out in an arm that may not run, and a use after it.
        20 => vec![format!("if ({counter} == {at}) t += cell.A;"), "t += cell.B;".to_owned()],
        // A use, another object in its place, a use.
        21 => vec![
            "t += cell.A;".to_owned(),
            format!("if ({counter} == {at}) cell = cell.Next;"),
            "t += cell.B;".to_owned(),
        ],
        // A loop up to the local an array was made with, and the local written after it.
        22 | 23 if deep < 2 => {
            let array = dice.next(has.arrays);
            let (size, inner) = (has.sizes[array], ["j", "k"][deep]);
            let mut lines =
                vec![format!("for (int {inner} = 0; {inner} < {size}; {inner}++) t += x{array}[{inner}];")];
            if size == "n" || size == "m" {
                lines.push(format!("if ({counter} == {at}) {size}{};", dice.pick(&["++", "++", "--"])));
            } else {
                lines.push(format!(
                    "if ({counter} == {at}) x{array} = new int[{}];",
                    dice.pick(&["1", "n", "m"])
                ));
            }
            lines
        }
        // Another value for a name some loop goes over, at one turn or at each.
        24..=26 => {
            let another = has.another(dice);
            vec![if dice.one_in(3) { another } else { format!("if ({counter} == {at}) {another}") }]
        }
        27 => vec![format!("if ({counter} == {at}) {}", has.turned(dice))],
        // A loop inside.
        _ if deep < 2 => looped(dice, has, deep + 1, made),
        _ => vec![format!("t ^= {counter};")],
    }
}

/// A loop over something, with its body: a counted `for` up, one by twos or down, or a
/// `foreach`.
fn looped(dice: &mut Dice, has: &Has, deep: usize, made: &mut usize) -> Vec<String> {
    let counter = ["i", "j", "k"][deep];
    let (over, length) = has.gone_over(dice);
    let from = dice.pick(&["0", "0", "0", "0", "0", "0", "0", "1", "-1", "m & 1"]);
    let mut lines = match dice.next(12) {
        0 => vec![format!("for (int {counter} = {length} - 1; {counter} >= 0; {counter}--)")],
        1 => vec![format!("for (int {counter} = {from}; {counter} < {length}; {counter} += 2)")],
        2 => vec![format!("for (int {counter} = {from}; {counter} <= {length}; {counter}++)")],
        3 | 4 => return walk_over(dice, has, deep, made),
        _ => vec![format!("for (int {counter} = {from}; {counter} < {length}; {counter}++)")],
    };
    lines.push("{".to_owned());
    // Most loops read what they go over by their counter: what a proof is for.
    if !dice.one_in(4) {
        lines.push(format!("    t += {over}[{counter}];"));
    }
    for _ in 0..1 + dice.next(3) {
        lines.extend(
            statement(dice, has, (counter, &over), deep, made).into_iter().map(|line| format!("    {line}")),
        );
    }
    lines.push("}".to_owned());
    lines
}

/// A `foreach` over any of what there is, with the number of its turn beside it.
fn walk_over(dice: &mut Dice, has: &Has, deep: usize, made: &mut usize) -> Vec<String> {
    let counter = ["i", "j", "k"][deep];
    let over = has.walked(dice);
    let own = if over == "w" { has.array(dice) } else { over.clone() };
    let mut lines = vec![
        "{".to_owned(),
        format!("int {counter} = -1;"),
        format!("foreach ({} v{deep} in {over})", if over == "w" { "char" } else { "int" }),
        "{".to_owned(),
        format!("    {counter}++;"),
        format!("    t = t * 3 + v{deep};"),
    ];
    if dice.one_in(3) {
        let list = if over.starts_with('l') { over.clone() } else { has.list(dice) };
        lines.push(format!("    if (v{deep} == {} && {list}.Count < {MOST}) {list}.Add(1);", dice.next(8)));
    }
    // Most give what they go over, or something else, another value.
    if !dice.one_in(3) {
        lines.push(format!("    if ({counter} == {}) {}", dice.next(3), has.another(dice)));
    }
    for _ in 0..dice.next(3) {
        lines.extend(
            statement(dice, has, (counter, &own), deep, made).into_iter().map(|line| format!("    {line}")),
        );
    }
    lines.extend(["}".to_owned(), "}".to_owned()]);
    lines
}

/// One program: its method's name and its C# text, a static method of `Loops`.
fn program(seed: u64) -> (String, String) {
    let mut dice = Dice(seed.wrapping_mul(0x9e3779b97f4a7c15) ^ 0x100b5);
    let mut has =
        Has { arrays: 2 + dice.next(2), lists: 1 + dice.next(2), spans: 1 + dice.next(2), sizes: Vec::new() };
    let mut lines = vec!["int n = a & 7;".to_owned(), "int m = b & 7;".to_owned(), "int t = 0;".to_owned()];
    for at in 0..has.arrays {
        let size = dice.pick(&["n", "n", "n", "n", "m", "n + 1", "8", "8"]);
        lines.push(format!("var x{at} = new int[{size}];"));
        has.sizes.push(size);
    }
    for at in 0..has.lists {
        lines.push(format!("var l{at} = new List<int>();"));
        let count = dice.pick(&["n", "m", "3", "n + 2"]);
        lines.push(format!("for (int i = 0; i < {count}; i++) l{at}.Add(i * {} + 1);", 2 + at));
    }
    let count = dice.pick(&["n", "n", "n", "n", "m", "n + 1", "n - 1"]);
    lines.push(format!("var crate = new Crate(n, {count});"));
    lines.push(format!(
        "Cell? cell = {};",
        dice.pick(&[
            "new Cell(1, 2)",
            "new Cell(a, b)",
            "new Cell(3, 4)",
            "new Cell(b, 1)",
            "new Cell(5, a)",
            "null"
        ])
    ));
    lines.push("for (int i = 0; i < x0.Length; i++) x0[i] = i * 3 + 1;".to_owned());
    for at in 0..has.spans {
        lines.push(format!("Span<int> s{at} = {};", has.array(&mut dice)));
    }
    lines.push(format!("string w = {};", dice.pick(&["\"abc\"", "\"some words\"", "\"\""])));
    let mut made = 0;
    for _ in 0..2 + dice.next(3) {
        lines.extend(looped(&mut dice, &has, 0, &mut made));
    }
    lines.push(
        "return t * 7 + x0.Length + l0.Count + crate.Count + n * 100 + s0.Length + w.Length;".to_owned(),
    );
    let method = format!("L{seed}");
    let mut text = format!("    public static int {method}(int a, int b)\n    {{\n");
    for line in lines {
        text += &format!("        {line}\n");
    }
    (method, text + "    }\n")
}

/// What every program is given: the two `int`s its sizes come from.
const GIVEN: [(i32, i32); 8] = [(0, 0), (1, 1), (3, 5), (7, 2), (4, 4), (2, 7), (-1, 3), (6, 0)];

const CLASSES: &str = r#"using System;
using System.Collections.Generic;
using System.Linq;
public sealed class Cell
{
    public int A, B;
    public Cell? Next;
    public Cell(int a, int b) { A = a; B = b; }
    public void Bump(int by) { A += by; B ^= by; }
    public int Sum() => A * 3 + B;
}
public sealed class Crate
{
    public int[] Items;
    public List<int> Rows;
    public int Count;
    public Crate(int n, int count) { Items = new int[n]; Rows = new List<int> { n, 2, count }; Count = count; }
}
public static class Loops
{
    // Calls itself, so it stays a call, and writes what it is given.
    static int Deep(int[] xs, int deep)
    {
        if (deep > 0) return Deep(xs, deep - 1) + 1;
        if (xs.Length > 0) xs[0] += 1;
        return xs.Length;
    }
    static int Over(List<int> xs, List<int> other)
    {
        int t = 0;
        foreach (int x in xs) { t += x; xs = other; }
        return t * 100 + xs.Count;
    }
    static int Swap(ref List<int> xs, List<int> to) { xs = to; return 1; }
    static int Turn(ref int[] xs, int[] to) { xs = to; return 1; }
    static void Give(List<int> to, out List<int> xs) { xs = to; }
    static void Cut(ref Span<int> xs, int[] to) { xs = to; }
"#;

/// What each of `RENAMED` begins with: two of everything, of other lengths and numbers,
/// and the turn at which the one takes the other's place.
const TWO: &str = "int at = a & 3, t = 0; \
    var l = new List<int> { 1, 2, 3 }; var m = new List<int> { 10, 20, 30, 40, b }; var old = l; \
    int[] x = { 1, 2, 3 }; int[] y = { 2, 20, 30, 40, b }; Span<int> s = x; ReadOnlySpan<int> r = x; ";

/// A name given another value while a loop goes over what it held, or while an operand of
/// what it names is worked out: each shape alone, by its method's name.
const RENAMED: [(&str, &str); 36] = [
    ("List", "foreach (int v in l) { t += v; if (v > at) l = m; } return t * 100 + l.Count;"),
    ("ListSame", "foreach (int v in l) { t += v; l = new List<int> { 10, 20, 30 }; } return t * 100 + l.Count;"),
    ("ListEmpty", "foreach (int v in l) { t += v; l = new List<int>(); } return t * 100 + l.Count;"),
    ("ListNone", "List<int>? q = l; foreach (int v in q) { t += v; if (v > at) q = null; } return t * 100 + (q == null ? 1 : 0);"),
    ("ListOld", "foreach (int v in l) { t += v; l = m; if (v == at) old.Add(1); } return t * 100 + l.Count;"),
    ("ListNew", "foreach (int v in l) { t += v; l = m; if (v == at) l.Add(1); } return t * 100 + l.Count;"),
    ("ListApart", "foreach (int v in l) { t += v; (l, m) = (m, l); } return t * 100 + l.Count;"),
    ("ListIf", "foreach (int v in l) { if ((l = m).Count > at) t += v; } return t * 100 + l.Count;"),
    ("ListRef", "foreach (int v in l) { t += v; Swap(ref l, m); } return t * 100 + l.Count;"),
    ("ListOut", "foreach (int v in l) { t += v; Give(m, out l); } return t * 100 + l.Count;"),
    ("ListWithin", "void Put() { l = m; } foreach (int v in l) { t += v; Put(); } return t * 100 + l.Count;"),
    ("ListGiven", "return Over(l, m);"),
    ("ListNested", "foreach (int v in l) { foreach (int u in l) { t += u; if (u == 2) l = m; } t += 100 * v; } return t * 100 + l.Count;"),
    ("ListWalked", "var walked = l; foreach (int v in walked) { t += v; l = m; } return t * 100 + l.Count + walked.Count;"),
    (
        "ListJoined",
        "foreach (int v in l.Concat(m)) { t += v; if (v == at) (l, m) = (m, l); } return t * 100 + l.Count;",
    ),
    (
        "ListAsked",
        "foreach (int v in l.Where(u => u > 1)) { t += v; l = m; } return t * 100 + l.Count;",
    ),
    (
        "ListAskedLive",
        "foreach (int v in l.Where(u => u > at)) { t += v; at = 2; } return t * 100 + at;",
    ),
    ("ListHeld", "var c = new Crate(a & 7, 3); foreach (int v in c.Rows) { t += v; c.Rows = m; } return t * 100 + c.Rows.Count;"),
    ("ListHolder", "var c = new Crate(a & 7, 3); foreach (int v in c.Rows) { t += v; c = new Crate(1, 1); } return t * 100 + c.Count;"),
    ("ArrayAll", "foreach (int v in x) { t += v; if (v > at) x = y; } return t * 100 + x.Length;"),
    ("SpanAll", "foreach (int v in s) { t += v; if (v > at) s = y; } return t * 100 + s.Length;"),
    ("SpanShort", "foreach (int v in s) { t += v; s = s.Slice(1); } return t * 100 + s.Length;"),
    ("SpanRef", "foreach (int v in s) { t += v; Cut(ref s, y); } return t * 100 + s.Length;"),
    ("SpanRead", "foreach (int v in r) { t += v; if (v > at) r = y; } return t * 100 + r.Length;"),
    ("TextAll", "string w = \"abc\"; foreach (char v in w) { t += v; w = \"zzzzz\"; } return t * 100 + w.Length;"),
    ("AtArray", "t = x[(x = y)[0]]; return t * 100 + x[1];"),
    ("AtList", "t = l[(l = m).Count - 3]; return t * 100 + l[1];"),
    ("AtSpan", "Span<int> q = y; t = s[(s = q)[0]]; return t * 100 + s[1];"),
    ("AtText", "string w = \"abc\"; t = w[(w = \"zzzzz\").Length - 4]; return t * 100 + w.Length;"),
    ("AtRef", "t = l[Swap(ref l, m)] * 100 + x[Turn(ref x, y)]; return t * 100 + l[1] + x[1];"),
    ("Added", "l.Add((l = m).Count); return old.Count * 10000 + old[old.Count - 1] * 100 + m.Count;"),
    ("Removed", "l.RemoveAt((l = m).Count - 4 + at); return old.Count * 100 + m.Count;"),
    ("PutList", "l[at] = (l = m)[1]; return old[at] * 100 + m[at];"),
    ("PutArray", "int[] was = x; x[at] = (x = y)[1]; return was[at] * 100 + y[at];"),
    ("PutNone", "List<int>? q = l; q[0] = (q = null) == null ? 7 : 8; t = old[0]; return t * 100 + q![0];"),
    ("Sliced", "Span<int> q = y; Span<int> cut = s.Slice((s = q)[0]); return cut.Length * 100 + cut[0];"),
];

const RUNNER: &str = r#"// Written by the test (`loops.rs`): each program on each pair, a line a call, and
// where .NET throws, the line of the program it threw on.
using System;
using System.Diagnostics;
public static class RunAll
{
    static readonly (int, int)[] Given = { GIVEN };
    static void Say(string call, Func<int> work)
    {
        try { Console.WriteLine($"{call} = {work()}"); }
        catch (Exception e)
        {
            int line = 0;
            foreach (StackFrame frame in new StackTrace(e, true).GetFrames())
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("loops.cs")) { line = frame.GetFileLineNumber(); break; }
            // Out of room: a loop that grows a list for ever. Fusion's step stops when its
            // arena is full, on the same line, with its own mark (`ARENA_FULL`).
            Console.WriteLine($"{call} {(e is OutOfMemoryException ? "full" : "stop")} {line}");
        }
    }
    public static int Main()
    {
"#;

/// The programs of `seeds` as one C# file and the runner that calls each on every pair.
fn sources(seeds: std::ops::Range<u64>) -> (Vec<String>, String, String) {
    let mut class = String::from(CLASSES);
    let mut runner = String::from(RUNNER);
    let mut methods = Vec::new();
    for seed in seeds {
        let (method, text) = program(seed);
        class += &text;
        runner += &format!(
            "        foreach (var (a, b) in Given) Say($\"loops_{},{{a}},{{b}}\", () => Loops.{method}(a, b));\n",
            method.to_lowercase()
        );
        methods.push(method);
    }
    for (name, body) in RENAMED {
        // A statement a line, so that a stop names where.
        class += &format!(
            "    public static int {name}(int a, int b)\n    {{\n        {}\n    }}\n",
            format!("{TWO}{body}").replace("; ", ";\n        ")
        );
        runner += &format!(
            "        foreach (var (a, b) in Given) Say($\"loops_{},{{a}},{{b}}\", () => Loops.{name}(a, b));\n",
            name.to_lowercase()
        );
        methods.push(name.to_owned());
    }
    class += "}\n";
    runner += "        return 0;\n    }\n}\n";
    let given: Vec<String> = GIVEN.iter().map(|(a, b)| format!("({a}, {b})")).collect();
    (methods, class, runner.replace("GIVEN", &given.join(", ")))
}

/// The C# of a program, by its method's name in small letters: a seed's or one of `RENAMED`.
#[cfg(feature = "dotnet")]
fn written(method: &str) -> String {
    if let Some((name, body)) = RENAMED.iter().find(|(name, _)| name.to_lowercase() == method) {
        return format!("{name}: {TWO}{body}");
    }
    program(method[1..].parse().unwrap()).1
}

/// How many programs the gate runs: seeds 0 to this. More by hand:
/// `FROST_ORACLE_SEEDS=4000 cargo test -p frost_script --features dotnet --test fusion random_loops`.
#[cfg(feature = "dotnet")]
const SEEDS: u64 = 300;

/// Random loops: each program of the seeds is walked and compiled (one the walk refuses
/// fails the test: these are written inside what Fusion compiles); each, on every pair of
/// `GIVEN`, gives in node what it gives under .NET and stops on .NET's line, with every
/// pass of the optimiser, with none, and with each one left out. A failure names the
/// seed and the passes, and prints the program.
#[cfg(feature = "dotnet")]
#[test]
fn random_loops_give_what_dotnet_gives_and_stop_on_its_lines_with_each_pass_on_and_off() {
    use super::{has_node, here, run, walk};
    use crate::fusion::game::{island_with, Collecting};
    use crate::fusion::passes::Passes;
    use std::process::Command;
    let Some((out, walked)) = walk("loops") else { return };
    let seeds = std::env::var("FROST_ORACLE_SEEDS").ok().and_then(|text| text.parse().ok()).unwrap_or(SEEDS);
    let first = std::env::var("FROST_ORACLE_FIRST").ok().and_then(|text| text.parse().ok()).unwrap_or(0);
    let (methods, class, runner) = sources(first..first + seeds);
    let (source, running) = (out.join("loops.cs"), out.join("RunLoops.cs"));
    std::fs::write(&source, class).unwrap();
    std::fs::write(&running, runner).unwrap();
    let (finished, said) = walked(source.to_str().unwrap(), &out.join("loops.ir"), &["--auto"]);
    assert!(finished, "{said}");
    for method in &methods {
        let verdict = said
            .lines()
            .find_map(|line| {
                Some(line.strip_prefix("loops.cs\t")?.split_once(&format!("\tLoops.{method}\t"))?.1)
            })
            .unwrap_or_else(|| panic!("no verdict for {method}: {said}"));
        assert!(verdict.starts_with("compiled"), "{method}: {verdict}\n{}", written(&method.to_lowercase()));
    }
    let sources = format!("{}+{}", source.to_string_lossy(), running.to_string_lossy());
    let (finished, dotnet) = walked(&sources, &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("loops_")).collect();
    assert_eq!(dotnet.len(), methods.len() * GIVEN.len());
    let stops = dotnet.iter().filter(|line| line.contains(" stop ")).count();
    // Many stop and many do not, or the programs hold little.
    assert!(
        stops * 10 >= dotnet.len() && stops * 10 <= dotnet.len() * 9,
        "{stops} of {} calls stop",
        dotnet.len()
    );
    let trees = std::fs::read_to_string(out.join("loops.ir")).unwrap();
    let alone: Vec<String> =
        methods.iter().map(|method| format!("loops_{}", method.to_lowercase())).collect();
    let alone: Vec<&str> = alone.iter().map(String::as_str).collect();
    if !has_node() {
        return;
    }
    // What the module with no pass gave: each pass gives the same, to the bit.
    let mut plain: Option<String> = None;
    for (label, passes) in Passes::each() {
        let module = island_with(&trees, &alone, Collecting::Half, passes).unwrap();
        let path = out.join(format!("{label}.wasm"));
        std::fs::write(&path, module).unwrap();
        // A command line holds only so much: a thousand calls a run.
        let node: String = dotnet
            .chunks(1000)
            .map(|some| {
                let calls = some.iter().map(|line| line.split(' ').next().unwrap());
                run(Command::new("node").arg(here().join("heap.mjs")).arg(&path).args(calls))
            })
            .collect();
        assert_eq!(node.lines().count(), dotnet.len());
        // Out of room: a loop that grows a list for ever. Where that happens is how much
        // room there is: .NET's memory, or Fusion's arena (its mark over the line), of
        // which `scalars` takes less. So a full arena is held to an `OutOfMemoryException`
        // of the same call, and to a full arena of the module with no pass, on any line.
        let full = |line: &str| -> Option<String> {
            if let Some((call, _)) = line.split_once(" full ") {
                return Some(call.to_owned());
            }
            let (call, at) = line.split_once(" stop ")?;
            (at.parse::<u32>().ok()? >= crate::fusion::ARENA_FULL).then(|| call.to_owned())
        };
        for (at, (theirs, ours)) in dotnet.iter().zip(node.lines()).enumerate() {
            let method = &theirs.split(',').next().unwrap()[6..];
            let plain = plain.as_ref().map(|plain| plain.lines().nth(at).unwrap());
            if let (Some(ours), Some(theirs)) = (full(ours), full(theirs)) {
                assert_eq!(ours, theirs, "{method}, passes `{label}`: out of room");
                assert!(plain.is_none_or(|plain| full(plain) == Some(ours)), "{method}");
                continue;
            }
            if let Some(plain) = plain {
                assert_eq!(ours, plain, "{method}: passes `{label}`, then none\n{}", written(method));
            }
            assert_eq!(
                ours,
                *theirs,
                "{method}, passes `{label}`: Fusion, then .NET (a stop's line is of the whole file)\n{}",
                written(method)
            );
        }
        // Machine code gives what node does of it, as an export compiles it and with every
        // mark held (`csharp/covered.rs`).
        if label == "machine" {
            native(&out, (&trees, passes), &alone, &node);
        }
        plain.get_or_insert(node);
    }
    eprintln!(
        "{} programs, {} calls, {stops} stops: as .NET, with {} ways of the passes",
        methods.len(),
        dotnet.len(),
        Passes::each().len()
    );
    std::fs::remove_dir_all(out).unwrap();
}

/// The programs `names` of `trees` through wasm2c and this machine's C compiler: every call
/// `node` made of them gives the same number, or stops on the same line. A quarter of them
/// is a module, and the four are compiled side by side.
#[cfg(feature = "dotnet")]
fn native(
    out: &std::path::Path,
    (trees, passes): (&str, crate::fusion::passes::Passes),
    names: &[&str],
    node: &str,
) {
    use super::{here, run};
    use crate::fusion::game::{island_with, Collecting};
    use frost_script::fusion_machine::{Machine, Target, FLAGS};
    use std::process::Command;
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipped the random loops as machine code: {why}"),
    };
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_owned());
    let quarter = &|at: usize, names: &[&str]| {
        let module = island_with(trees, names, Collecting::Half, passes).unwrap();
        let lines: Vec<&str> =
            node.lines().filter(|line| names.contains(&line.split(',').next().unwrap())).collect();
        let calls: String =
            lines.iter().map(|line| line.split(' ').next().unwrap().to_owned() + "\n").collect();
        let calls_at = out.join(format!("calls-{at}.txt"));
        std::fs::write(&calls_at, calls).unwrap();
        for held in [false, true] {
            let c = out.join(format!("machine-{at}-{held}"));
            let machine = if held { machine.clone().holding() } else { machine.clone() };
            machine.c_of(&module, &c).unwrap();
            let entries: String = names.iter().map(|name| format!("ENTRY({name})\n")).collect();
            std::fs::write(c.join("entries.h"), entries).unwrap();
            std::fs::copy(here().join("loops.c"), c.join("loops.c")).unwrap();
            let chunks = std::fs::read_to_string(c.join("game.h")).unwrap().contains("w2c_env_chunks");
            run(Command::new(&cc)
                .args(FLAGS)
                // What a mark lets past is the same however the C is compiled: the fastest way.
                .args(if held { ["-O0"].as_slice() } else { &[] })
                .args(if chunks { ["-DFROST_CHUNKS"].as_slice() } else { &[] })
                .args(["-I.", "loops.c", "game.c", "-lm", "-o", "loops"])
                .current_dir(&c));
            let said = run(Command::new(c.join("loops")).arg(&calls_at));
            assert_eq!(said.lines().count(), lines.len());
            for (ours, theirs) in said.lines().zip(&lines) {
                let method = &theirs.split(',').next().unwrap()[6..];
                assert_eq!(
                    ours,
                    *theirs,
                    "{method}: machine code (every mark held: {held}), then node\n{}",
                    written(method)
                );
            }
        }
        lines.len()
    };
    let held: usize = std::thread::scope(|scope| {
        let quarters: Vec<_> = (names.chunks(names.len().div_ceil(4)).enumerate())
            .map(|(at, names)| scope.spawn(move || quarter(at, names)))
            .collect();
        quarters.into_iter().map(|one| one.join().unwrap()).sum()
    });
    assert_eq!(held, node.lines().count(), "every call was made as machine code");
}
