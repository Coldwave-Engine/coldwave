//! A game's text that declares names of ours, for the tests here and for those of the page
//! (`frost_cli`'s `web/names.rs`).

/// A text that declares each of `names` as its own, by the next kind of declaration each time (a
/// struct's one field has the name before), and `all_mine()`: 1 where every one of them that it
/// reads is what it says here, else 0.
pub(crate) fn declares<'a>(names: impl Iterator<Item = &'a String>) -> String {
    let (mut declared, mut read, mut field, mut count) = (String::new(), String::new(), "field", 0);
    for name in names {
        let (says, reads) = match count % 6 {
            0 => (format!("fn {name}() -> f32 {{ return 1.0; }}"), format!("{name}()")),
            1 => (format!("struct {name} {{ {field}: f32 }}"), format!("{name}(1.0).{field}")),
            2 => (format!("const {name}: f32 = 1.0;"), name.clone()),
            3 => (format!("var<private> {name}: f32 = 1.0;"), name.clone()),
            4 => (format!("alias {name} = f32;"), format!("{name}(1.0)")),
            _ => (format!("override {name}: f32 = 1.0;"), name.clone()),
        };
        declared += &(says + "\n");
        read += &format!("    own_count += {reads};\n");
        (field, count) = (name, count + 1);
    }
    format!("{declared}fn all_mine() -> f32 {{\n    var own_count = 0.0;\n{read}    return f32(own_count == {count}.0);\n}}\n")
}
