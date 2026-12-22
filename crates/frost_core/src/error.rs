//! Errors raised by the world. Each has a stable code, per the definition of done.

use std::fmt;

use crate::schema::FieldType;

/// Why a world operation was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldError {
    /// A component with this name is already declared.
    DuplicateComponent(String),
    /// The entity was despawned, or never existed.
    DeadEntity,
    /// The entity does not have this component.
    MissingComponent(String),
    /// The component has no field with this name.
    UnknownField {
        /// Component name.
        component: String,
        /// Field name that was asked for.
        field: String,
        /// The fields the component has, in its order: what the error lists after the
        /// one the asked name most likely meant.
        /// Boxed to keep every error that carries this one small.
        fields: Box<Vec<String>>,
    },
    /// Another living entity already has this name.
    DuplicateName(String),
    /// The value's type differs from the field's type.
    TypeMismatch {
        /// Component name.
        component: String,
        /// Field name.
        field: String,
        /// The type the field holds.
        expected: FieldType,
        /// The type that was given.
        found: FieldType,
    },
    /// The component has no preset of this name.
    UnknownPreset {
        /// Component name.
        component: String,
        /// The name that was given.
        name: String,
        /// The presets it has. Boxed to keep every error small.
        names: Box<Vec<String>>,
    },
}

impl WorldError {
    /// `field` asked of the component `schema` describes, which has no such field.
    pub fn unknown_field(schema: &crate::Schema, field: &str) -> Self {
        let fields = Box::new(schema.fields().iter().map(|known| known.name.clone()).collect());
        WorldError::UnknownField { component: schema.name().to_owned(), field: field.to_owned(), fields }
    }

    /// For an unknown field: ` Did you mean "X"? Its fields: a, b.`, with a space before
    /// it to follow a sentence. Empty for any other error.
    pub fn fields_said(&self) -> String {
        let WorldError::UnknownField { field, fields, .. } = self else { return String::new() };
        let meant = crate::meant::did_you_mean(field, fields.iter().map(String::as_str));
        format!("{meant} Its fields: {}.", fields.join(", "))
    }

    /// A stable code for tools and agents. Codes are never reused.
    pub fn code(&self) -> &'static str {
        match self {
            WorldError::DuplicateComponent(_) => "E0001",
            WorldError::DeadEntity => "E0002",
            WorldError::MissingComponent(_) => "E0003",
            WorldError::UnknownField { .. } => "E0004",
            WorldError::TypeMismatch { .. } => "E0005",
            WorldError::DuplicateName(_) => "E0006",
            WorldError::UnknownPreset { .. } => "E0007",
        }
    }
}

impl fmt::Display for WorldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: ", self.code())?;
        match self {
            WorldError::DuplicateComponent(name) => write!(
                f,
                "a component named \"{name}\" is already declared. Use a different name, or use the component that already exists."
            ),
            WorldError::DeadEntity => write!(
                f,
                "this entity no longer exists. Check that an entity is still alive before using one you kept."
            ),
            WorldError::MissingComponent(name) => write!(
                f,
                "the entity has no \"{name}\" component. Add the component to the entity first."
            ),
            WorldError::UnknownField { component, field, .. } => {
                write!(f, "component \"{component}\" has no field \"{field}\".{}", self.fields_said())
            }
            WorldError::DuplicateName(name) => write!(
                f,
                "another entity is already named \"{name}\". A name belongs to one entity at a time: pick another name, or despawn the entity that has it first."
            ),
            WorldError::TypeMismatch { component, field, expected, found } => write!(
                f,
                "field \"{component}.{field}\" holds {expected:?} but was given {found:?}. Pass a {expected:?} value."
            ),
            WorldError::UnknownPreset { component, name, names } => {
                let meant = crate::meant::did_you_mean(name, names.iter().map(String::as_str));
                write!(f, "\"{component}\" has no preset \"{name}\".{meant} Its presets: {}.", names.join(", "))
            }
        }
    }
}

impl std::error::Error for WorldError {}
