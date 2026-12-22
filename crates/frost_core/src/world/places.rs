//! Transform fields resolved at declaration, shared by every caller of own_place.
use super::{ComponentId, Entity, Handle, World};
use crate::schema::FieldType;
use crate::{quat, Place};

#[derive(Clone, Debug, Default)]
pub(super) struct Fields {
    transform: Option<ComponentId>,
    own: [Option<Handle>; 10],
    angle: Option<Handle>,
    scale: [Option<Handle>; 2],
}

impl World {
    pub(super) fn resolve_place_fields(&mut self, component: ComponentId) {
        match self.schema(component).name() {
            "Transform" => {
                self.places.transform = Some(component);
                self.places.own = ["x", "y", "z", "qx", "qy", "qz", "qw", "sx", "sy", "sz"]
                    .map(|name| self.field(component, name));
            }
            "Rotation" => self.places.angle = self.field(component, "angle"),
            "Scale" => self.places.scale = ["x", "y"].map(|name| self.field(component, name)),
            _ => {}
        }
    }

    /// An entity's own place, turn and scale, from its `Transform` (and in 2D its
    /// `Rotation` and `Scale`), as it is written: local to its parent when it has one.
    /// None for an entity with no `Transform`.
    pub fn own_place(&self, entity: Entity) -> Option<Place> {
        self.own_place_with(entity, &[])
    }

    /// [`World::own_place`] with values not yet in their columns ([`crate::Written`]): a
    /// number written to a field of numbers the entity has is read in place of the column.
    pub fn own_place_with(&self, entity: Entity, written: &[crate::Written]) -> Option<Place> {
        let transform = self.places.transform?;
        let row = self.row(entity, transform)?;
        let number = |field: Option<Handle>, otherwise: f64| {
            let Some(field) = field else { return otherwise };
            let store = &self.stores[field.component.0 as usize];
            let row = if field.component == transform { Some(row) } else { store.row(entity.index()) };
            match (store.start(field.column as usize), row) {
                (Some((FieldType::F32, at)), Some(row)) => {
                    let over = written.iter().rev().find(|(e, at, _)| *e == entity && *at == field);
                    f64::from(match over {
                        Some((_, _, crate::Value::F32(n))) => *n,
                        _ => f32::from_le_bytes(self.arena.row(at + row * 4)),
                    })
                }
                _ => otherwise,
            }
        };
        let fields = self.places.own;
        let at = [number(fields[0], 0.0), number(fields[1], 0.0), 0.0];
        if fields[6].is_some() {
            return Some(Place {
                at: [at[0], at[1], number(fields[2], 0.0)],
                turn: quat::unit([
                    number(fields[3], 0.0),
                    number(fields[4], 0.0),
                    number(fields[5], 0.0),
                    number(fields[6], 1.0),
                ]),
                scale: [number(fields[7], 1.0), number(fields[8], 1.0), number(fields[9], 1.0)],
            });
        }
        Some(Place {
            at,
            turn: quat::turn(0.0, 0.0, number(self.places.angle, 0.0)),
            scale: [number(self.places.scale[0], 1.0), number(self.places.scale[1], 1.0), 1.0],
        })
    }
}
