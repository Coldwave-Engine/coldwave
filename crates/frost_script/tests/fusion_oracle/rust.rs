//! The oracle: the same trees printed as Rust, for a Rust compiler to turn into a module
//! with the same entries, taking the same things in the same order. What the emitter
//! writes is held to what this gives: same script, same numbers in, same bytes out.
//! Nothing a game ships goes through here.
//!
//! The trees are printed as they came from the walk, before any folding, and `%` on floats
//! is Rust's own: the oracle shares the walk with the emitter and nothing after it.

use std::fmt::Write;

use crate::fusion::tree::{Arg, Binary, Expr, Function, Module, Param, Scalar, Stmt, Type, Unary};

const HEAD: &str = "// Printed from the walk's trees. Not edited by hand.
#![no_std]
#![allow(non_snake_case, non_camel_case_types, unused_parens, unused_mut, unused_labels, unused_variables, unused_braces, clippy::all)]

#[cfg(target_arch = \"wasm32\")]
#[panic_handler]
fn stopped(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

// A square root with no standard library under it.
#[cfg(target_arch = \"wasm32\")]
#[inline(always)]
fn frost_sqrt_f32(x: f32) -> f32 {
    use core::arch::wasm32::{f32x4_extract_lane, f32x4_splat, f32x4_sqrt};
    f32x4_extract_lane::<0>(f32x4_sqrt(f32x4_splat(x)))
}
#[cfg(target_arch = \"wasm32\")]
#[inline(always)]
fn frost_sqrt_f64(x: f64) -> f64 {
    use core::arch::wasm32::{f64x2_extract_lane, f64x2_splat, f64x2_sqrt};
    f64x2_extract_lane::<0>(f64x2_sqrt(f64x2_splat(x)))
}
";

fn scalar(of: Scalar) -> &'static str {
    match of {
        Scalar::I32 => "i32",
        Scalar::U32 => "u32",
        Scalar::F32 => "f32",
        Scalar::F64 => "f64",
        Scalar::Bool => "bool",
        Scalar::I64 => "i64",
        Scalar::U64 => "u64",
        Scalar::Char => "u16",
        // Not printed: vectors written by hand are held to .NET itself (`simd.rs`), and the
        // engine's two lanes of musl's to the `libm` crate (`musl.rs`).
        Scalar::F32x4 | Scalar::I32x4 | Scalar::U32x4 | Scalar::F64x2 | Scalar::I64x2 => "v128",
    }
}

fn kind(of: &Type) -> String {
    match of {
        Type::Scalar(of) => scalar(*of).to_owned(),
        Type::Struct(name) => name.clone(),
        // The oracle prints only the trees of numbers and structs; the arena's are held
        // against .NET instead.
        _ => "Arena".to_owned(),
    }
}

/// A name of the script's as a name here: never one of Rust's own words.
fn name(of: &str) -> String {
    format!("{}_", of.replace(['.', '~'], "__"))
}

fn column(part: &str, field: &str) -> String {
    format!("{}{}", name(part), name(field))
}

struct Printer<'a> {
    module: &'a Module,
    out: String,
    depth: usize,
    /// The loops being printed: a label for one that came from a general `for`.
    loops: Vec<Option<usize>>,
    labels: usize,
}

impl Printer<'_> {
    fn line(&mut self, text: &str) {
        let _ = writeln!(self.out, "{}{text}", "    ".repeat(self.depth));
    }

    /// The engine's casts of bits by name (`prelude.ir`): what from, and what to.
    fn cast(name: &str) -> Option<(Scalar, Scalar)> {
        Some(match name {
            "frost.bits.singletoint32bits" => (Scalar::F32, Scalar::I32),
            "frost.bits.doubletoint64bits" => (Scalar::F64, Scalar::I64),
            "frost.bits.int32bitstosingle" => (Scalar::I32, Scalar::F32),
            "frost.bits.int64bitstodouble" => (Scalar::I64, Scalar::F64),
            _ => return None,
        })
    }

    fn function(&self, name: &str) -> Result<&Function, String> {
        self.module
            .functions
            .iter()
            .find(|f| f.name == name)
            .ok_or_else(|| format!("no function is called `{name}`"))
    }

    fn expr(&self, e: &Expr) -> Result<String, String> {
        Ok(match e {
            Expr::Const(of, bits) => match of {
                Scalar::I32 => format!("({}i32)", *bits as u32 as i32),
                Scalar::U32 => format!("{}u32", *bits as u32),
                Scalar::F32 => format!("f32::from_bits({:#010x}u32)", *bits as u32),
                Scalar::F64 => format!("f64::from_bits({bits:#018x}u64)"),
                Scalar::Bool => (*bits != 0).to_string(),
                Scalar::I64 => format!("({}i64)", *bits as i64),
                Scalar::U64 => format!("{bits}u64"),
                Scalar::Char => format!("{bits}u16"),
                Scalar::F32x4 | Scalar::I32x4 | Scalar::U32x4 | Scalar::F64x2 | Scalar::I64x2 => {
                    return Err("the oracle prints no vectors".to_owned())
                }
            },
            Expr::Local(local) => name(local),
            Expr::Field(of, field) => format!("{}.{}", self.expr(of)?, name(field)),
            Expr::Kept(state, field) => format!("{}.{}", name(state), name(field)),
            Expr::At(part, field, index) => {
                format!("{}[({}) as usize]", column(part, field), self.expr(index)?)
            }
            Expr::Rows(part) => format!("({}rows as i32)", name(part)),
            Expr::Len(part, field) => format!("({}.len() as i32)", column(part, field)),
            // The engine's own cast of bits (`prelude.ir`), which its library calls.
            Expr::Call(called, given) if Self::cast(called).is_some() => {
                let ((from, to), [Arg::Value(of)]) = (Self::cast(called).unwrap(), &given[..]) else {
                    return Err(format!("`{called}` is given the wrong kind of thing"));
                };
                self.expr(&Expr::Bits(from, to, Box::new(of.clone())))?
            }
            Expr::Call(called, given) => {
                let callee = self.function(called)?;
                // What it is given by value is worked out first, in the order written: Rust
                // will not read a column or the kept struct while the call already holds it.
                let lends = given.iter().any(|arg| !matches!(arg, Arg::Value(_)));
                let (mut first, mut args) = (String::new(), Vec::new());
                for (at, (param, arg)) in callee.params.iter().zip(given).enumerate() {
                    match (param, arg) {
                        (_, Arg::Value(value)) if lends => {
                            let _ = write!(first, "let given{at} = {}; ", self.expr(value)?);
                            args.push(format!("given{at}"));
                        }
                        (_, Arg::Value(value)) => args.push(self.expr(value)?),
                        (_, Arg::State(state)) => args.push(format!("&mut *{}", name(state))),
                        (Param::Columns(_, wanted), Arg::Columns(part)) => {
                            for field in wanted {
                                args.push(format!(
                                    "&{}*{}",
                                    if field.written { "mut " } else { "" },
                                    column(part, &field.name)
                                ));
                            }
                            if wanted.iter().all(|field| field.own) {
                                args.push(format!("{}rows", name(part)));
                            }
                        }
                        _ => return Err(format!("`{called}` is given the wrong kind of thing")),
                    }
                }
                let call = format!("{}({})", name(called), args.join(", "));
                if lends {
                    format!("{{ {first}{call} }}")
                } else {
                    call
                }
            }
            Expr::New(of, set) => {
                let mut fields = Vec::new();
                for (field, value) in set {
                    fields.push(format!("{}: {}", name(field), self.expr(value)?));
                }
                format!("{of} {{ {} }}", fields.join(", "))
            }
            Expr::Conv(_, to, of) => format!("(({}) as {})", self.expr(of)?, scalar(*to)),
            Expr::Bits(from, to, of) => {
                let of = self.expr(of)?;
                match (from, to) {
                    (Scalar::F32, Scalar::U32) => format!("({of}).to_bits()"),
                    (Scalar::F32, Scalar::I32) => format!("(({of}).to_bits() as i32)"),
                    (Scalar::U32, Scalar::F32) => format!("f32::from_bits({of})"),
                    (Scalar::I32, Scalar::F32) => format!("f32::from_bits(({of}) as u32)"),
                    (Scalar::F64, Scalar::I64) => format!("(({of}).to_bits() as i64)"),
                    (Scalar::I64, Scalar::F64) => format!("f64::from_bits(({of}) as u64)"),
                    _ => format!("(({of}) as {})", scalar(*to)),
                }
            }
            Expr::Unary(op, of, value) => {
                let value = self.expr(value)?;
                match (op, of) {
                    (Unary::Neg, Scalar::I32 | Scalar::U32) => format!("({value}).wrapping_neg()"),
                    (Unary::Neg, _) => format!("(-({value}))"),
                    (Unary::Not | Unary::BitNot, _) => format!("(!({value}))"),
                    (Unary::Abs, _) => format!("({value}).abs()"),
                    (Unary::Sqrt, _) => format!("frost_sqrt_{}({value})", scalar(*of)),
                    (Unary::Floor | Unary::Ceil | Unary::Trunc | Unary::Nearest, _) => {
                        return Err("the oracle's Rust has no rounding without a library".to_owned())
                    }
                }
            }
            Expr::Binary(op, of, left, right) => {
                let (left, right) = (self.expr(left)?, self.expr(right)?);
                let whole = matches!(of, Scalar::I32 | Scalar::U32);
                use Binary::{Add, And, Div, Eq, Ge, Gt, Le, Lt, Mul, Ne, Or, Rem, Shl, Shr, ShrU, Sub, Xor};
                match op {
                    Lt => format!("({left} < {right})"),
                    Le => format!("({left} <= {right})"),
                    Gt => format!("({left} > {right})"),
                    Ge => format!("({left} >= {right})"),
                    Eq => format!("({left} == {right})"),
                    Ne => format!("({left} != {right})"),
                    Binary::Min | Binary::Max => {
                        return Err("the oracle prints no lesser or greater".to_owned())
                    }
                    And => format!("({left} & {right})"),
                    Or => format!("({left} | {right})"),
                    Xor => format!("({left} ^ {right})"),
                    Shl => format!("({left}).wrapping_shl(({right}) as u32)"),
                    ShrU if *of == Scalar::I32 => {
                        format!("((({left}) as u32).wrapping_shr(({right}) as u32) as i32)")
                    }
                    Shr | ShrU => format!("({left}).wrapping_shr(({right}) as u32)"),
                    Add if whole => format!("({left}).wrapping_add({right})"),
                    Sub if whole => format!("({left}).wrapping_sub({right})"),
                    Mul if whole => format!("({left}).wrapping_mul({right})"),
                    // By zero, and the smallest `int` by -1: a stop, as C# throws.
                    Div if whole => format!("({left}).checked_div({right}).unwrap()"),
                    Rem if whole => format!("({left}).checked_rem({right}).unwrap()"),
                    Add => format!("({left} + {right})"),
                    Sub => format!("({left} - {right})"),
                    Mul => format!("({left} * {right})"),
                    Div => format!("({left} / {right})"),
                    Rem => format!("({left} % {right})"),
                }
            }
            Expr::AndAlso(left, right) => format!("({} && {})", self.expr(left)?, self.expr(right)?),
            Expr::OrElse(left, right) => format!("({} || {})", self.expr(left)?, self.expr(right)?),
            Expr::If(_, condition, yes, no) => format!(
                "(if {} {{ {} }} else {{ {} }})",
                self.expr(condition)?,
                self.expr(yes)?,
                self.expr(no)?
            ),
            Expr::Block(..) | Expr::Body(..) => {
                return Err("the oracle prints the trees before any folding".to_owned())
            }
            _ => return Err("the oracle prints nothing of the step's arena".to_owned()),
        })
    }

    fn block(&mut self, body: &[Stmt]) -> Result<(), String> {
        self.depth += 1;
        for stmt in body {
            self.stmt(stmt)?;
        }
        self.depth -= 1;
        Ok(())
    }

    fn stmt(&mut self, s: &Stmt) -> Result<(), String> {
        match s {
            Stmt::Let(_, local, of, value) => {
                let text = format!("let mut {}: {} = {};", name(local), kind(of), self.expr(value)?);
                self.line(&text);
            }
            // C# works out the row, then the value, then writes; Rust on its own would
            // work the value out first.
            Stmt::Set(_, Expr::At(part, field, index), value)
                if !matches!(&**index, Expr::Local(_) | Expr::Const(..)) =>
            {
                let text = format!(
                    "{{ let at = ({}) as usize; let value = {}; {}[at] = value; }}",
                    self.expr(index)?,
                    self.expr(value)?,
                    column(part, field)
                );
                self.line(&text);
            }
            Stmt::Set(_, place, value) => {
                let text = format!("{} = {};", self.expr(place)?, self.expr(value)?);
                self.line(&text);
            }
            Stmt::Do(_, call) => {
                let text = format!("{};", self.expr(call)?);
                self.line(&text);
            }
            Stmt::If(_, condition, yes, no) => {
                let text = format!("if {} {{", self.expr(condition)?);
                self.line(&text);
                self.block(yes)?;
                if !no.is_empty() {
                    self.line("} else {");
                    self.block(no)?;
                }
                self.line("}");
            }
            Stmt::While(_, condition, body) => {
                let text = format!("while {} {{", self.expr(condition)?);
                self.line(&text);
                self.loops.push(None);
                self.block(body)?;
                self.loops.pop();
                self.line("}");
            }
            Stmt::For(_, counter, from, to, body) => {
                let text = format!("for {} in {}..{} {{", name(counter), self.expr(from)?, self.expr(to)?);
                self.line(&text);
                self.loops.push(None);
                self.block(body)?;
                self.loops.pop();
                self.line("}");
            }
            // The step at the bottom runs after a `continue` too: the body is a block of
            // its own, and `continue` leaves that block.
            Stmt::Loop(_, before, condition, after, body) => {
                self.labels += 1;
                let label = self.labels;
                self.line("{");
                self.block(before)?;
                self.depth += 1;
                let text = match condition {
                    Some(condition) => format!("'l{label}: while {} {{", self.expr(condition)?),
                    None => format!("'l{label}: loop {{"),
                };
                self.line(&text);
                self.depth += 1;
                self.line(&format!("'n{label}: {{"));
                self.loops.push(Some(label));
                self.block(body)?;
                self.loops.pop();
                self.line("}");
                self.depth -= 1;
                self.block(after)?;
                self.line("}");
                self.depth -= 1;
                self.line("}");
            }
            Stmt::Return(_, None) => self.line("return;"),
            Stmt::Return(_, Some(value)) => {
                let text = format!("return {};", self.expr(value)?);
                self.line(&text);
            }
            Stmt::Break(_) => match self.loops.last() {
                Some(Some(label)) => self.line(&format!("break 'l{label};")),
                _ => self.line("break;"),
            },
            Stmt::Stop(_) => return Err("the oracle prints no stop of its own".to_owned()),
            Stmt::Each(..) => return Err("the oracle prints nothing of the step's arena".to_owned()),
            Stmt::Continue(_) => match self.loops.last() {
                Some(Some(label)) => self.line(&format!("break 'n{label};")),
                _ => self.line("continue;"),
            },
        }
        Ok(())
    }

    /// A value as the numbers it is made of, for an entry's own list, and how the value
    /// is put together again from them.
    fn pieces(&self, of: &Type, path: &str, takes: &mut Vec<String>) -> Result<String, String> {
        Ok(match of {
            Type::Scalar(of) => {
                takes.push(format!("{path}: {}", scalar(*of)));
                path.to_owned()
            }
            Type::Struct(held) => {
                let found = self
                    .module
                    .structs
                    .iter()
                    .find(|s| s.name == *held)
                    .ok_or_else(|| format!("no struct is called `{held}`"))?;
                let mut fields = Vec::new();
                for (field, kind) in &found.fields {
                    fields.push(format!(
                        "{}: {}",
                        name(field),
                        self.pieces(kind, &format!("{path}{}", name(field)), takes)?
                    ));
                }
                format!("{held} {{ {} }}", fields.join(", "))
            }
            _ => return Err("the oracle prints nothing of the step's arena".to_owned()),
        })
    }

    fn whole(&mut self, function: &Function) -> Result<(), String> {
        let (mut takes, mut first) = (Vec::new(), Vec::new());
        // What the module's own entry takes, and what it hands the function.
        let (mut outer, mut hands) = (Vec::new(), Vec::new());
        for param in &function.params {
            match param {
                Param::Value(local, of) => {
                    takes.push(format!("mut {}: {}", name(local), kind(of)));
                    hands.push(self.pieces(of, &name(local), &mut outer)?);
                }
                Param::State(local, of) => {
                    takes.push(format!("{}: &mut {of}", name(local)));
                    outer.push(format!("{}: *mut {of}", name(local)));
                    hands.push(format!("&mut *{}", name(local)));
                }
                Param::Columns(part, fields) => {
                    let rows = format!("{}rows", name(part));
                    let mut counted = false;
                    for field in fields {
                        let slice = column(part, &field.name);
                        let (how, pointer, lent) = if field.written {
                            ("mut ", "*mut", "from_raw_parts_mut")
                        } else {
                            ("", "*const", "from_raw_parts")
                        };
                        takes.push(format!("{slice}: &{how}[{}]", scalar(field.element)));
                        outer.push(format!("{slice}: {pointer} {}", scalar(field.element)));
                        if field.own {
                            // A list with a length of its own: handed over with it, and left as long as it is.
                            outer.push(format!("{slice}len: usize"));
                            hands.push(format!("core::slice::{lent}({slice}, {slice}len)"));
                            continue;
                        }
                        hands.push(format!("core::slice::{lent}({slice}, {rows})"));
                        // Every column of a part has its row count: each is cut to the
                        // first one's length, so the compiler knows them equal.
                        first.push(if counted {
                            format!("let {slice} = &{how}{slice}[..{rows}];")
                        } else {
                            format!("let {rows} = {slice}.len();")
                        });
                        counted = true;
                    }
                    if !counted {
                        takes.push(format!("{rows}: usize"));
                        hands.push(rows.clone());
                    }
                    outer.push(format!("{rows}: usize"));
                }
            }
        }
        let returns = function.returns.as_ref().map_or(String::new(), |of| format!(" -> {}", kind(of)));
        if function.entry {
            self.line("#[inline(never)]");
        }
        self.line(&format!("pub fn {}({}){returns} {{", name(&function.name), takes.join(", ")));
        self.depth += 1;
        for text in first {
            self.line(&text);
        }
        self.depth -= 1;
        self.block(&function.body)?;
        self.line("}");
        // The entry itself, for a struct of numbers or nothing coming back.
        if function.entry && !matches!(function.returns, Some(Type::Struct(_))) {
            // This is source for the separate oracle module, never code linked into
            // the engine. Keep its pointer boundary in a text template, so the source
            // scanner can distinguish generated test input from engine Rust.
            let entry = include_str!("entry.rs.txt")
                .replace("$export", &function.name)
                .replace("$name", &name(&function.name))
                .replace("$params", &outer.join(", "))
                .replace("$returns", &returns)
                .replace("$args", &hands.join(", "));
            for line in entry.lines() {
                self.line(line);
            }
        }
        Ok(())
    }
}

/// The module as Rust: a crate of its own, with the entries given out under their names.
pub fn print(module: &Module) -> Result<String, String> {
    let mut printer = Printer { module, out: HEAD.to_owned(), depth: 0, loops: Vec::new(), labels: 0 };
    for found in &module.structs {
        printer.line("#[repr(C)]");
        printer.line("#[derive(Clone, Copy, Debug, PartialEq)]");
        printer.line(&format!("pub struct {} {{", found.name));
        for (field, of) in &found.fields {
            printer.line(&format!("    pub {}: {},", name(field), kind(of)));
        }
        printer.line("}");
    }
    for function in &module.functions {
        printer.whole(function)?;
    }
    Ok(printer.out)
}
