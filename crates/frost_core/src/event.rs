//! Events: how subsystems talk without depending on each other.

use crate::schema::Value;
use crate::world::Entity;

/// A handle to a declared event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EventId(pub(crate) u32);

/// One queued event.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Which event this is.
    pub id: EventId,
    /// The entity it concerns, if any.
    pub entity: Option<Entity>,
    /// An optional payload.
    pub value: Option<Value>,
    /// The second entity it concerns, for an event between two: what touched `entity`,
    /// what came into it.
    pub other: Option<Entity>,
    /// What a player's page said, for the event `page`.
    pub page: Option<Box<crate::PageWord>>,
}
