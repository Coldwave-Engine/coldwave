//! The pieces put together as the whole program's text form (`assemble`), keeping what
//! each unit placed for the next assembly (`Assembled`): a unit whose piece, bases and
//! strings before it are as they were is placed as it was, with no string looked up and
//! no word renumbered. Tools only, as the writer is.

use std::fmt::Write as _;
use std::rc::Rc;

use super::write::{Mark, Piece, Unit, Words};
use super::{Expr, DIGITS, VERSION};

type Map<K, V> = std::collections::HashMap<K, V, std::hash::BuildHasherDefault<super::Quick>>;

/// The whole program's numbers of one piece's.
struct Numbers {
    strs: Vec<u32>,
    nums: Vec<u32>,
    /// Where its constants start, how many are its own (the rest are its tables), and
    /// the constant each table is.
    konsts: u32,
    own: u32,
    tables: Vec<u32>,
    components: u32,
    /// Where the unit placed last has its functions and its code.
    funcs: u32,
    code: u32,
}

impl Numbers {
    fn word(&self, word: u32, mark: Mark) -> u32 {
        let above = |n: u32| (word & 31) | n << 5;
        match mark {
            Mark::Str => above(self.strs[(word >> 5) as usize]),
            Mark::StrWord => self.strs[word as usize],
            Mark::Dep => self.strs[(word >> 2) as usize] << 2 | 1,
            Mark::Num => above(self.nums[(word >> 5) as usize]),
            Mark::Konst => {
                let k = word >> 5;
                above(match k.checked_sub(self.own) {
                    Some(table) => self.tables[table as usize],
                    None => self.konsts + k,
                })
            }
            Mark::Func => above(self.funcs + (word >> 5)),
            Mark::FuncWord => self.funcs + word,
            Mark::Component => above(self.components + (word >> 5)),
            Mark::ComponentWord => self.components + word,
            Mark::Code => self.code + word,
            Mark::Sort(_) => word,
        }
    }

    /// Words renumbered, at the end of `to`.
    fn words(&self, words: &Words, to: &mut Vec<u32>) {
        let start = to.len();
        to.extend(&words.w);
        for (at, mark) in &words.marks {
            let at = start + *at as usize;
            match mark {
                Mark::Sort(count) => to[at..at + *count as usize].sort_unstable(),
                mark => to[at] = self.word(to[at], *mark),
            }
        }
    }
}

/// One unit as an assembly placed it.
#[derive(Default)]
struct Placed {
    /// Its piece's making (as the caller numbers them) and which unit of the piece: 0 its
    /// constants, 1 + i its table i, then its components, then its screens.
    piece: u64,
    unit: u32,
    /// Before it: the whole program's strings, numbers, functions and code, and its
    /// piece's first constant and component, with the constant each of its tables is.
    before: [u32; 6],
    tables: Vec<u32>,
    /// After it: the whole program's strings and numbers, and its piece's numbers of
    /// its own strings and numbers.
    strs: u32,
    nums: u32,
    own_strs: Vec<u32>,
    own_nums: Vec<u32>,
    /// A table: the constant it is, whether it was made one here, and the table.
    table: Option<(u32, bool)>,
    value: Option<Expr>,
    out: Vec<u32>,
    funcs: Vec<u32>,
    head: Vec<u32>,
}

/// A piece as the last assembly had it: its making, its components' names, its literal
/// constants (place, hash, value) and how many constants are its own.
type Was = (u64, Vec<Rc<str>>, Vec<(u32, u64, Expr)>, u32);

/// What the last assembly placed and wrote, kept for the next (`assemble`). Empty, an
/// assembly is made whole.
#[derive(Default)]
pub struct Assembled {
    placed: Vec<Placed>,
    /// Each piece's making, its components' names in the program, its literal
    /// constants' places and hashes, and how many constants are its own.
    pieces: Vec<Was>,
    strs: Vec<Rc<str>>,
    nums: Vec<f64>,
    /// Each string's and number's place, by its text and bits, from any assembly: a place
    /// is believed only where the program now has that string or number.
    str_at: Map<Rc<str>, u32>,
    num_at: Map<u64, u32>,
    text: Option<Rc<str>>,
    /// How many units the last assembly placed afresh (not as they were).
    afresh: usize,
}

impl Assembled {
    /// How many units the last assembly placed afresh rather than as they were before:
    /// a count of its work, for a test that holds it.
    pub fn afresh(&self) -> usize {
        self.afresh
    }

    /// The last form taken again whole, with no assembly: nothing placed afresh.
    pub fn taken_whole(&mut self) {
        self.afresh = 0;
    }
}

/// The whole program's strings, numbers, functions and code, as pieces are placed in it.
struct Whole<'k> {
    strs: Vec<Rc<str>>,
    nums: Vec<f64>,
    str_at: &'k mut Map<Rc<str>, u32>,
    num_at: &'k mut Map<u64, u32>,
    funcs: Vec<u32>,
    count: u32,
    out: Vec<u32>,
}

impl Whole<'_> {
    fn bases(&self, n: &Numbers) -> [u32; 6] {
        [
            self.strs.len() as u32,
            self.nums.len() as u32,
            self.count,
            self.out.len() as u32,
            n.konsts,
            n.components,
        ]
    }

    /// A unit of a piece placed: the strings and numbers it uses first numbered, its
    /// functions and code put at the end. Its head words, renumbered, go to `head`.
    fn place(&mut self, n: &mut Numbers, piece: &Piece, names: &[Rc<str>], unit: &Unit, placed: &mut Placed) {
        for at in &unit.strs {
            let at = *at as usize;
            if n.strs[at] == u32::MAX {
                let text = match &piece.strs[at] {
                    (_, Some(own)) => &names[usize::from(*own)],
                    (text, None) => text,
                };
                let known = self.str_at.get(&**text).copied();
                n.strs[at] = match known {
                    Some(id) if self.strs.get(id as usize).is_some_and(|s| **s == **text) => id,
                    _ => {
                        let id = self.strs.len() as u32;
                        self.strs.push(Rc::clone(text));
                        self.str_at.insert(Rc::clone(text), id);
                        id
                    }
                };
            }
        }
        for at in &unit.nums {
            let at = *at as usize;
            if n.nums[at] == u32::MAX {
                let value = piece.nums[at];
                let bits = value.to_bits();
                let known = self.num_at.get(&bits).copied();
                n.nums[at] = match known {
                    Some(id) if self.nums.get(id as usize).is_some_and(|v| v.to_bits() == bits) => id,
                    _ => {
                        let id = self.nums.len() as u32;
                        self.nums.push(value);
                        self.num_at.insert(bits, id);
                        id
                    }
                };
            }
        }
        n.funcs = self.count;
        n.code = self.out.len() as u32;
        n.words(&unit.out, &mut placed.out);
        n.words(&unit.funcs, &mut placed.funcs);
        n.words(&unit.head, &mut placed.head);
        self.out.extend(&placed.out);
        self.funcs.extend(&placed.funcs);
        self.count += unit.count;
    }

    /// A unit placed as it was before (`old`), whose strings and numbers it first used
    /// are those the program had after it then.
    fn again(&mut self, n: &mut Numbers, unit: &Unit, old: &Placed, strs: &[Rc<str>], nums: &[f64]) {
        self.strs.extend(strs[self.strs.len()..old.strs as usize].iter().cloned());
        self.nums.extend_from_slice(&nums[self.nums.len()..old.nums as usize]);
        n.strs.copy_from_slice(&old.own_strs);
        n.nums.copy_from_slice(&old.own_nums);
        n.funcs = self.count;
        n.code = self.out.len() as u32;
        self.out.extend(&old.out);
        self.funcs.extend(&old.funcs);
        self.count += unit.count;
    }
}

/// An assembly under way: the pieces, what the last placed, and what is placed now.
struct Walk<'a, 'k> {
    pieces: &'a [(&'a Piece, &'a [Rc<str>], u64)],
    unchanged: Vec<bool>,
    old: std::vec::IntoIter<Placed>,
    old_strs: Vec<Rc<str>>,
    old_nums: Vec<f64>,
    whole: Whole<'k>,
    placed: Vec<Placed>,
    /// Each literal constant, then each table made one, by hash.
    equal: Map<u64, Vec<(u32, &'a Expr)>>,
    /// The next constant a table is made.
    konsts: u32,
    /// Whether the program so far has the strings and numbers the last had at this point.
    same: bool,
    /// Whether every table so far is the constant it was, and the literals are as they were.
    tables_same: bool,
    /// Whether every unit so far was placed as it was, word for word.
    all_again: bool,
    /// How many units were placed afresh.
    afresh: usize,
}

impl<'a> Walk<'a, '_> {
    /// Unit `which` of piece `p` placed, as it was when it can be; for a table, the place
    /// of its code when it is made a constant here.
    fn unit(
        &mut self,
        n: &mut Numbers,
        p: usize,
        which: u32,
        unit: &'a Unit,
        table: Option<(u64, &'a Expr)>,
    ) -> Option<u32> {
        let (piece, names, making) = self.pieces[p];
        let before = self.whole.bases(n);
        let was = self.old.next();
        let fits = |was: &Placed| {
            self.same
                && self.unchanged[p]
                && was.piece == making
                && was.unit == which
                && was.before == before
                && was.tables == n.tables
                && match was.table {
                    None => table.is_none(),
                    Some((at, made)) => self.tables_same && (!made || at == self.konsts),
                }
        };
        if was.as_ref().is_some_and(fits) {
            let was = was.expect("a unit placed before");
            let mut start = None;
            if let (Some((hash, value)), Some((constant, made))) = (table, was.table) {
                n.tables.push(constant);
                if made {
                    self.konsts += 1;
                    self.equal.entry(hash).or_default().push((constant, value));
                    start = Some(before[3]);
                }
            }
            if table.is_none() || start.is_some() {
                self.whole.again(n, unit, &was, &self.old_strs, &self.old_nums);
            }
            self.placed.push(was);
            return start;
        }
        self.afresh += 1;
        let mut this =
            Placed { piece: making, unit: which, before, tables: n.tables.clone(), ..Placed::default() };
        let mut start = None;
        if let Some((hash, value)) = table {
            let found = self.equal.entry(hash).or_default();
            if let Some((at, _)) = found.iter().find(|(_, other)| *other == value) {
                n.tables.push(*at);
                this.table = Some((*at, false));
            } else {
                let at = self.konsts;
                self.konsts += 1;
                found.push((at, value));
                n.tables.push(at);
                this.table = Some((at, true));
                start = Some(before[3]);
            }
            // The tables after are what they were while this is the table it was.
            self.tables_same &=
                was.as_ref().is_some_and(|was| was.table == this.table && was.value.as_ref() == Some(value));
            this.value = Some(value.clone());
        }
        if table.is_none() || start.is_some() {
            self.whole.place(n, piece, names, unit, &mut this);
        }
        this.strs = self.whole.strs.len() as u32;
        this.nums = self.whole.nums.len() as u32;
        this.own_strs.clone_from(&n.strs);
        this.own_nums.clone_from(&n.nums);
        // The strings and numbers as the last had them after this unit: the next may be
        // placed as it was.
        let (whole, old_strs, old_nums) = (&self.whole, &self.old_strs, &self.old_nums);
        let as_was = |was: &Placed| {
            was.strs == this.strs
                && was.nums == this.nums
                && whole.strs[before[0] as usize..]
                    .iter()
                    .zip(&old_strs[before[0] as usize..])
                    .all(|(a, b)| a == b)
                && whole.nums[before[1] as usize..]
                    .iter()
                    .zip(&old_nums[before[1] as usize..])
                    .all(|(a, b)| a.to_bits() == b.to_bits())
        };
        self.same &= was.as_ref().is_some_and(as_was);
        // Placed as it was, word for word: the text may be the last.
        self.all_again &= was.as_ref().is_some_and(|was| {
            was.table == this.table && was.out == this.out && was.funcs == this.funcs && was.head == this.head
        });
        self.placed.push(this);
        start
    }
}

/// The text form of the whole program: each piece (`piece`) in order, with the names its
/// components have in the program and its making (a number the caller gives each piece
/// it made, never two the same). What it placed is kept in `kept` for the next: a unit
/// whose piece and everything before it are as they were then is placed as it was, and
/// when every unit is, the text is the last one.
pub fn assemble(kept: &mut Assembled, pieces: &[(&Piece, &[Rc<str>], u64)]) -> Rc<str> {
    // A piece as it was: the same making with the same names. The literals and every
    // piece's constants as they were: a table is the constant it was.
    let mut was_pieces = std::mem::take(&mut kept.pieces);
    let mut literals_same = pieces.len() == was_pieces.len();
    let mut unchanged = Vec::with_capacity(pieces.len());
    for (at, (piece, names, making)) in pieces.iter().enumerate() {
        let was = was_pieces.get_mut(at);
        let same = was.as_ref().is_some_and(|(m, n, _, _)| m == making && n[..] == names[..]);
        unchanged.push(same);
        literals_same &= was
            .as_ref()
            .is_some_and(|(_, _, l, k)| *k == piece.konst_count && (same || *l == piece.literals));
        let literals = match was {
            Some(was) if same => std::mem::take(&mut was.2),
            _ => piece.literals.clone(),
        };
        kept.pieces.push((*making, names.to_vec(), literals, piece.konst_count));
    }
    if kept.str_at.len() > 2 * kept.strs.len() + 1024 {
        kept.str_at.clear();
        kept.num_at.clear();
    }
    let mut numbers: Vec<Numbers> = Vec::with_capacity(pieces.len());
    let (mut konsts, mut components) = (0, 0);
    for (piece, _, _) in pieces {
        numbers.push(Numbers {
            strs: vec![u32::MAX; piece.strs.len()],
            nums: vec![u32::MAX; piece.nums.len()],
            konsts,
            own: piece.konst_count,
            tables: Vec::with_capacity(piece.tables.len()),
            components,
            funcs: 0,
            code: 0,
        });
        konsts += piece.konst_count;
        components += piece.component_count;
    }
    let mut equal: Map<u64, Vec<(u32, &Expr)>> = Default::default();
    for ((piece, _, _), n) in pieces.iter().zip(&numbers) {
        for (at, hash, value) in &piece.literals {
            equal.entry(*hash).or_default().push((n.konsts + at, value));
        }
    }
    let old = std::mem::take(&mut kept.placed);
    let old_count = old.len();
    let (old_strs, old_nums) = (std::mem::take(&mut kept.strs), std::mem::take(&mut kept.nums));
    let mut walk = Walk {
        pieces,
        unchanged,
        old: old.into_iter(),
        whole: Whole {
            strs: Vec::with_capacity(old_strs.len()),
            nums: Vec::with_capacity(old_nums.len()),
            str_at: &mut kept.str_at,
            num_at: &mut kept.num_at,
            funcs: Vec::new(),
            count: 0,
            out: Vec::new(),
        },
        old_strs,
        old_nums,
        placed: Vec::with_capacity(old_count),
        equal,
        konsts,
        same: true,
        tables_same: literals_same,
        all_again: true,
        afresh: 0,
    };
    let mut starts = Vec::new();
    for (p, n) in numbers.iter_mut().enumerate() {
        walk.unit(n, p, 0, &pieces[p].0.konsts, None);
        starts.extend(&walk.placed.last().expect("this unit").head);
    }
    for (p, n) in numbers.iter_mut().enumerate() {
        for (at, (hash, value, unit)) in pieces[p].0.tables.iter().enumerate() {
            if let Some(start) = walk.unit(n, p, 1 + at as u32, unit, Some((*hash, value))) {
                starts.push(start);
            }
        }
    }
    let after_tables = |p: usize| 1 + pieces[p].0.tables.len() as u32;
    let mut parts = vec![components];
    for (p, n) in numbers.iter_mut().enumerate() {
        walk.unit(n, p, after_tables(p), &pieces[p].0.components, None);
        parts.extend(&walk.placed.last().expect("this unit").head);
    }
    parts.push(pieces.iter().map(|(piece, _, _)| piece.screen_count).sum());
    for (p, n) in numbers.iter_mut().enumerate() {
        walk.unit(n, p, after_tables(p) + 1, &pieces[p].0.screens, None);
        parts.extend(&walk.placed.last().expect("this unit").head);
    }
    let again = walk.all_again && walk.same && walk.placed.len() == old_count;
    let Walk { whole: Whole { strs, nums, funcs, count, out, .. }, placed, afresh, .. } = walk;
    kept.placed = placed;
    kept.afresh = afresh;
    let text = match kept.text.take().filter(|_| again) {
        Some(text) => text,
        None => text_of(&strs, &nums, count, &funcs, &starts, &parts, &out),
    };
    kept.strs = strs;
    kept.nums = nums;
    kept.text = Some(Rc::clone(&text));
    text
}

fn text_of(
    strs: &[Rc<str>],
    nums: &[f64],
    count: u32,
    funcs: &[u32],
    starts: &[u32],
    parts: &[u32],
    out: &[u32],
) -> Rc<str> {
    let mut head = Vec::with_capacity(3 + funcs.len() + starts.len() + parts.len());
    head.push(count);
    head.extend(funcs);
    head.push(starts.len() as u32);
    head.extend(starts);
    head.extend(parts);
    let mut text = format!("{VERSION}: made by frost from the game's ui/*.tsx screens. Do not edit.\n");
    for s in strs {
        text.push('"');
        for c in s.chars() {
            match c {
                '"' => text.push_str("\\\""),
                '\\' => text.push_str("\\\\"),
                '\n' => text.push_str("\\n"),
                c => text.push(c),
            }
        }
        text.push_str("\"\n");
    }
    text.push_str("#\n");
    for n in nums {
        // `{:?}` of an f64 is its shortest exact form, read back to the same bits.
        let _ = write!(text, "{n:?} ");
    }
    text.push_str("\n#\n");
    let mut digits = Vec::with_capacity(2 * (head.len() + out.len()) + 1);
    for mut word in head.iter().chain(out).copied() {
        while word >= 32 {
            digits.push(DIGITS[32 + (word & 31) as usize]);
            word >>= 5;
        }
        digits.push(DIGITS[word as usize]);
    }
    digits.push(b'\n');
    text.push_str(std::str::from_utf8(&digits).expect("the digits are ASCII"));
    text.into()
}
