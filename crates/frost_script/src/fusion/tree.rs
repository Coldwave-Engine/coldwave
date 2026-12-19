//! What the walk hands the emitter: a script's `[Fifth]` methods as typed trees, every
//! conversion written out, every statement with the line of the script it came from.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scalar {
    I32,
    U32,
    F32,
    F64,
    Bool,
    /// A `long` and a `ulong`: 64 bits, wrapping.
    I64,
    U64,
    /// A `char`: sixteen bits, a whole number in a local, two bytes in memory.
    Char,
    /// .NET's `Vector128<float>` (and `System.Numerics.Vector4`), `Vector128<int>` and
    /// `Vector128<uint>`: four lanes in one 128-bit value, each operation one vector
    /// instruction (`emit/vector.rs`). A comparison of two gives the same kind, every bit
    /// of a lane set where it holds, as .NET's does.
    F32x4,
    I32x4,
    U32x4,
    /// Two lanes of a `double`, and of a `long`: only the engine's own routines' (`lanes.ir`).
    F64x2,
    I64x2,
}

/// The vectors among [`Scalar`], as a pattern.
macro_rules! vectors {
    () => {
        Scalar::F32x4 | Scalar::I32x4 | Scalar::U32x4 | Scalar::F64x2 | Scalar::I64x2
    };
}
pub(crate) use vectors;

impl Scalar {
    /// What each lane of a vector is; none for a number of one lane.
    pub fn lane(self) -> Option<Scalar> {
        match self {
            Scalar::F32x4 => Some(Scalar::F32),
            Scalar::I32x4 => Some(Scalar::I32),
            Scalar::U32x4 => Some(Scalar::U32),
            Scalar::F64x2 => Some(Scalar::F64),
            Scalar::I64x2 => Some(Scalar::I64),
            _ => None,
        }
    }

    /// How many lanes a vector has: two of a `double` or a `long`, else four.
    pub fn width(self) -> u8 {
        4 - 2 * u8::from(matches!(self, Scalar::F64x2 | Scalar::I64x2))
    }
}

impl Binary {
    /// What `op` of two numbers of this type gives: a comparison of numbers of one lane
    /// gives a truth, of vectors a vector of the same kind.
    pub fn gives(self, of: Scalar) -> Scalar {
        match self {
            Binary::Lt | Binary::Le | Binary::Gt | Binary::Ge | Binary::Eq | Binary::Ne
                if of.lane().is_none() =>
            {
                Scalar::Bool
            }
            _ => of,
        }
    }
}

/// What is done to vectors beyond what each lane's own operator does ([`Expr::Vector`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vector {
    /// `(vec splat KIND X)`: every lane `X`.
    Splat,
    /// `(vec make KIND A B C D)`: the lanes in order (`A B` of two lanes).
    Make,
    /// `(vec get.N KIND V)`: lane `N` of `V`, a number of the lane's type.
    Get(u8),
    /// `(vec with.N KIND V X)`: `V` with lane `N` made `X`.
    With(u8),
    /// `(vec select KIND MASK A B)`: each bit of `A` where `MASK`'s is set, else of `B`
    /// (.NET's `ConditionalSelect`).
    Select,
    /// `(vec andnot KIND A B)`: the bits of `A` that are clear in `B`.
    AndNot,
    /// `(vec all KIND V)`: whether every lane of `V` has a bit set, a truth (`==` of two
    /// vectors is this of their lanes compared).
    All,
    /// `(vec sum KIND V)`: the lanes added, of whole numbers (which wrap, so the order
    /// does not matter; .NET adds floats in another order on each processor).
    Sum,
    /// `(vec shl KIND V N)`, `shr`, `shru`: each lane shifted by `N` modulo 32.
    Shl,
    Shr,
    ShrU,
    /// `(vec load KIND PLACE)`: the four elements from `PLACE` on, `part.Column[i]` or
    /// `array[i]` (a span's too), having stopped the step unless all four are there, as
    /// .NET's `Vector128.Create(span)` throws when fewer are left.
    Load,
    /// `(vec store KIND V PLACE)`, a statement: `V`'s lanes written there, the same.
    Store,
}

impl Vector {
    /// What this operation of vectors of the kind `of` gives; nothing of a store.
    pub fn gives(self, of: Scalar) -> Option<Scalar> {
        match self {
            Vector::Get(_) | Vector::Sum => of.lane(),
            Vector::All => Some(Scalar::Bool),
            Vector::Store => None,
            _ => Some(of),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Type {
    Scalar(Scalar),
    Struct(String),
    /// One of the script's classes: the address of its fields in the step's arena (0 for
    /// none). In the text, a class is named as a struct is; `(class ...)` says which.
    Object(String),
    /// `T[]`: the address of its length and then its elements, in the step's arena.
    Array(Box<Type>),
    /// `T[:]`, a `Span<T>`: the address of its first element, and its length.
    Span(Box<Type>),
    /// `T[+]`, a `List<T>`: the address of its count, its array and its version.
    List(Box<Type>),
    /// `T&`, a `ref` local: the address of what it stands for.
    Ref(Box<Type>),
    /// `str`, a `string`: laid out as an array of `char`, which nothing writes once made.
    Str,
}

/// The fields of a struct or a class, by its name.
pub type Fields<'a> = dyn Fn(&str) -> Option<&'a [(String, Type)]> + 'a;

impl Type {
    /// The same type with each struct and class in it as `named` gives it.
    pub fn map(&self, named: &dyn Fn(&Type) -> Type) -> Type {
        match self {
            Type::Scalar(_) | Type::Str => self.clone(),
            Type::Array(of) => Type::Array(Box::new(of.map(named))),
            Type::Span(of) => Type::Span(Box::new(of.map(named))),
            Type::List(of) => Type::List(Box::new(of.map(named))),
            Type::Ref(of) => Type::Ref(Box::new(of.map(named))),
            Type::Struct(_) | Type::Object(_) => named(self),
        }
    }

    /// Whether a value of this type is, or holds, an address into the step's arena, when
    /// the struct of a name is looked up by `fields`.
    pub fn arena<'a>(&'a self, fields: &Fields<'a>) -> Option<&'a Type> {
        match self {
            Type::Scalar(_) => None,
            Type::Struct(name) => fields(name)?.iter().find_map(|(_, of)| of.arena(fields)),
            _ => Some(self),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Struct {
    pub name: String,
    pub fields: Vec<(String, Type)>,
    /// A class: it lives in the step's arena and is reached by its address.
    pub object: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub name: String,
    pub element: Scalar,
    pub written: bool,
    /// A list that is not a row long each: it comes with a length of its own.
    pub own: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Param {
    /// A number, a truth or one of the script's structs, by value.
    Value(String, Type),
    /// What the script keeps, by reference.
    State(String, String),
    /// A part's columns: the ones the method touches, in the part's order.
    Columns(String, Vec<Column>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Function {
    pub name: String,
    pub entry: bool,
    pub params: Vec<Param>,
    pub returns: Option<Type>,
    pub body: Vec<Stmt>,
}

impl Function {
    /// Whether it gives back the address of a place (`(returns T&)`): a call of it stands for
    /// the place, so it is never folded into its caller.
    pub fn by_ref(&self) -> bool {
        matches!(self.returns, Some(Type::Ref(_)))
    }

    /// Whether a call of it may be folded: not one by `ref`, nor one `kept_a_call` names (`mod.rs`).
    pub fn folds(&self) -> bool {
        !self.by_ref() && !super::kept_a_call(&self.name)
    }

    /// Whether, called from one place only, it is folded there: no way in, and one that folds.
    pub fn once(&self) -> bool {
        !self.entry && self.folds()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unary {
    Neg,
    Not,
    BitNot,
    Abs,
    Sqrt,
    /// A float to the whole number below, above, towards zero, or nearest (a tie to the even).
    Floor,
    Ceil,
    Trunc,
    Nearest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binary {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    ShrU,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    /// The lesser and the greater. Of floats: a not-a-number if either is one, and -0 below 0.
    Min,
    Max,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// A constant by its bits.
    Const(Scalar, u64),
    Local(String),
    /// A field of a struct held as a value.
    Field(Box<Expr>, String),
    /// A field of what the script keeps.
    Kept(String, String),
    /// A static field: a place of the module's statics area, by its name there.
    Static(String),
    /// A `new` whose result a static field may come to hold: made in the persistent heap
    /// of the statics area, not in the step's arena (`lasting.rs`).
    Lasting(Box<Expr>),
    /// `part.Field[index]`.
    At(String, String, Box<Expr>),
    Rows(String),
    /// How long a list with a length of its own is: `part.Field.Length`.
    Len(String, String),
    Call(String, Vec<Arg>),
    New(String, Vec<(String, Expr)>),
    Conv(Scalar, Scalar, Box<Expr>),
    /// The same bits as another type of the same width.
    Bits(Scalar, Scalar, Box<Expr>),
    Unary(Unary, Scalar, Box<Expr>),
    Binary(Binary, Scalar, Box<Expr>, Box<Expr>),
    AndAlso(Box<Expr>, Box<Expr>),
    OrElse(Box<Expr>, Box<Expr>),
    If(Type, Box<Expr>, Box<Expr>, Box<Expr>),
    /// Statements, then perhaps a value, of this type: a method folded into its caller.
    Block(Vec<Stmt>, Option<Box<Expr>>, Option<Type>),
    /// A whole method folded into its caller: a `return` inside leaves it, with its value.
    Body(Vec<Stmt>, Option<Type>),
    /// No object, array or list: `(null T)`.
    Null(Type),
    /// Whether an object, array or list is none.
    IsNull(Box<Expr>),
    /// The value, having stopped the step if it is none (where .NET throws).
    NotNull(Box<Expr>),
    /// `new T[n]`, every element zero, from the step's arena.
    NewArray(Type, Box<Expr>),
    /// `new T[] { 1, 2, 3 }` of numbers written in the script: an array from the step's arena
    /// of these elements, each as its bits ([`Expr::Const`]'s), copied from the module's data.
    /// Not read from the text: made of a new array and its `set`s before code is written
    /// (`fold.rs`, `Filled`), as [`Expr::Lasting`] is made by `lasting.rs`.
    Filled(Scalar, Vec<u64>),
    /// `stackalloc T[n]`: a span over `n` zeros, from the step's arena.
    Stackalloc(Type, Box<Expr>),
    /// `new List<T>(capacity)`, from the step's arena.
    NewList(Type, Box<Expr>),
    /// A class's object with every field zero, from the step's arena.
    NewObject(String),
    /// An element of an array, a span or a list, having stopped the step if there is none.
    Index(Box<Expr>, Box<Expr>),
    /// An array's or a span's length, a list's count.
    Length(Box<Expr>),
    /// The address of an element or of an object's field, for a `ref` local.
    Ref(Box<Expr>),
    Builtin(Builtin, Vec<Expr>),
    /// A string written in the script: its sixteen-bit code units.
    Text(Vec<u16>),
    /// A call of the engine, as its library for C# asks it (`dotnet/lib/Calls.cs`): which
    /// call, the script's line it is asked from (0 where the library says none), the
    /// numbers given with the place of each in the call's buffer of [`ENGINE_ROOM`], and
    /// the texts: each written out ([`Expr::Text`]) or a string the step made, in a local.
    /// It has no value: what the engine answered is read with [`Expr::Out`].
    Engine(u32, u32, Vec<(u32, Expr)>, Vec<Expr>),
    /// A number of what the engine answered to the call before: a `double` of the buffer.
    Out(u32),
    /// One of the engine's own maths (`Maths.Sin` to `Cbrt`), by its place among them,
    /// of one `double` or two: a `double`.
    Math(u32, Vec<Expr>),
    /// The address of an object, an array or a list as a whole number: `(addr X)`. Only
    /// the engine's own trees have it, to save what the static fields hold (`kept.rs`).
    Addr(Box<Expr>),
    /// The object, array or list of this type at an address: `(as T ADDRESS)`. The same.
    As(Type, Box<Expr>),
    /// Where the statics area starts (`(area 0)`) and the persistent heap's next free
    /// address (`(area 1)`). The same.
    Area(bool),
    /// One of the operations of [`Vector`] that gives a value of this kind (or the lane's,
    /// or a truth, as each says).
    Vector(Vector, Scalar, Vec<Expr>),
}

/// Added to the number of a call of the engine that gives text back (`(engine.text ...)`):
/// the last of its texts is then no text handed over but the `char[]` the engine writes
/// its answer into, and how long the whole answer is comes back as number [`ENGINE_SAID`].
pub const ENGINE_BACK: u32 = 1 << 16;
/// The place among a call's numbers where the length of the text it gave back is left: the
/// last one that is not the host's own, which no answer of the engine's uses.
pub const ENGINE_SAID: u32 = 13;
/// How many numbers the engine's calls take and give at most: `csharp/calls.rs`'s `ROOM`.
pub const ENGINE_ROOM: u32 = 16;
/// How many texts one call hands the engine at most, and how many code units in all:
/// what the module's own memory has room for (`emit/engine.rs`), and the walk's limits.
/// Texts the step made that are longer together stop the step ([`crate::fusion::ENGINE_FULL`]).
pub const ENGINE_TEXTS: u32 = 16;
pub const ENGINE_UNITS: u32 = 384;

/// What the system's arrays, spans and lists do, each exactly as .NET does it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    /// `(span ARRAY)`, none the empty span; `(span LIST)`, a list's elements, stopping for none.
    Span,
    /// `(slice SPAN START)`, `(slice SPAN START LENGTH)`.
    Slice,
    /// `(list.add LIST VALUE)`.
    ListAdd,
    /// `(list.addall LIST FROM)`: `list.add` of each element as `f64`, or to a list of `char`
    /// of each unit of a text or each digit of a `u64` (`emit/append.rs`).
    ListAddAll,
    /// `(list.clear LIST)`.
    ListClear,
    /// `(list.removeat LIST INDEX)`.
    ListRemoveAt,
    /// `(array.copy FROM AT TO AT LENGTH)`, `Array.Copy` of arrays of one type.
    ArrayCopy,
    /// `(array.clear ARRAY AT LENGTH)`.
    ArrayClear,
    /// `(fromchars CHARS AT LENGTH)`, `new string(char[], int, int)`.
    FromChars,
    /// `(try LINE NAME BODY...)`, a statement: the body, and then `NAME`, a whole number,
    /// is 0 when the body ended itself, or the kind of the stop that ended it early
    /// (`emit/caught.rs`). Given the name as a local and the body as a block.
    Try,
    /// `(throw LINE KIND)`, `(throw LINE KIND SAID)`: a stop of this kind here, saying SAID (a `str`).
    Throw,
    /// `(rethrow LINE NAME)`, a statement: the stop `NAME`'s `try` caught, again as it was.
    Rethrow,
    /// `(leave LINE NAME)`, a statement inside `NAME`'s body: on to what follows that
    /// `try`, with nothing caught (a `return`, `break` or `continue` out of a `try` whose
    /// `finally` runs first).
    Leave,
    /// `Defer NAME`, a statement after `NAME`'s `try`: what it caught is left on its way to
    /// the caller, who takes it up with [`Builtin::Take`] once the method has returned what
    /// it had written. Never in the text: `copies.rs` writes it (`given`).
    Defer,
    /// `Take NAME`, a statement after a call: `NAME` is 0, or the kind of the stop the
    /// method called left on its way with [`Builtin::Defer`], which `(rethrow NAME)` then
    /// throws again as it was. Never in the text either.
    Take,
}

/// The kind of a stop Fusion's own checks make (an index past the end, no object, a
/// division by zero: what .NET throws one of its own exceptions for), and of one the
/// engine made by refusing a call (.NET's `EngineError`). What a script throws has a kind
/// of its own, from 3 up, which the walk gives each class.
pub const CHECKED: u32 = 1;
pub const REFUSED: u32 = 2;

#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Value(Expr),
    /// The caller's kept struct, handed on.
    State(String),
    /// The caller's columns, handed on.
    Columns(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    Let(u32, String, Type, Expr),
    Set(u32, Expr, Expr),
    Do(u32, Expr),
    If(u32, Expr, Vec<Stmt>, Vec<Stmt>),
    While(u32, Expr, Vec<Stmt>),
    /// A counted loop: the counter, from, to (read once), the body. The body does not
    /// write the counter.
    For(u32, String, Expr, Expr, Vec<Stmt>),
    /// Any other `for`: before, the condition, at the bottom, the body.
    Loop(u32, Vec<Stmt>, Option<Expr>, Vec<Stmt>, Vec<Stmt>),
    Return(u32, Option<Expr>),
    Break(u32),
    Continue(u32),
    /// Stops the step on this line: a `throw`, or a `switch` that nothing matched.
    Stop(u32),
    /// `foreach` over an array, a span or a list: the name, its type, what is gone over
    /// (worked out once), the body. A list changed while it is gone over stops the step,
    /// as .NET's throws.
    Each(u32, String, Type, Expr, Vec<Stmt>),
}

/// The method the engine calls each step, and for each of its columns parameters the part
/// of the game it stands for.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub function: String,
    pub lent: Vec<(String, String)>,
}

/// A part the script's step takes, and the fields of it the script may write, as the
/// project names them (`dotnet/Written.cs`).
pub type Writes = (String, Vec<String>);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Module {
    pub structs: Vec<Struct>,
    /// Where each of them is, by its name (`named.rs`, `Module::structure`).
    pub(super) named: super::named::Named,
    pub functions: Vec<Function>,
    pub steps: Vec<Step>,
    /// The method the engine calls as a scene starts (the script's `OnScene`), when it has one.
    pub scenes: Vec<String>,
    /// The method the engine calls after the game was put back (the script's `OnRestore`).
    pub restores: Vec<String>,
    /// None when the trees do not say: then every field may be written.
    pub writes: Option<Vec<Writes>>,
    /// The static fields, in the order they lie in the statics area: a name and a type.
    pub statics: Vec<(String, Type)>,
    /// Those of them the module keeps itself, by their places there (`own` in the trees: of
    /// a class not marked `[FusionCompile]`), which the world does not keep, as under .NET.
    pub own: Vec<usize>,
    /// The functions that give the static fields their first values, in the order the
    /// module runs them, once, before the first step.
    pub inits: Vec<String>,
    /// For each script that has static fields, the two functions that hand them out and
    /// take them back by value (`kept.rs`): what the door calls to save and to put back.
    pub saves: Vec<Option<(String, String)>>,
    /// The number of each class a static field can come to hold an object of, when the
    /// class is above or below another or has an interface: `(kind CLASS NUMBER)`.
    pub kinds: Vec<(String, u32)>,
    /// More functions the door reaches, which folding leaves in the module.
    pub reached: Vec<String>,
    /// Whether the module has the collector of its persistent heap (`collect.rs`), and how
    /// much it may gather past twice what the last collection left (0: collected before
    /// every step, a test's switch; `emit/statics.rs`'s `collector`).
    pub collects: Option<u32>,
}

impl Module {
    /// A module with nothing in it.
    pub fn empty() -> Self {
        Self::default()
    }
}
