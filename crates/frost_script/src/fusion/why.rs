//! Why a loop is not four rows at a time: every reason the emitter can give (`emit/wide/`),
//! each with its words and the change that takes it out of the way, in one list. The emitter
//! says a reason only through [`Why::said`] (its [`Said`] can be made no other way), so a
//! reason has its change by construction; `fusion.inspect` and `frost fusion inspect` read
//! the change back from the words with [`Why::of`], which the tests hold to every reason.

/// A reason a loop goes one row at a time. Its words have a `{}` for each name in them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)] // each variant says itself, in its words (`Why::words`)
pub enum Why {
    Carried,
    Inner,
    Break,
    Return,
    ReturnWidth,
    ReturnNoTruth,
    ReturnType,
    Throw,
    Musl,
    Bits,
    Maths,
    Engine,
    Call,
    Gives,
    FoldedNothing,
    ByThing,
    AtOther,
    WrittenOther,
    NotOwn,
    Divided,
    Twice,
    LookedWritten,
    Ref,
    Object,
    Struct,
    HoldsObjects,
    Spans,
    ArrayMoves,
    NoElements,
    NotField,
    IndexOther,
    Length,
    End,
    MayWritten,
    RowCount,
    ListUnderIf,
    WrittenWidth,
    ElementWidth,
    IfWidth,
    OtherType,
    ElementType,
    NoTruth,
    IfNoTruth,
    Pick,
    NotRowLong,
    ColumnNoLanes,
    HoldsNoLanes,
    OpNoLanes,
    ConvNoLanes,
    TypeNoLanes,
    Vector,
    Nothing,
    NotCounting,
    CounterWritten,
    Makes,
}

/// A reason as the emitter says it: made only by [`Why::said`].
pub struct Said(String);

impl From<Said> for String {
    fn from(said: Said) -> String {
        said.0
    }
}

/// One kind of number in a loop's body, said once for the reasons that ask it.
const ONE_KIND: &str = "Keep the body to one kind of number: compare and write `float` with `float` and `int` with `int`, converting once at the top of the body.";
/// Work in the numbers that have four lanes.
const FOUR_LANES: &str = "Work in `float` or `int`: `double`, `long`, `bool` and `char` have no four lanes here (a `double` column is two).";
/// Look another part's row up once.
const LOOK_UP: &str = "Read and write the part's columns only at the loop's counter (`part.X[i]`); for another part's row, look it up once at the top of the body, `int row = other.Row(part.Slot(i));`, and use `row` for that part's columns.";

impl Why {
    /// Every reason, in the order of the list.
    pub const ALL: [Why; 55] = [
        Why::Carried,
        Why::Inner,
        Why::Break,
        Why::Return,
        Why::ReturnWidth,
        Why::ReturnNoTruth,
        Why::ReturnType,
        Why::Throw,
        Why::Musl,
        Why::Bits,
        Why::Maths,
        Why::Engine,
        Why::Call,
        Why::Gives,
        Why::FoldedNothing,
        Why::ByThing,
        Why::AtOther,
        Why::WrittenOther,
        Why::NotOwn,
        Why::Divided,
        Why::Twice,
        Why::LookedWritten,
        Why::Ref,
        Why::Object,
        Why::Struct,
        Why::HoldsObjects,
        Why::Spans,
        Why::ArrayMoves,
        Why::NoElements,
        Why::NotField,
        Why::IndexOther,
        Why::Length,
        Why::End,
        Why::MayWritten,
        Why::RowCount,
        Why::ListUnderIf,
        Why::WrittenWidth,
        Why::ElementWidth,
        Why::IfWidth,
        Why::OtherType,
        Why::ElementType,
        Why::NoTruth,
        Why::IfNoTruth,
        Why::Pick,
        Why::NotRowLong,
        Why::ColumnNoLanes,
        Why::HoldsNoLanes,
        Why::OpNoLanes,
        Why::ConvNoLanes,
        Why::TypeNoLanes,
        Why::Vector,
        Why::Nothing,
        Why::NotCounting,
        Why::CounterWritten,
        Why::Makes,
    ];

    /// Its words, in a game author's terms, and the change that takes it out of the way.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Why::Carried => ("`{}` is carried from one row to the next", "Work the value out from the row alone in each turn (a sum `total += ...` is fine), or keep it in a column of the part."),
            Why::Inner => ("a loop inside it", "Move the inner loop out of this one (a loop or a method of its own), so this body does one row's work straight through."),
            Why::Break => ("a `break` or a `continue` in it", "Put the rest of the body under an `if` in place of the `break` or `continue`, so every row runs to the end."),
            Why::Return => ("a `return` out of the method in it", "Take the `return` out of the loop: work out what it decides as a value of the row, and return after the loop."),
            Why::ReturnWidth => ("a `return` under a truth of another width", ONE_KIND),
            Why::ReturnNoTruth => ("a `return` of what is no truth", "Return a plain truth (a comparison) from the method folded in, or write its test in the loop."),
            Why::ReturnType => ("a `return` of another type", ONE_KIND),
            Why::Throw => ("it can stop the step (a `throw`)", "Take the `throw` out of the loop: check before the loop, or clamp the value in it."),
            Why::Musl => ("it asks a tangent, an arc tangent, an exponential, a logarithm or a power, which takes a way of its own by its number's size, which four rows at once cannot", "Only the sine and the cosine go four rows at a time: work the tangent, exponential, logarithm or power out before the loop, or keep it in a column worked out where it changes."),
            Why::Bits => ("it reads a number's bits, as a sine, an exponential and a power do to take a way of their own by their number's size, which four rows at once cannot", "Only the sine and the cosine go four rows at a time: work the other maths out before the loop, or keep it in a column worked out where it changes."),
            Why::Maths => ("it asks the engine's maths (an arc sine, a cube root), which is one row at a time", "Use `MathF.Sin` or `MathF.Cos` (four rows at a time), or work the value out before the loop."),
            Why::Engine => ("it asks the engine", "Ask the engine before the loop and keep the answer in a local (`double speed = Tuning.Get(\"speed\");`), or read the part's own columns in place of `World.Get`."),
            Why::Call => ("it calls `{}`, which is not folded into the loop", "Make the method small and straight (no loop, one `return` at its end) so Fusion folds it in, or write its arithmetic in the loop."),
            Why::Gives => ("it calls a method that gives back or changes more than a number of the row", "Have the method take and give back numbers of the row only, or write its arithmetic in the loop."),
            Why::FoldedNothing => ("a method folded into it returns nothing", "Have the method give back the number the loop uses, or write its arithmetic in the loop."),
            Why::ByThing => ("it finds a row by a thing (`Thing`, `Row`), which may be another part's or another row than the loop's own", LOOK_UP),
            Why::AtOther => ("`{}` is read at another row than the loop's own, or is another part's", LOOK_UP),
            Why::WrittenOther => ("`{}` is written at another row than the loop's own, or is another part's", LOOK_UP),
            Why::NotOwn => ("it writes what is not the row's own: what is kept, a field, an element", "Write only the row's own columns and elements in the loop; gather anything else into a column and apply it after the loop."),
            Why::Divided => ("a whole number is divided in it, which can stop the step", "Divide by a number written in the code (not 0 or -1), or work in `float`, or multiply by an inverse worked out before the loop."),
            Why::Twice => ("it looks up a row twice in a turn, which four rows at a time does once", "Look the row up once, at the top of the body, into one local."),
            Why::LookedWritten => ("`{}` is a row it looks up and then writes", "Leave the local that holds the looked-up row as it was found."),
            Why::Ref => ("`{}` is a `ref`, which may be to a row the loop writes", "Use a plain local copy in place of the `ref` local."),
            Why::Object => ("`{}` is a struct, an object or an array, which has no lanes", "Read the numbers the loop needs from it into locals before the loop, or keep them in a part's columns."),
            Why::Struct => ("a struct has no lanes", "Read the struct's numbers into locals before the loop, or keep them in a part's columns."),
            Why::HoldsObjects => ("`{}` holds structs or objects, which have no lanes", "Keep the numbers in an array of `float` or `int`, or in a part's columns."),
            Why::Spans => ("`{}` is a span, and two spans may be one array a row apart", "Index the arrays themselves (or a part's columns), not two spans."),
            Why::ArrayMoves => ("an array that may be another one at each row", "Read the array into a local before the loop."),
            Why::NoElements => ("`{}` has no elements", "Index an array, a list or a span of numbers at the loop's counter."),
            Why::NotField => ("`{}` is not an object's field", "Read the array into a local before the loop."),
            Why::IndexOther => ("an array, a list or a span is read at another place than the loop's counter", "Read arrays, lists and spans only at the loop's counter (`a[i]`); copy neighbours into an array of their own first."),
            Why::Length => ("it reads a length that may change", "Read the length into a local before the loop and use the local in the body."),
            Why::End => ("its end may change while it runs, or cannot be read early", "Loop to a local read before the loop (`int n = part.Rows;`) that the body does not change."),
            Why::MayWritten => ("it reads what the loop may have written", "Read the kept value or static field into a local before the loop."),
            Why::RowCount => ("it reads a part's row count as a number of the row", "Read `Rows` into a local before the loop."),
            Why::ListUnderIf => ("a list is written under an `if`", "Write the list's element on every row, picking the value with `? :`, in place of writing it under an `if`."),
            Why::WrittenWidth => ("`{}` is written under a truth of another width", ONE_KIND),
            Why::ElementWidth => ("an element is written under a truth of another width", ONE_KIND),
            Why::IfWidth => ("an `if` under a truth of another width", ONE_KIND),
            Why::OtherType => ("`{}` is given a number of another type", ONE_KIND),
            Why::ElementType => ("an element is given a number of another type", ONE_KIND),
            Why::NoTruth => ("`{}` is given what is no truth", "Give the local a plain truth (a comparison), worked out in the row."),
            Why::IfNoTruth => ("an `if` of what is no truth", "Test a plain truth (a comparison) of the row's numbers in the `if`."),
            Why::Pick => ("a pick of what has no lanes", FOUR_LANES),
            Why::NotRowLong => ("`{}` is not a row long each", "Keep a number a row in the column the loop reads (a field of one number), or read it before the loop."),
            Why::ColumnNoLanes => ("`{}` is a column of `{}`, which has no lanes", FOUR_LANES),
            Why::HoldsNoLanes => ("`{}` holds `{}`, which has no lanes", FOUR_LANES),
            Why::OpNoLanes => ("{} of `{}` has no lanes", FOUR_LANES),
            Why::ConvNoLanes => ("`{}` to `{}` has no lanes", FOUR_LANES),
            Why::TypeNoLanes => ("`{}` has no lanes", FOUR_LANES),
            Why::Vector => ("it works on vectors written by hand, which are four lanes already", "It is vector code written by hand already: nothing to change here."),
            Why::Nothing => ("it writes no column and adds nothing up", "Nothing four rows at a time would gain: the loop writes no column and adds nothing up, so its time is in what it calls."),
            Why::NotCounting => ("it is not a loop that counts its rows up by one", "Write it as `for (int i = 0; i < part.Rows; i++)`, the counter going up by one and written nowhere else."),
            Why::CounterWritten => ("its counter is written in it, or is no row of a part", "Leave the counter to the loop, and index the part's columns or an array by it."),
            Why::Makes => ("it makes or reads an object, an array, a list or a text", "Make objects, arrays, lists and texts before the loop (or after it); inside it, work on numbers of the row."),
        }
    }

    /// The change that takes it out of the way.
    pub fn next(self) -> &'static str {
        self.words().1
    }

    /// Its words with each `{}` the next of `names`, in order.
    pub fn said(self, names: &[&str]) -> Said {
        let mut out = String::new();
        let mut names = names.iter();
        for (at, piece) in self.words().0.split("{}").enumerate() {
            if at > 0 {
                out.push_str(names.next().copied().unwrap_or_default());
            }
            out.push_str(piece);
        }
        Said(out)
    }

    /// The reason whose words these are, its names said in any way (a name the compiler made
    /// is said "a value it works out", with no quotes): of those whose words fit, the one with
    /// the most words of its own.
    pub fn of(said: &str) -> Option<Why> {
        Why::ALL
            .into_iter()
            .filter(|why| fits(why.words().0, said))
            .max_by_key(|why| why.words().0.replace("`{}`", "").replace("{}", "").len())
    }
}

/// Whether `said` is `words` with a name, quoted or not, in place of each `{}`.
fn fits(words: &str, said: &str) -> bool {
    let words = words.replace("`{}`", "{}");
    let pieces: Vec<&str> = words.split("{}").collect();
    let (first, rest) = pieces.split_first().unwrap_or((&"", &[]));
    let Some(mut left) = said.strip_prefix(*first) else { return false };
    for (at, piece) in rest.iter().enumerate() {
        let last = at + 1 == rest.len();
        let found = match last {
            true => left.len().checked_sub(piece.len()).filter(|end| *end > 0 && left.ends_with(piece)),
            false => left.get(1..).and_then(|after| after.find(*piece)).map(|end| end + 1),
        };
        let Some(end) = found else { return false };
        // A name is more than its quotes.
        if left[..end].bytes().all(|byte| byte == b'`') {
            return false;
        }
        left = &left[end + piece.len()..];
    }
    left.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every reason is in the list once, has a change of its own, and is read back from its
    /// words alone, whether its names are quoted or said as a value the compiler made.
    #[test]
    fn every_reason_has_its_change_and_is_read_back_from_its_words() {
        for (at, why) in Why::ALL.into_iter().enumerate() {
            assert_eq!(Why::ALL.iter().position(|other| *other == why), Some(at), "{why:?} twice");
            let (words, next) = why.words();
            assert!(!words.is_empty() && next.ends_with('.'), "{why:?}");
            let holes = words.matches("{}").count();
            for names in [vec!["leaf.vx"; holes], vec!["a value it works out"; holes], vec!["Add"; holes]] {
                let said: String = why.said(&names).into();
                assert_eq!(Why::of(&said), Some(why), "{said}");
            }
        }
        // Words that are no reason are none: a reworded reason is found by no row.
        assert_eq!(Why::of("one row at a time for a reason no list has"), None);
    }
}
