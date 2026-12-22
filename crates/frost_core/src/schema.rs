//! Component schemas: the single description everything else is generated from.

/// The type of one field in a component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldType {
    /// 32-bit float.
    F32,
    /// 32-bit signed integer.
    I32,
    /// 64-bit float.
    F64,
    /// 32-bit unsigned integer.
    U32,
    /// Boolean.
    Bool,
    /// UTF-8 text.
    Str,
}

/// One field value. Used at the edges: scenes, scripts, the inspector, the protocol.
/// Systems read and write packed columns instead. Two values are equal as the checksum
/// reads them: a number by its bits, every not-a-number alike ([`crate::data::bits32`]).
#[derive(Clone, Debug)]
pub enum Value {
    /// 32-bit float.
    F32(f32),
    /// 32-bit signed integer.
    I32(i32),
    /// 64-bit float.
    F64(f64),
    /// 32-bit unsigned integer.
    U32(u32),
    /// Boolean.
    Bool(bool),
    /// UTF-8 text.
    Str(String),
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::F32(a), Value::F32(b)) => crate::data::bits32(*a) == crate::data::bits32(*b),
            (Value::I32(a), Value::I32(b)) => a == b,
            (Value::F64(a), Value::F64(b)) => crate::data::bits(*a) == crate::data::bits(*b),
            (Value::U32(a), Value::U32(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            _ => false,
        }
    }
}

impl Value {
    /// The type this value has.
    pub fn field_type(&self) -> FieldType {
        match self {
            Value::F32(_) => FieldType::F32,
            Value::I32(_) => FieldType::I32,
            Value::F64(_) => FieldType::F64,
            Value::U32(_) => FieldType::U32,
            Value::Bool(_) => FieldType::Bool,
            Value::Str(_) => FieldType::Str,
        }
    }
}

/// What a field's value means, beyond its type. It changes nothing about how the value
/// is stored, read or written: it tells whoever shows the field to a person (an
/// inspector, an editor) what to show it as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    /// Nothing more than its type says.
    #[default]
    Plain,
    /// A colour: a whole number read as `0xRRGGBB`, red, green and blue, two hex digits
    /// each.
    Color,
    /// The name of an entity: a text that names a thing of the scene, or `""` for none.
    Entity,
}

/// The values a number field is meant to hold. Nothing enforces it: a write outside
/// it is stored as written. It tells an editor where a slider ends, and a check what is
/// probably a mistake.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    /// The least value meant.
    pub min: f32,
    /// The greatest value meant.
    pub max: f32,
    /// How far one nudge of an editor's control moves the value, when the field says.
    pub step: Option<f32>,
}

impl Range {
    /// Whether `value` is a number outside the range. A boolean or a string never is.
    pub fn excludes(&self, value: &Value) -> bool {
        let number = match value {
            Value::F32(x) => f64::from(*x),
            Value::I32(x) => f64::from(*x as f32),
            Value::F64(x) => *x,
            Value::U32(x) => f64::from(*x),
            Value::Bool(_) | Value::Str(_) => return false,
        };
        number < f64::from(self.min) || number > f64::from(self.max)
    }
}

/// A named field with its default value. The default fixes the field's type.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// Field name, unique inside its component.
    pub name: String,
    /// Value a new component starts with.
    pub default: Value,
    /// What the value means beyond its type.
    pub role: Role,
    /// The values the field is meant to hold, when it says.
    pub range: Option<Range>,
    /// The words a text field is meant to hold, when it says (`"box"`, `"sphere"`): what a
    /// tool offers, a schema lists and a check holds a scene's word against. As with a range,
    /// nothing here enforces them; what reads the field refuses or passes over another word in
    /// its own way.
    pub words: Option<&'static [&'static str]>,
    /// The names some values of a whole-number field go by in this game, each with its
    /// number, lowest number first: a project's `[layers]` for a drawn `layer`. A name
    /// is a way to write its number: a scene may write the name, the world holds the
    /// number alone, and nothing of a checksum or a snapshot knows the names. Empty for
    /// a field with none. See [`Schema::name_values`].
    pub names: Vec<(String, i32)>,
    /// Whether it came after games were recorded without it: the world's checksum leaves
    /// its column out while every row holds the default, so a game that never writes it
    /// keeps the checksum it had. See [`Schema::added`].
    pub added: bool,
}

/// A value a preset gives a field: a [`Value`] whose text is known when the engine is
/// built.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Given {
    /// A number.
    Number(f32),
    /// A whole number, or a colour as `0xRRGGBB`.
    Whole(i32),
    /// A text.
    Text(&'static str),
}

impl Given {
    /// The value it gives.
    pub fn value(self) -> Value {
        match self {
            Given::Number(n) => Value::F32(n),
            Given::Whole(n) => Value::I32(n),
            Given::Text(text) => Value::Str(text.to_owned()),
        }
    }
}

/// A component's presets: each a name and the fields it gives.
pub type Presets = &'static [(&'static str, &'static [(&'static str, Given)])];

/// The description of one component: a name and an ordered list of fields.
#[derive(Clone, Debug, PartialEq)]
pub struct Schema {
    name: String,
    fields: Vec<Field>,
    /// Each field's [`key`], in the same order: what a lookup by name compares first.
    keys: Vec<u64>,
    /// The text field that names a preset, and the presets: see [`Schema::presets`].
    presets: Option<(usize, Presets)>,
}

/// A name as one number: its length and its first seven bytes. Two names of at most
/// seven bytes are the same exactly when their keys are; longer names whose keys agree
/// are compared whole. Most field names are short, so finding a field by its name is a
/// few compares of numbers and no call to compare strings.
fn key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut key = bytes.len().min(255) as u64;
    for (at, byte) in bytes.iter().take(7).enumerate() {
        key |= u64::from(*byte) << (8 * (at + 1));
    }
    key
}

impl Schema {
    /// Starts a schema with no fields.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), fields: Vec::new(), keys: Vec::new(), presets: None }
    }

    /// Adds a field. A second field with the same name replaces the first.
    pub fn field(self, name: impl Into<String>, default: Value) -> Self {
        self.with(name.into(), default, Role::Plain)
    }

    /// Adds a field that holds a colour as `0xRRGGBB`: a whole number like any other,
    /// marked so that an editor can show a colour for it. A second field with the same
    /// name replaces the first.
    pub fn color(self, name: impl Into<String>, default: i32) -> Self {
        self.with(name.into(), Value::I32(default), Role::Color)
    }

    /// Adds a field that holds the name of an entity, `""` for none: a text like any
    /// other, marked so that an editor can offer the scene's things for it and a check
    /// can say that it names none. A second field with the same name replaces the first.
    pub fn entity(self, name: impl Into<String>, default: &str) -> Self {
        self.with(name.into(), Value::Str(default.to_owned()), Role::Entity)
    }

    fn with(mut self, name: String, default: Value, role: Role) -> Self {
        match self.fields.iter_mut().find(|f| f.name == name) {
            Some(existing) => {
                (existing.default, existing.role, existing.range, existing.words) =
                    (default, role, None, None);
                existing.names.clear();
            }
            None => {
                self.keys.push(key(&name));
                let names = Vec::new();
                self.fields.push(Field {
                    name,
                    default,
                    role,
                    range: None,
                    words: None,
                    names,
                    added: false,
                });
            }
        }
        self
    }

    /// Marks the field `name`, added before, as one that came after games were recorded
    /// without it: while every row of it holds the default, the world's checksum is what
    /// it was without the field, so no recorded game that leaves it alone moves. A name
    /// that is not a field changes nothing.
    pub fn added(mut self, name: &str) -> Self {
        if let Some(field) = self.fields.iter_mut().find(|f| f.name == name) {
            field.added = true;
        }
        self
    }

    /// Says what values the field `name`, added before, is meant to hold. A name that
    /// is not a field changes nothing.
    pub fn range(mut self, name: &str, range: Range) -> Self {
        if let Some(field) = self.fields.iter_mut().find(|f| f.name == name) {
            field.range = Some(range);
        }
        self
    }

    /// Says which words the text field `name`, added before, is meant to hold. A name
    /// that is not a field changes nothing.
    pub fn words(mut self, name: &str, words: &'static [&'static str]) -> Self {
        if let Some(field) = self.fields.iter_mut().find(|f| f.name == name) {
            field.words = Some(words);
        }
        self
    }

    /// Makes the text field `name`, added before, the one that names a preset: writing a
    /// preset's name there writes each field it gives first ([`crate::World::set`]), so
    /// what a scene or a script writes beside it is a change to the preset. Its words are
    /// the presets' names. A name that is not a field changes nothing.
    pub fn presets(mut self, name: &str, presets: Presets, names: &'static [&'static str]) -> Self {
        if let Some(index) = self.field_index(name) {
            self.presets = Some((index, presets));
            self = self.words(name, names);
        }
        self
    }

    /// The field that names a preset, if the component has presets.
    pub fn preset_field(&self) -> Option<usize> {
        self.presets.map(|(index, _)| index)
    }

    /// The fields the preset `name` gives, or None when the component has no such preset.
    pub fn preset(&self, name: &str) -> Option<&'static [(&'static str, Given)]> {
        let (_, presets) = self.presets?;
        presets.iter().find(|(known, _)| *known == name).map(|(_, given)| *given)
    }

    /// Each field any preset gives, once, with its default: what a preset written puts back
    /// before its own, so one written after another starts from the preset alone.
    pub fn preset_defaults(&self) -> Vec<(&'static str, Value)> {
        let Some((_, presets)) = self.presets else { return Vec::new() };
        let mut back: Vec<(&'static str, Value)> = Vec::new();
        for (field, _) in presets.iter().flat_map(|(_, given)| given.iter()) {
            if back.iter().all(|(known, _)| known != field) {
                if let Some(at) = self.field_index(field) {
                    back.push((field, self.fields[at].default.clone()));
                }
            }
        }
        back
    }

    /// Gives values of the whole-number field `name` the names a game calls them by, in
    /// place of any it had: see [`Field::names`]. A name that is not a whole-number
    /// field changes nothing.
    pub fn name_values(&mut self, name: &str, names: &[(String, i32)]) {
        let whole = |field: &&mut Field| field.name == name && matches!(field.default, Value::I32(_));
        if let Some(field) = self.fields.iter_mut().find(whole) {
            field.names = names.to_vec();
            field.names.sort_by(|one, other| one.1.cmp(&other.1).then_with(|| one.0.cmp(&other.0)));
        }
    }

    /// The component's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The fields, in declaration order.
    pub fn fields(&self) -> &[Field] {
        &self.fields
    }

    /// The position of a field, if it exists.
    pub fn field_index(&self, name: &str) -> Option<usize> {
        let wanted = key(name);
        let short = name.len() <= 7;
        self.keys
            .iter()
            .zip(&self.fields)
            .position(|(key, field)| *key == wanted && (short || field.name == name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_is_found_by_its_name_whatever_its_length_and_only_by_it() {
        let schema = Schema::new("Joint")
            .field("x", Value::F32(0.0))
            .field("to_x", Value::F32(0.0))
            .field("damping", Value::F32(0.0))
            .field("dampings", Value::F32(0.0))
            .field("damping_long", Value::F32(0.0))
            .field("damping_lung", Value::F32(0.0));
        let found: Vec<Option<usize>> = ["x", "to_x", "damping", "dampings", "damping_long", "damping_lung"]
            .iter()
            .map(|name| schema.field_index(name))
            .collect();
        assert_eq!(found, [Some(0), Some(1), Some(2), Some(3), Some(4), Some(5)]);
        // Seven bytes alike, and lengths alike: told apart by the rest.
        for missing in ["", "y", "dampin", "damping_lang", "damping_longer", "X"] {
            assert_eq!(schema.field_index(missing), None, "{missing}");
        }
        // A field given again keeps its place.
        let again = schema.field("to_x", Value::F32(1.0));
        assert_eq!((again.field_index("to_x"), again.fields().len()), (Some(1), 6));
    }
}
