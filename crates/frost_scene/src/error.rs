//! Scene errors. Each has a stable code, says where it happened, and suggests a fix.

use std::fmt;

/// Why a scene could not be loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneError {
    /// The text is not valid TOML.
    Syntax {
        /// The parser's message.
        message: String,
        /// The 1-based line of the problem, when known.
        line: Option<usize>,
    },
    /// A top-level key is not a table, or a component's value is not a table.
    NotATable {
        /// The entity, or `entity.Component`, that should be a table.
        path: String,
        /// The 1-based line it was written on.
        line: Option<usize>,
    },
    /// An entity uses a component that is not declared in the world.
    UnknownComponent {
        /// The entity's name.
        entity: String,
        /// The component name as written.
        component: String,
        /// The components that are declared.
        declared: Vec<String>,
        /// The 1-based line it was written on.
        line: Option<usize>,
        /// The other lines of the file that give a thing the same unknown component, so
        /// one check names every place to fix.
        also: Vec<usize>,
    },
    /// A component table sets a field its schema does not have.
    UnknownField {
        /// The entity's name.
        entity: String,
        /// The component's name.
        component: String,
        /// The field name as written.
        field: String,
        /// The fields the component has.
        fields: Vec<String>,
        /// The 1-based line it was written on.
        line: Option<usize>,
    },
    /// An entity of the scene has the name of an entity that is already in the world.
    NameTaken {
        /// The name.
        name: String,
        /// The 1-based line it was written on.
        line: Option<usize>,
    },
    /// The scene's `include` is not a list of file names.
    Include {
        /// The 1-based line it was written on.
        line: Option<usize>,
    },
    /// A whole-number field whose values have names in this game (a drawn `layer`, by
    /// the project's `[layers]`) is written with a name that is none of them.
    UnknownName {
        /// `entity.Component.field`.
        path: String,
        /// The name as written.
        name: String,
        /// The names the field's values have.
        names: Vec<String>,
        /// The 1-based line it was written on.
        line: Option<usize>,
    },
    /// A part's preset (`Emitter.preset`) is written with a name that is none of its
    /// presets.
    UnknownPreset {
        /// `entity.Component.field`.
        path: String,
        /// The name as written.
        name: String,
        /// The presets the part has.
        names: Vec<String>,
        /// The 1-based line it was written on.
        line: Option<usize>,
    },
    /// A field holds a value of the wrong type.
    WrongType {
        /// `entity.Component.field`.
        path: String,
        /// The type the schema asks for.
        expected: &'static str,
        /// The type that was written.
        found: &'static str,
        /// The 1-based line it was written on.
        line: Option<usize>,
    },
}

impl SceneError {
    /// The stable code for this error.
    pub fn code(&self) -> &'static str {
        match self {
            SceneError::Syntax { .. } => "E0101",
            SceneError::NotATable { .. } => "E0102",
            SceneError::UnknownComponent { .. } => "E0103",
            SceneError::UnknownField { .. } => "E0104",
            SceneError::WrongType { .. } => "E0105",
            SceneError::NameTaken { .. } => "E0106",
            SceneError::Include { .. } => "E0107",
            SceneError::UnknownName { .. } => "E0108",
            SceneError::UnknownPreset { .. } => "E0109",
        }
    }

    /// The 1-based line the error points at, when known.
    pub fn line(&self) -> Option<usize> {
        match self {
            SceneError::Syntax { line, .. }
            | SceneError::NotATable { line, .. }
            | SceneError::UnknownComponent { line, .. }
            | SceneError::UnknownField { line, .. }
            | SceneError::NameTaken { line, .. }
            | SceneError::Include { line }
            | SceneError::UnknownName { line, .. }
            | SceneError::UnknownPreset { line, .. }
            | SceneError::WrongType { line, .. } => *line,
        }
    }
}

impl fmt::Display for SceneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.code())?;
        if let Some(line) = self.line() {
            write!(f, " line {line}")?;
        }
        write!(f, ": ")?;
        match self {
            SceneError::Syntax { message, .. } => {
                write!(f, "the scene is not valid TOML: {message}")
            }
            SceneError::NotATable { path, .. } => {
                write!(f, "`{path}` must be a table. Write it as `{path} = {{ field = value }}` or as a `[{path}]` section.")
            }
            SceneError::UnknownComponent { entity, component, declared, also, .. } => {
                write!(f, "entity `{entity}` uses component `{component}`, which is not declared.")?;
                if !also.is_empty() {
                    let lines: Vec<String> = also.iter().map(usize::to_string).collect();
                    let many = if also.len() > 1 { "s" } else { "" };
                    write!(f, " So does line{many} {}.", lines.join(", "))?;
                }
                let meant = frost_core::meant::did_you_mean(component, declared.iter().map(String::as_str));
                write!(f, "{meant} ")?;
                // No near name: the fix is to declare it, said as the line to write.
                if meant.is_empty() {
                    write!(f, "To make it a component of your own, declare it in the project file, under `[components]`: `{component} = {{ value = 0 }}`, each field with its starting value. ")?;
                }
                if declared.is_empty() {
                    write!(f, "No components are declared yet.")
                } else {
                    write!(f, "Declared components: {}.", declared.join(", "))
                }
            }
            SceneError::UnknownField { entity, component, field, fields, .. } => {
                let meant = frost_core::meant::did_you_mean(field, fields.iter().map(String::as_str));
                write!(
                    f,
                    "`{entity}.{component}` has no field `{field}`.{meant} Its fields: {}.",
                    fields.join(", ")
                )
            }
            SceneError::NameTaken { name, .. } => {
                write!(f, "an entity named `{name}` is already in the world, and a name belongs to one entity. Rename this one, or remove the other before loading the scene.")
            }
            SceneError::Include { .. } => {
                write!(f, "`include` must be a list of scene files in quotes, like `include = [\"common.toml\"]`: the scenes whose entities this one starts with. An entity cannot be named `include` unless it is written as a `[include]` section.")
            }
            SceneError::WrongType { path, expected, found, .. } => {
                write!(f, "`{path}` must be {expected}, but the scene has {found}.")
            }
            SceneError::UnknownName { path, name, names, .. } => {
                let meant = frost_core::meant::did_you_mean(name, names.iter().map(String::as_str));
                write!(
                    f,
                    "`{path}` is \"{name}\", which is no name the game gives.{meant} Its names: {}. Write one of them, or the whole number.",
                    names.join(", ")
                )
            }
            SceneError::UnknownPreset { path, name, names, .. } => {
                let meant = frost_core::meant::did_you_mean(name, names.iter().map(String::as_str));
                write!(
                    f,
                    "`{path}` is \"{name}\", which is no preset.{meant} The presets: {}.",
                    names.join(", ")
                )
            }
        }
    }
}

impl std::error::Error for SceneError {}
