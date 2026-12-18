//! What a screen's TSX is, once read: the subset of TypeScript and JSX that UI 2 takes
//! (docs/guide/guides/ui2.md). Every node keeps the byte where it starts, so an error
//! names its line and column.

/// A byte offset into the file the node was read from.
pub(crate) type At = usize;

/// A type, as far as the compiler follows it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Ty {
    Number,
    Text,
    Truth,
    List(Box<Ty>),
    Object(Vec<(String, Ty)>),
    /// A function, or anything the compiler does not follow: it is not checked.
    Any,
}

impl Ty {
    pub(crate) fn said(&self) -> String {
        match self {
            Ty::Number => "a number".into(),
            Ty::Text => "a string".into(),
            Ty::Truth => "true or false".into(),
            Ty::List(_) => "an array".into(),
            Ty::Object(_) => "an object".into(),
            Ty::Any => "a value".into(),
        }
    }
}

/// A name as it is written in the file.
pub(crate) type Word<'s> = &'s str;

/// Text written in the file: a slice of it, or made when it has escapes or joined lines.
pub(crate) type Text<'s> = std::borrow::Cow<'s, str>;

#[derive(Clone, Debug)]
pub(crate) struct Expr<'s> {
    pub(crate) at: At,
    pub(crate) kind: Kind<'s>,
}

#[derive(Clone, Debug)]
pub(crate) enum Kind<'s> {
    Number(f64),
    Text(Text<'s>),
    Truth(bool),
    Name(Word<'s>),
    /// A template string: the texts between, always one more than the values.
    Template(Vec<Text<'s>>, Vec<Expr<'s>>),
    List(Vec<Expr<'s>>),
    Object(Vec<(Text<'s>, Expr<'s>)>),
    Member(Box<Expr<'s>>, Word<'s>),
    Index(Box<Expr<'s>>, Box<Expr<'s>>),
    Call(Box<Expr<'s>>, Vec<Expr<'s>>),
    /// A name given a type to call it with, `useEvent<string>`: the first type argument.
    Generic(Box<Expr<'s>>, Ty),
    Unary(&'static str, Box<Expr<'s>>),
    Binary(&'static str, Box<Expr<'s>>, Box<Expr<'s>>),
    If(Box<Expr<'s>>, Box<Expr<'s>>, Box<Expr<'s>>),
    Arrow(Vec<Param<'s>>, Body<'s>),
    Element(Box<Element<'s>>),
    /// `...value` in an array, or in an object (its key empty).
    Spread(Box<Expr<'s>>),
}

#[derive(Clone, Debug)]
pub(crate) enum Body<'s> {
    Expr(Box<Expr<'s>>),
    Block(Vec<Stmt<'s>>),
}

#[derive(Clone, Debug)]
pub(crate) struct Param<'s> {
    pub(crate) at: At,
    pub(crate) pattern: Pattern<'s>,
    pub(crate) ty: Option<Ty>,
}

#[derive(Clone, Debug)]
pub(crate) enum Pattern<'s> {
    Name(Word<'s>),
    /// `[a, setA]`
    List(Vec<Word<'s>>),
    /// `{ a, b: c }`: each key and the name it is bound to.
    Object(Vec<(Word<'s>, Word<'s>)>),
}

#[derive(Clone, Debug)]
pub(crate) enum Stmt<'s> {
    Let { at: At, pattern: Pattern<'s>, ty: Option<Ty>, value: Expr<'s> },
    Expr(Expr<'s>),
    If(Expr<'s>, Vec<Stmt<'s>>, Vec<Stmt<'s>>),
    Return(At, Option<Expr<'s>>),
}

#[derive(Clone, Debug)]
pub(crate) struct Element<'s> {
    pub(crate) at: At,
    /// The tag, or empty for a fragment.
    pub(crate) tag: Word<'s>,
    pub(crate) attrs: Vec<Attr<'s>>,
    pub(crate) children: Vec<Child<'s>>,
}

#[derive(Clone, Debug)]
pub(crate) struct Attr<'s> {
    pub(crate) at: At,
    pub(crate) name: Word<'s>,
    /// None: written bare (`autoFocus`), which is `true`.
    pub(crate) value: Option<Expr<'s>>,
}

#[derive(Clone, Debug)]
pub(crate) enum Child<'s> {
    Text(At, Text<'s>),
    Expr(Expr<'s>),
    Element(Element<'s>),
}

/// What a file has at its top level.
#[derive(Clone, Debug, Default)]
pub(crate) struct Module<'s> {
    /// `import { a as b } from "m"`: the module, each name it brings and its name here.
    pub(crate) imports: Vec<Import<'s>>,
    pub(crate) functions: Vec<Function<'s>>,
    /// `const NAME = value` at the top level, in order.
    pub(crate) constants: Vec<(At, Word<'s>, Expr<'s>)>,
    /// The function `export default` names.
    pub(crate) default: Option<Word<'s>>,
}

#[derive(Clone, Debug)]
pub(crate) struct Import<'s> {
    pub(crate) at: At,
    pub(crate) from: Text<'s>,
    pub(crate) names: Vec<(Word<'s>, Word<'s>)>,
}

#[derive(Clone, Debug)]
pub(crate) struct Function<'s> {
    pub(crate) at: At,
    /// The byte after its body.
    pub(crate) end: At,
    pub(crate) name: Word<'s>,
    pub(crate) params: Vec<Param<'s>>,
    pub(crate) body: Vec<Stmt<'s>>,
}
